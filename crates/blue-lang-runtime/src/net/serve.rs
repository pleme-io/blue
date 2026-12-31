use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::io::{copy, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const MAX_REQUEST: usize = 1024 * 1024;
pub const MAX_HEAD: usize = 64 * 1024;
/// The slowest a body or an answer may go, in bytes a second, before its caller is left.
pub const SLOWEST: u64 = 8 * 1024;
const EXCHANGE_MS: u64 = 5_000;
/// A pause between two calls of `next` longer than this was the server's own work, and is not
/// counted against a caller. The supervised loop naps at most 50 ms.
const OWN_WORK_MS: u64 = 100;
/// How long a half-sent request keeps its place when others wait for one.
const PLACE_MS: u64 = 250;
const MOST_WAITING: usize = 256;
const MOST_BESIDE: usize = 64;
const LEAST_HELD: usize = 8 * 1024 * 1024;
const ACCEPT_POLL_MS: u64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServeError {
    Bind(String),
    Io(String),
    Request(String),
    Response(String),
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::Bind(why) => write!(f, "cannot listen: {why}"),
            ServeError::Io(why) => write!(f, "{why}"),
            ServeError::Request(why) => write!(f, "malformed request: {why}"),
            ServeError::Response(why) => write!(f, "bad response: {why}"),
        }
    }
}

impl std::error::Error for ServeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn bad(why: impl Into<String>) -> ServeError {
    ServeError::Request(why.into())
}

fn is_token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn within(length: u64, slowest: u64) -> Duration {
    Duration::from_millis(EXCHANGE_MS)
        + Duration::from_millis(length.saturating_mul(1_000) / slowest.max(1))
}

fn declared_length(headers: &[(String, String)]) -> Result<u64, ServeError> {
    let mut said = headers.iter().filter(|(k, _)| k == "content-length");
    let Some((_, v)) = said.next() else {
        return Ok(0);
    };
    if said.next().is_some() {
        return Err(bad("more than one content-length"));
    }
    if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad(format!("content-length {v:?}")));
    }
    v.parse::<u64>()
        .map_err(|_| bad(format!("content-length {v:?}")))
}

/// The head of a request, without its closing empty line, and the length of the body it declares.
fn parse_head(head: &[u8]) -> Result<(Request, u64), ServeError> {
    let head = std::str::from_utf8(head).map_err(|_| bad("headers are not UTF-8"))?;
    let mut lines = head.split("\r\n");
    if lines
        .clone()
        .any(|l| l.chars().any(|c| c.is_control() && c != '\t'))
    {
        return Err(bad("a control character in the head"));
    }
    let line = lines.next().unwrap_or_default();
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(bad(format!("request line {line:?}")));
    };
    if !is_token(method) || !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(bad(format!("request line {line:?}")));
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.to_string(), String::new()),
    };
    let mut headers = Vec::new();
    for l in lines {
        let (name, value) = l
            .split_once(':')
            .ok_or_else(|| bad(format!("header line {l:?}")))?;
        // A folded line starts with a space, so it has no name either.
        if !is_token(name) {
            return Err(bad(format!("header line {l:?}")));
        }
        headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
    }
    if headers
        .iter()
        .any(|(k, v)| k == "transfer-encoding" && !v.eq_ignore_ascii_case("identity"))
    {
        return Err(bad("a chunked request body is not accepted"));
    }
    let length = declared_length(&headers)?;
    Ok((
        Request {
            method: method.to_string(),
            path,
            query,
            headers,
            body: Vec::new(),
        },
        length,
    ))
}

pub fn parse_request(buf: &[u8]) -> Result<Option<Request>, ServeError> {
    let Some(end) = find(buf, b"\r\n\r\n") else {
        return Ok(None);
    };
    let (mut req, length) = parse_head(&buf[..end])?;
    let rest = &buf[end + 4..];
    let length = usize::try_from(length).map_err(|_| bad("the body is too long"))?;
    if rest.len() < length {
        return Ok(None);
    }
    req.body = rest[..length].to_vec();
    Ok(Some(req))
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

const MANAGED: &[&str] = &["content-length", "transfer-encoding", "connection"];

fn encode_head(
    status: u16,
    headers: &[(String, String)],
    length: u64,
) -> Result<String, ServeError> {
    if !(100..1000).contains(&status) {
        return Err(ServeError::Response(format!("{status} is not a status")));
    }
    let mut head = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    for (name, value) in headers {
        if !is_token(name) {
            return Err(ServeError::Response(format!(
                "{name:?} is not a header name"
            )));
        }
        if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
            return Err(ServeError::Response(format!(
                "the value of header {name} contains a line break"
            )));
        }
        if MANAGED.contains(&name.to_ascii_lowercase().as_str()) {
            return Err(ServeError::Response(format!(
                "header {name} is set by http_respond itself"
            )));
        }
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!(
        "Content-Length: {length}\r\nConnection: close\r\n\r\n"
    ));
    Ok(head)
}

pub fn encode_response(
    status: u16,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<Vec<u8>, ServeError> {
    let mut out = encode_head(status, headers, body.len() as u64)?.into_bytes();
    out.extend_from_slice(body);
    Ok(out)
}

#[derive(Debug, Clone, Default)]
pub struct ListenOptions {
    pub max_request: Option<usize>,
    pub spool: Option<PathBuf>,
    /// Bytes a second, `SLOWEST` when none is given.
    pub slowest: Option<u64>,
    /// Answers leave beside the next request, for a server that runs until it is stopped.
    pub beside: bool,
}

enum Part {
    /// Its head is not whole; the bytes up to here hold no end of it.
    Head {
        searched: usize,
    },
    Body {
        head: Request,
        start: usize,
        length: usize,
    },
    Whole(Request),
}

struct Waiting {
    stream: TcpStream,
    buf: Vec<u8>,
    part: Part,
    since: Instant,
    until: Instant,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Waiting>,
    /// When `next` was left last.
    left: Option<Instant>,
}

pub struct Listener {
    inner: TcpListener,
    queue: Mutex<Queue>,
    #[cfg(unix)]
    always: (
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
    most: usize,
    max_request: usize,
    slowest: u64,
    beside: bool,
    spool: Option<PathBuf>,
    spooled: AtomicU64,
}

/// A quarter of the files this process may have open, so its own work keeps the rest.
fn most_waiting() -> usize {
    #[cfg(unix)]
    {
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: getrlimit fills the struct it is given and keeps nothing of it.
        if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) } == 0 {
            let quarter = usize::try_from(limit.rlim_cur / 4).unwrap_or(MOST_WAITING);
            return quarter.clamp(8, MOST_WAITING);
        }
    }
    MOST_WAITING
}

/// No more files, for this process or the machine.
fn no_files(e: &std::io::Error) -> bool {
    #[cfg(unix)]
    {
        matches!(e.raw_os_error(), Some(libc::EMFILE | libc::ENFILE))
    }
    #[cfg(not(unix))]
    {
        let _ = e;
        false
    }
}

#[cfg(unix)]
fn always_ready() -> std::io::Result<(
    std::os::unix::net::UnixStream,
    std::os::unix::net::UnixStream,
)> {
    let (ours, other) = std::os::unix::net::UnixStream::pair()?;
    (&other).write_all(b".")?;
    Ok((ours, other))
}

#[cfg(unix)]
impl std::os::fd::AsFd for Listener {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        let queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.waiting.iter().any(Waiting::stirs) {
            self.always.0.as_fd()
        } else {
            self.inner.as_fd()
        }
    }
}

impl Listener {
    pub fn bind(addr: &str) -> Result<Listener, ServeError> {
        Listener::bind_with(addr, ListenOptions::default())
    }

    pub fn bind_with(addr: &str, options: ListenOptions) -> Result<Listener, ServeError> {
        let inner =
            TcpListener::bind(addr).map_err(|e| ServeError::Bind(format!("{addr}: {e}")))?;
        inner
            .set_nonblocking(true)
            .map_err(|e| ServeError::Bind(format!("{addr}: {e}")))?;
        Ok(Listener {
            inner,
            queue: Mutex::new(Queue::default()),
            #[cfg(unix)]
            always: always_ready().map_err(|e| ServeError::Bind(format!("{addr}: {e}")))?,
            most: most_waiting(),
            max_request: options.max_request.unwrap_or(MAX_REQUEST),
            slowest: options.slowest.unwrap_or(SLOWEST).max(1),
            beside: options.beside,
            spool: options.spool,
            spooled: AtomicU64::new(0),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, ServeError> {
        self.inner
            .local_addr()
            .map_err(|e| ServeError::Io(e.to_string()))
    }

    pub fn next(&self, timeout: Duration) -> Result<Option<(Request, TcpStream)>, ServeError> {
        let deadline = Instant::now() + timeout;
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.forgive();
        let found = self.wait(&mut queue, deadline);
        queue.left = Some(Instant::now());
        found
    }

    fn wait(
        &self,
        queue: &mut Queue,
        deadline: Instant,
    ) -> Result<Option<(Request, TcpStream)>, ServeError> {
        loop {
            loop {
                let more = self.accept_all(queue)?;
                self.hear_all(queue);
                if !(more && queue.make_room(self.most)) {
                    break;
                }
            }
            if let Some(whole) = queue.take_whole() {
                whole
                    .1
                    .set_nonblocking(false)
                    .map_err(|e| ServeError::Io(e.to_string()))?;
                return Ok(Some(whole));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            std::thread::sleep(left.min(Duration::from_millis(ACCEPT_POLL_MS)));
        }
    }

    /// Take every caller there is a place for; whether others may still stand outside.
    fn accept_all(&self, queue: &mut Queue) -> Result<bool, ServeError> {
        while queue.waiting.len() < self.most {
            match self.inner.accept() {
                Ok((stream, _)) => {
                    if stream.set_nonblocking(true).is_ok() {
                        let since = Instant::now();
                        queue.waiting.push_back(Waiting {
                            stream,
                            buf: Vec::new(),
                            part: Part::Head { searched: 0 },
                            since,
                            until: since + within(0, self.slowest),
                        });
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(false),
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::Interrupted | ErrorKind::ConnectionAborted
                    ) => {}
                Err(e) if no_files(&e) => {
                    if !queue.drop_oldest_part() {
                        return Ok(false);
                    }
                }
                Err(e) => return Err(ServeError::Io(format!("accept: {e}"))),
            }
        }
        Ok(true)
    }

    fn hear_all(&self, queue: &mut Queue) {
        let most_held = LEAST_HELD.max(self.max_request.saturating_mul(2));
        let mut held: usize = queue.waiting.iter().map(Waiting::held).sum();
        let mut i = 0;
        while i < queue.waiting.len() {
            let one = &mut queue.waiting[i];
            held -= one.held();
            let stays = one.hear(
                self.max_request,
                self.slowest,
                most_held - held.min(most_held),
            );
            if stays {
                held += one.held();
                i += 1;
            } else {
                queue.waiting.remove(i);
            }
        }
    }

    pub fn respond(
        &self,
        stream: TcpStream,
        status: u16,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(), ServeError> {
        let wire = encode_response(status, headers, body)?;
        if !self.beside {
            return send(&stream, &wire, None, self.slowest);
        }
        stream
            .set_nonblocking(true)
            .map_err(|e| ServeError::Io(e.to_string()))?;
        let mut sent = 0;
        while sent < wire.len() {
            match (&stream).write(&wire[sent..]) {
                Ok(0) => return Err(ServeError::Io("responding: the caller is gone".into())),
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(ServeError::Io(format!("responding: {e}"))),
            }
        }
        stream
            .set_nonblocking(false)
            .map_err(|e| ServeError::Io(e.to_string()))?;
        if sent == wire.len() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
            return Ok(());
        }
        beside(stream, wire[sent..].to_vec(), None, self.slowest)
    }

    pub fn respond_file(
        &self,
        stream: TcpStream,
        status: u16,
        headers: &[(String, String)],
        path: &Path,
    ) -> Result<(), ServeError> {
        let refused = |e: std::io::Error| ServeError::Response(format!("{}: {e}", path.display()));
        let file = File::open(path).map_err(refused)?;
        let length = file.metadata().map_err(refused)?.len();
        let head = encode_head(status, headers, length)?.into_bytes();
        if self.beside {
            beside(stream, head, Some((file, length)), self.slowest)
        } else {
            send(&stream, &head, Some((file, length)), self.slowest)
        }
    }
}

impl Queue {
    /// Give every caller back the time in which the server did its own work.
    fn forgive(&mut self) {
        let Some(left) = self.left.take() else {
            return;
        };
        let away = left.elapsed();
        if away > Duration::from_millis(OWN_WORK_MS) {
            for w in &mut self.waiting {
                w.since += away;
                w.until += away;
            }
        }
    }

    fn take_whole(&mut self) -> Option<(Request, TcpStream)> {
        let at = self
            .waiting
            .iter()
            .position(|w| matches!(w.part, Part::Whole(_)))?;
        let w = self.waiting.remove(at)?;
        match w.part {
            Part::Whole(req) => Some((req, w.stream)),
            _ => None,
        }
    }

    /// When every place is taken, the oldest half-sent request gives way, once it had its time.
    fn make_room(&mut self, most: usize) -> bool {
        if self.waiting.len() < most {
            return true;
        }
        let old = self.waiting.iter().find(|w| !w.is_whole());
        old.is_some_and(|w| w.since.elapsed() >= Duration::from_millis(PLACE_MS))
            && self.drop_oldest_part()
    }

    fn drop_oldest_part(&mut self) -> bool {
        let at = self.waiting.iter().position(|w| !w.is_whole());
        at.is_some_and(|i| self.waiting.remove(i).is_some())
    }
}

impl Waiting {
    fn is_whole(&self) -> bool {
        matches!(self.part, Part::Whole(_))
    }

    fn held(&self) -> usize {
        match &self.part {
            Part::Whole(req) => req.body.len(),
            _ => self.buf.len(),
        }
    }

    fn stirs(&self) -> bool {
        self.is_whole()
            || Instant::now() >= self.until
            || !matches!(
                self.stream.peek(&mut [0u8; 1]),
                Err(e) if e.kind() == ErrorKind::WouldBlock
            )
    }

    /// Read what has come; whether this caller keeps its place. `room` is what all callers
    /// together may still hold.
    fn hear(&mut self, max_request: usize, slowest: u64, room: usize) -> bool {
        let mut chunk = [0u8; 16 * 1024];
        while !self.is_whole() {
            let n = match (&self.stream).read(&mut chunk) {
                Ok(0) => return false,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    return Instant::now() < self.until
                        || self.refuse(408, "the request took too long");
                }
                Err(_) => return false,
            };
            self.buf.extend_from_slice(&chunk[..n]);
            if self.buf.len() > room {
                return self.refuse(503, "too many requests are on their way");
            }
            if let Err((status, why)) = self.step(max_request, slowest) {
                return self.refuse(status, &why);
            }
        }
        true
    }

    fn step(&mut self, max_request: usize, slowest: u64) -> Result<(), (u16, String)> {
        if let Part::Head { searched } = self.part {
            let from = searched.saturating_sub(3);
            let Some(end) = find(&self.buf[from..], b"\r\n\r\n").map(|i| from + i) else {
                if self.buf.len() > MAX_HEAD {
                    return Err((431, "the head of the request is too large".into()));
                }
                self.part = Part::Head {
                    searched: self.buf.len(),
                };
                return Ok(());
            };
            if end > MAX_HEAD {
                return Err((431, "the head of the request is too large".into()));
            }
            let (head, length) = parse_head(&self.buf[..end]).map_err(|e| (400, e.to_string()))?;
            let start = end + 4;
            let length = usize::try_from(length)
                .ok()
                .filter(|n| start.checked_add(*n).is_some_and(|all| all <= max_request))
                .ok_or_else(|| (413, "request too large".to_string()))?;
            self.until = Instant::now() + within(length as u64, slowest);
            self.part = Part::Body {
                head,
                start,
                length,
            };
        }
        if let Part::Body {
            head,
            start,
            length,
        } = &mut self.part
        {
            if self.buf.len() - *start >= *length {
                let mut req = head.clone();
                self.buf.truncate(*start + *length);
                req.body = self.buf.split_off(*start);
                self.buf = Vec::new();
                self.part = Part::Whole(req);
            }
        }
        Ok(())
    }

    /// One try to say why, and never a wait for it.
    fn refuse(&self, status: u16, why: &str) -> bool {
        if let Ok(wire) = encode_response(status, &[], why.as_bytes()) {
            let _ = (&self.stream).write(&wire);
            let _ = self.stream.shutdown(std::net::Shutdown::Both);
        }
        false
    }
}

impl Listener {
    pub fn spool_body(&self, body: &[u8]) -> Result<Option<PathBuf>, ServeError> {
        let Some(dir) = self.spool.as_ref().filter(|_| !body.is_empty()) else {
            return Ok(None);
        };
        let n = self.spooled.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{}-{n}.body", std::process::id()));
        std::fs::write(&path, body)
            .map_err(|e| ServeError::Io(format!("spooling a body to {}: {e}", path.display())))?;
        Ok(Some(path))
    }
}

struct Within<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl Write for Within<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::Error::new(
                ErrorKind::TimedOut,
                "the caller took the answer too slowly",
            ));
        }
        self.stream.set_write_timeout(Some(left))?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

fn send(
    stream: &TcpStream,
    bytes: &[u8],
    file: Option<(File, u64)>,
    slowest: u64,
) -> Result<(), ServeError> {
    let length = bytes.len() as u64 + file.as_ref().map_or(0, |(_, n)| *n);
    let mut out = Within {
        stream,
        until: Instant::now() + within(length, slowest),
    };
    out.write_all(bytes)
        .and_then(|()| match file {
            Some((mut file, _)) => copy(&mut file, &mut out).map(|_| ()),
            None => Ok(()),
        })
        .and_then(|()| out.flush())
        .map_err(|e| ServeError::Io(format!("responding: {e}")))?;
    let _ = stream.shutdown(std::net::Shutdown::Both);
    Ok(())
}

static BESIDE: AtomicUsize = AtomicUsize::new(0);

struct Leaving;

impl Leaving {
    fn new() -> Option<Self> {
        let one = Leaving;
        (BESIDE.fetch_add(1, Ordering::AcqRel) < MOST_BESIDE).then_some(one)
    }
}

impl Drop for Leaving {
    fn drop(&mut self) {
        BESIDE.fetch_sub(1, Ordering::AcqRel);
    }
}

fn beside(
    stream: TcpStream,
    bytes: Vec<u8>,
    file: Option<(File, u64)>,
    slowest: u64,
) -> Result<(), ServeError> {
    let leaving = Leaving::new()
        .ok_or_else(|| ServeError::Io("responding: too many answers are on their way".into()))?;
    std::thread::Builder::new()
        .name("blue-answer".into())
        .spawn(move || {
            let _leaving = leaving;
            let _ = send(&stream, &bytes, file, slowest);
        })
        .map(|_| ())
        .map_err(|e| ServeError::Io(format!("responding: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_exchange(addr: SocketAddr, wire: Vec<u8>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut c = TcpStream::connect(addr).unwrap();
            c.write_all(&wire).unwrap();
            let mut out = Vec::new();
            c.read_to_end(&mut out).unwrap();
            out
        })
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blue-serve-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_binary_body_over_the_default_limit_reaches_the_spool_intact() {
        let dir = scratch("spool");
        let l = Listener::bind_with(
            "127.0.0.1:0",
            ListenOptions {
                max_request: Some(4 * MAX_REQUEST),
                spool: Some(dir.clone()),
                ..ListenOptions::default()
            },
        )
        .unwrap();
        let body: Vec<u8> = (0..2 * MAX_REQUEST)
            .map(|i| (i % 251) as u8 | 0x80)
            .collect();
        let mut wire = format!(
            "POST /up HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        wire.extend_from_slice(&body);
        let client = raw_exchange(l.local_addr().unwrap(), wire);
        let (req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        let path = l.spool_body(&req.body).unwrap().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        l.respond(stream, 200, &[], b"ok").unwrap();
        client.join().unwrap();
    }

    #[test]
    fn a_request_past_the_limit_is_answered_413() {
        let l = Listener::bind_with(
            "127.0.0.1:0",
            ListenOptions {
                max_request: Some(64),
                spool: None,
                ..ListenOptions::default()
            },
        )
        .unwrap();
        let mut wire = b"POST /up HTTP/1.1\r\nContent-Length: 500\r\n\r\n".to_vec();
        wire.extend_from_slice(&[b'x'; 500]);
        let client = raw_exchange(l.local_addr().unwrap(), wire);
        assert!(l.next(Duration::from_millis(200)).unwrap().is_none());
        let out = client.join().unwrap();
        assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 413 "));
    }

    #[test]
    fn a_listener_with_no_spool_keeps_a_body_in_memory() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        assert_eq!(l.spool_body(b"x").unwrap(), None);
    }

    #[test]
    fn a_file_response_sends_every_byte_with_its_length() {
        let dir = scratch("file");
        let path = dir.join("b.bin");
        let bytes = vec![0xffu8, 0x00, 0xfe, 0x80];
        std::fs::write(&path, &bytes).unwrap();
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let client = raw_exchange(l.local_addr().unwrap(), b"GET /f HTTP/1.1\r\n\r\n".to_vec());
        let (_req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        l.respond_file(stream, 200, &[], &path).unwrap();
        let out = client.join().unwrap();
        assert!(out.ends_with(&bytes));
        assert!(String::from_utf8_lossy(&out).contains("Content-Length: 4\r\n"));
    }

    #[test]
    fn a_missing_file_is_refused_before_a_byte_is_sent() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let client = raw_exchange(l.local_addr().unwrap(), b"GET /f HTTP/1.1\r\n\r\n".to_vec());
        let (_req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        assert!(l
            .respond_file(
                stream.try_clone().unwrap(),
                200,
                &[],
                Path::new("/no/such/file")
            )
            .is_err());
        l.respond(stream, 404, &[], b"gone").unwrap();
        let out = client.join().unwrap();
        assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 404 "));
    }

    #[test]
    fn a_request_parses_once_its_body_is_complete() {
        let wire = b"POST /greet?name=x HTTP/1.1\r\nHost: h\r\nContent-Length: 2\r\n\r\nhi";
        for cut in 0..wire.len() {
            assert_eq!(parse_request(&wire[..cut]), Ok(None), "cut at {cut}");
        }
        let r = parse_request(wire).unwrap().unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.path, "/greet");
        assert_eq!(r.query, "name=x");
        assert_eq!(r.headers[0], ("host".into(), "h".into()));
        assert_eq!(r.body, b"hi");
    }

    #[test]
    fn malformed_requests_are_refused() {
        for wire in [
            &b"GET\r\n\r\n"[..],
            b"GET / HTTP/1.1 extra\r\n\r\n",
            b"GET nope HTTP/1.1\r\n\r\n",
            b"GET / SSH-2.0\r\n\r\n",
            b"GET / HTTP/1.1\r\nno colon\r\n\r\n",
            b"POST / HTTP/1.1\r\nContent-Length: x\r\n\r\n",
            b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        ] {
            assert!(
                parse_request(wire).is_err(),
                "{:?}",
                String::from_utf8_lossy(wire)
            );
        }
    }

    #[test]
    fn a_response_carries_its_length_and_closes() {
        let wire = encode_response(
            200,
            &[("Content-Type".into(), "text/plain".into())],
            b"hello",
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(wire).unwrap(),
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello"
        );
        assert!(encode_response(99, &[], b"").is_err());
        assert!(encode_response(200, &[("X".into(), "a\r\nb".into())], b"").is_err());
        assert!(encode_response(200, &[("content-length".into(), "1".into())], b"").is_err());
    }

    #[test]
    fn a_listener_answers_a_real_client_and_times_out_when_idle() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        assert!(l.next(Duration::from_millis(20)).unwrap().is_none());
        let client = std::thread::spawn(move || {
            super::super::http::request(
                "GET",
                &format!("http://{addr}/healthz"),
                &[],
                None,
                Duration::from_secs(5),
            )
            .unwrap()
        });
        let (req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(req.path, "/healthz");
        l.respond(stream, 200, &[], b"ok").unwrap();
        let resp = client.join().unwrap();
        assert_eq!((resp.status, resp.body.as_slice()), (200, &b"ok"[..]));
    }

    #[test]
    fn a_caller_who_dawdles_delays_nobody_else() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let slow: Vec<TcpStream> = (0..20)
            .map(|_| {
                let mut c = TcpStream::connect(addr).unwrap();
                c.write_all(b"GET / HT").unwrap();
                c
            })
            .collect();
        for _ in 0..3 {
            let client = raw_exchange(addr, b"GET /ok HTTP/1.1\r\n\r\n".to_vec());
            let began = Instant::now();
            let (req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
            assert_eq!(req.path, "/ok");
            assert!(began.elapsed() < Duration::from_secs(1));
            l.respond(stream, 200, &[], b"ok").unwrap();
            client.join().unwrap();
        }
        drop(slow);
    }

    #[test]
    fn a_request_sent_byte_by_byte_ends_at_its_deadline() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let drip = std::thread::spawn(move || {
            let mut c = TcpStream::connect(addr).unwrap();
            let began = Instant::now();
            for b in b"GET / HTTP/1.1\r\nX: ".iter().chain([b'a'; 200].iter()) {
                if c.write_all(&[*b]).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            began.elapsed()
        });
        assert!(l
            .next(Duration::from_millis(EXCHANGE_MS + 1_000))
            .unwrap()
            .is_none());
        assert!(l.queue.lock().unwrap().waiting.is_empty());
        assert!(drip.join().unwrap() < Duration::from_millis(EXCHANGE_MS + 2_000));
    }

    #[test]
    fn a_request_in_two_parts_is_whole_when_the_second_comes() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let mut c = TcpStream::connect(addr).unwrap();
        c.write_all(b"POST /p HTTP/1.1\r\nContent-Length: 4\r\n\r\nab")
            .unwrap();
        assert!(l.next(Duration::ZERO).unwrap().is_none());
        c.write_all(b"cd").unwrap();
        let (req, _stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(req.body, b"abcd");
    }

    #[test]
    fn a_caller_who_does_not_read_is_left() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        c.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        let (_req, stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        let mut out = Within {
            stream: &stream,
            until: Instant::now() + Duration::from_millis(300),
        };
        let began = Instant::now();
        assert!(out.write_all(&vec![0u8; 64 * 1024 * 1024]).is_err());
        assert!(began.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn the_time_for_an_exchange_grows_with_its_size() {
        assert_eq!(within(0, 1_000), Duration::from_secs(5));
        assert_eq!(within(10_000, 1_000), Duration::from_secs(15));
    }

    #[test]
    fn a_control_character_in_the_head_is_refused() {
        for head in [
            &b"GET /a\nforged HTTP/1.1\r\n\r\n"[..],
            b"GET /a\rb HTTP/1.1\r\n\r\n",
            b"GET /a\x1b[2J HTTP/1.1\r\n\r\n",
            b"GET /a HTTP/1.1\r\nX: a\nY: b\r\n\r\n",
            b"GET /a HTTP/1.1\r\nX: a\0\r\n\r\n",
        ] {
            assert!(matches!(parse_request(head), Err(ServeError::Request(_))));
        }
        assert!(parse_request(b"GET /a HTTP/1.1\r\nX: a\tb\r\n\r\n")
            .unwrap()
            .is_some());
    }

    #[cfg(unix)]
    #[test]
    fn a_listener_is_ready_when_a_half_sent_request_goes_on() {
        use std::os::fd::{AsFd, AsRawFd};
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let quiet = l.as_fd().as_raw_fd();
        assert_eq!(quiet, l.inner.as_fd().as_raw_fd());
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        c.write_all(b"GET /later").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert!(l.next(Duration::ZERO).unwrap().is_none());
        assert_eq!(l.as_fd().as_raw_fd(), quiet);
        c.write_all(b" HTTP/1.1\r\n\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(l.as_fd().as_raw_fd(), l.always.0.as_raw_fd());
        let (req, _stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(req.path, "/later");
        assert_eq!(l.as_fd().as_raw_fd(), quiet);
    }

    fn with(options: ListenOptions) -> (Listener, SocketAddr) {
        let l = Listener::bind_with("127.0.0.1:0", options).unwrap();
        let addr = l.local_addr().unwrap();
        (l, addr)
    }

    fn half(addr: SocketAddr, bytes: &[u8]) -> TcpStream {
        let mut c = TcpStream::connect(addr).unwrap();
        c.write_all(bytes).unwrap();
        c
    }

    fn told(mut c: TcpStream) -> String {
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut out = Vec::new();
        let _ = c.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn the_time_of_the_servers_own_work_is_no_callers() {
        let (l, addr) = with(ListenOptions {
            slowest: Some(1_000_000_000),
            ..ListenOptions::default()
        });
        let mut up = half(addr, b"POST /up HTTP/1.1\r\nContent-Length: 4\r\n\r\nab");
        std::thread::sleep(Duration::from_millis(50));
        assert!(l.next(Duration::ZERO).unwrap().is_none());
        std::thread::sleep(Duration::from_millis(EXCHANGE_MS + 1_000));
        assert!(l.next(Duration::from_millis(50)).unwrap().is_none());
        up.write_all(b"cd").unwrap();
        let (req, _stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(req.body, b"abcd");
    }

    #[test]
    fn short_naps_between_two_calls_still_count() {
        let (l, addr) = with(ListenOptions::default());
        let c = half(addr, b"GET / HT");
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(EXCHANGE_MS + 700) {
            assert!(l.next(Duration::ZERO).unwrap().is_none());
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(l.queue.lock().unwrap().waiting.is_empty());
        assert!(told(c).starts_with("HTTP/1.1 408 "));
    }

    #[test]
    fn a_declared_length_past_the_limit_is_refused_at_once() {
        let (l, addr) = with(ListenOptions::default());
        for length in ["18446744073709551615", "1048577", "1048576"] {
            let c = half(
                addr,
                format!("POST / HTTP/1.1\r\nContent-Length: {length}\r\n\r\n").as_bytes(),
            );
            assert!(l.next(Duration::from_millis(100)).unwrap().is_none());
            assert!(told(c).starts_with("HTTP/1.1 413 "), "{length}");
        }
    }

    #[test]
    fn whole_requests_keep_their_place_and_half_sent_ones_give_way() {
        let (mut l, addr) = with(ListenOptions::default());
        l.most = 8;
        let halves: Vec<_> = (0..12).map(|_| half(addr, b"GET /half")).collect();
        let wholes: Vec<_> = (0..12)
            .map(|_| half(addr, b"GET /whole HTTP/1.1\r\n\r\n"))
            .collect();
        for _ in 0..12 {
            let (req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
            assert_eq!(req.path, "/whole");
            assert!(l.queue.lock().unwrap().waiting.len() <= 8);
            l.respond(stream, 200, &[], b"ok").unwrap();
        }
        for c in wholes {
            assert!(told(c).starts_with("HTTP/1.1 200 "));
        }
        drop(halves);
    }

    #[test]
    fn a_whole_request_is_not_dropped_for_being_the_oldest() {
        let (mut l, addr) = with(ListenOptions::default());
        l.most = 8;
        let wholes: Vec<_> = (0..7)
            .map(|_| half(addr, b"GET /whole HTTP/1.1\r\n\r\n"))
            .collect();
        let halves: Vec<_> = (0..12).map(|_| half(addr, b"GET /half")).collect();
        for _ in &wholes {
            let (req, stream) = l.next(Duration::from_secs(1)).unwrap().unwrap();
            assert_eq!(req.path, "/whole");
            l.respond(stream, 200, &[], b"ok").unwrap();
            std::thread::sleep(Duration::from_millis(OWN_WORK_MS - 20));
        }
        for c in wholes {
            assert!(told(c).starts_with("HTTP/1.1 200 "));
        }
        drop(halves);
    }

    #[test]
    fn callers_together_hold_only_so_much() {
        let (l, addr) = with(ListenOptions {
            max_request: Some(5 * 1024 * 1024),
            ..ListenOptions::default()
        });
        let senders: Vec<_> = (0..6)
            .map(|_| {
                std::thread::spawn(move || {
                    let mut c = half(addr, b"POST / HTTP/1.1\r\nContent-Length: 5000000\r\n\r\n");
                    let _ = c.write_all(&vec![b'x'; 4_000_000]);
                    told(c)
                })
            })
            .collect();
        let began = Instant::now();
        let mut most = 0;
        while began.elapsed() < Duration::from_secs(3) {
            assert!(l.next(Duration::from_millis(20)).unwrap().is_none());
            let q = l.queue.lock().unwrap();
            most = most.max(q.waiting.iter().map(Waiting::held).sum());
        }
        assert!(most <= 10 * 1024 * 1024 + 16 * 1024, "{most}");
        drop(l);
        for s in senders {
            let _ = s.join();
        }
    }

    #[test]
    fn a_head_is_read_once_and_only_so_long() {
        let (l, addr) = with(ListenOptions::default());
        let c = std::thread::spawn(move || {
            let mut c = half(addr, b"GET / HTTP/1.1\r\nX: ");
            let _ = c.write_all(&vec![b'a'; 2 * MAX_HEAD]);
            told(c)
        });
        assert!(l.next(Duration::from_millis(500)).unwrap().is_none());
        assert!(l.queue.lock().unwrap().waiting.is_empty());
        let said = c.join().unwrap();
        assert!(
            said.is_empty() || said.starts_with("HTTP/1.1 431 "),
            "{said}"
        );
    }

    #[test]
    fn a_head_that_can_be_read_two_ways_is_refused() {
        for lines in [
            "Content-Length: 1\r\nContent-Length: 2",
            "Content-Length: 1\r\nContent-Length: 1",
            "Content-Length: +2",
            "Content-Length: ",
            "Content-Length: 1, 1",
            "X: a\r\n X-On-Behalf-Of: b",
            "X : a",
            "X\t: a",
        ] {
            let head = format!("GET / HTTP/1.1\r\n{lines}\r\n\r\n");
            assert!(parse_request(head.as_bytes()).is_err(), "{lines:?}");
        }
    }

    #[test]
    fn an_answer_beside_delays_nobody() {
        let (l, addr) = with(ListenOptions {
            beside: true,
            slowest: Some(1_000_000_000),
            ..ListenOptions::default()
        });
        let slow = half(addr, b"GET /big HTTP/1.1\r\n\r\n");
        let (_req, stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        let big = vec![b'x'; 32 * 1024 * 1024];
        let began = Instant::now();
        l.respond(stream, 200, &[], &big).unwrap();
        assert!(began.elapsed() < Duration::from_secs(1));
        let quick = raw_exchange(addr, b"GET /ok HTTP/1.1\r\n\r\n".to_vec());
        let (req, stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(req.path, "/ok");
        l.respond(stream, 200, &[], b"ok").unwrap();
        assert!(quick.join().unwrap().ends_with(b"ok"));
        let mut all = Vec::new();
        let mut slow = slow;
        slow.read_to_end(&mut all).unwrap();
        assert!(all.len() > big.len() && all.ends_with(b"xxx"));
    }

    #[cfg(unix)]
    #[test]
    fn without_files_left_the_server_goes_on() {
        const ALONE: &str = "BLUE_SERVE_FEW_FILES";
        if std::env::var_os(ALONE).is_none() {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "net::serve::tests::without_files_left_the_server_goes_on",
                ])
                .env(ALONE, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success() && said.contains("1 passed"), "{said}");
            return;
        }
        let few = libc::rlimit {
            rlim_cur: 64,
            rlim_max: 64,
        };
        // SAFETY: setrlimit reads the struct it is given and keeps nothing of it.
        assert_eq!(
            unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const few) },
            0
        );
        let (mut l, addr) = with(ListenOptions::default());
        assert_eq!(l.most, 16);
        l.most = MOST_WAITING;
        let mut callers = Vec::new();
        while let Ok(mut c) = TcpStream::connect(addr) {
            if c.write_all(b"GET /half").is_err() {
                break;
            }
            callers.push(c);
        }
        assert!(callers.len() > 20);
        assert!(l.next(Duration::from_millis(100)).unwrap().is_none());
        callers.truncate(2);
        callers.push(half(addr, b"GET /whole HTTP/1.1\r\n\r\n"));
        let (req, _stream) = l.next(Duration::from_secs(3)).unwrap().unwrap();
        assert_eq!(req.path, "/whole");
    }
}

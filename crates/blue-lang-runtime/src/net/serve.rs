use super::callers::{Callers, Line, Rules};
use std::fmt;
use std::fs::File;
use std::io::{copy, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const MAX_REQUEST: usize = 1024 * 1024;
/// The slowest a body or an answer may go, in bytes a second, before its caller is left.
pub const SLOWEST: u64 = 8 * 1024;
const MOST_HEADERS: usize = 100;
const MOST_WAITING: usize = 256;
/// How many callers are let in before those who are in are heard again.
const MOST_AT_ONCE: usize = 256;
const ACCEPT_POLL_MS: u64 = 5;
/// The time an answer has beside what its bytes take.
const ANSWER_MS: u64 = 5_000;
/// How long a caller may take nothing of an answer.
const STILL: Duration = Duration::from_secs(10);
/// What an answer may take before another one can have its place, as with a large body's turn.
const LEAVES_IN: Duration = Duration::from_secs(2);
/// How long the end of a program waits for the answers that are on their way.
const LAST_ANSWERS: Duration = Duration::from_secs(10);
const MOST_BESIDE: usize = 64;
const MOST_BESIDE_BYTES: usize = 64 * 1024 * 1024;
/// A file up to this is read and sent like any other answer.
const SMALL_FILE: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServeError {
    Bind(String),
    Io(String),
    Request(String),
    TooLarge(String),
    Response(String),
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::Bind(why) => write!(f, "cannot listen: {why}"),
            ServeError::Io(why) => write!(f, "{why}"),
            ServeError::Request(why) => write!(f, "malformed request: {why}"),
            ServeError::TooLarge(why) => write!(f, "{why}"),
            ServeError::Response(why) => write!(f, "bad response: {why}"),
        }
    }
}

impl std::error::Error for ServeError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub(super) fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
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
    Duration::from_millis(ANSWER_MS)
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
pub(super) fn parse_head(head: &[u8]) -> Result<(Request, u64), ServeError> {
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
        if headers.len() == MOST_HEADERS {
            return Err(ServeError::TooLarge(format!(
                "a request has at most {MOST_HEADERS} headers"
            )));
        }
        let (name, value) = l
            .split_once(':')
            .ok_or_else(|| bad(format!("header line {l:?}")))?;
        // A folded line starts with a space, so it has no name either.
        if !is_token(name) {
            return Err(bad(format!("header line {l:?}")));
        }
        headers.push((
            name.to_ascii_lowercase(),
            value.trim_matches([' ', '\t']).to_string(),
        ));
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
}

impl Line for TcpStream {
    fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        Read::read(&mut &*self, buf)
    }

    fn write(&self, bytes: &[u8]) -> std::io::Result<usize> {
        Write::write(&mut &*self, bytes)
    }

    fn end(&self) {
        let _ = self.shutdown(std::net::Shutdown::Write);
    }

    fn is_gone(&self) -> bool {
        matches!(self.peek(&mut [0u8; 1]), Ok(0))
    }

    fn has_news(&self) -> bool {
        !matches!(self.peek(&mut [0u8; 1]), Err(e) if e.kind() == ErrorKind::WouldBlock)
    }
}

pub struct Listener {
    inner: TcpListener,
    callers: Mutex<Callers<TcpStream>>,
    leaving: Arc<Leaving>,
    #[cfg(unix)]
    always: (
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
    slowest: u64,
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

/// What a failure to accept says about the listener: it is gone, there is no file left for
/// one more caller, or only that this one did not come.
enum Refused {
    Gone,
    NoFiles,
    NobodyCame,
}

fn refused(e: &std::io::Error) -> Refused {
    #[cfg(unix)]
    match e.raw_os_error() {
        Some(libc::EBADF | libc::EINVAL | libc::ENOTSOCK | libc::EFAULT) => return Refused::Gone,
        Some(libc::EMFILE | libc::ENFILE) => return Refused::NoFiles,
        _ => {}
    }
    let _ = e;
    Refused::NobodyCame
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
        let callers = self.callers.lock().unwrap_or_else(PoisonError::into_inner);
        if callers.stirs(Instant::now()) {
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
        let slowest = options.slowest.unwrap_or(SLOWEST).max(1);
        Ok(Listener {
            inner,
            callers: Mutex::new(Callers::new(Rules {
                places: most_waiting(),
                max_request: options.max_request.unwrap_or(MAX_REQUEST),
                slowest,
            })),
            leaving: Arc::new(Leaving::default()),
            #[cfg(unix)]
            always: always_ready().map_err(|e| ServeError::Bind(format!("{addr}: {e}")))?,
            slowest,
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
        let mut callers = self.callers.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            self.let_in(&mut callers)?;
            let came = callers.hear(Instant::now());
            if let Some((request, stream)) = callers.take() {
                stream
                    .set_nonblocking(false)
                    .map_err(|e| ServeError::Io(e.to_string()))?;
                return Ok(Some((request, stream)));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            if !came {
                std::thread::sleep(left.min(Duration::from_millis(ACCEPT_POLL_MS)));
            }
        }
    }

    fn let_in(&self, callers: &mut Callers<TcpStream>) -> Result<(), ServeError> {
        for _ in 0..MOST_AT_ONCE {
            if !callers.admits(Instant::now()) {
                break;
            }
            match self.inner.accept() {
                Ok((stream, _)) => {
                    if stream.set_nonblocking(true).is_ok() {
                        callers.enter(stream, Instant::now());
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => match refused(&e) {
                    Refused::Gone => return Err(ServeError::Io(format!("accept: {e}"))),
                    Refused::NoFiles if callers.drop_one() => {}
                    Refused::NoFiles => break,
                    Refused::NobodyCame => {}
                },
            }
        }
        Ok(())
    }

    /// The head of an answer alone, as HEAD asks, for a body of `length`.
    pub fn respond_head(
        &self,
        stream: TcpStream,
        status: u16,
        headers: &[(String, String)],
        length: u64,
    ) -> Result<(), ServeError> {
        self.answer(stream, encode_head(status, headers, length)?.into_bytes())
    }

    pub fn respond(
        &self,
        stream: TcpStream,
        status: u16,
        headers: &[(String, String)],
        body: &[u8],
    ) -> Result<(), ServeError> {
        self.answer(stream, encode_response(status, headers, body)?)
    }

    pub fn respond_file(
        &self,
        stream: TcpStream,
        status: u16,
        headers: &[(String, String)],
        path: &Path,
    ) -> Result<(), ServeError> {
        let refused = |e: std::io::Error| ServeError::Response(format!("{}: {e}", path.display()));
        let mut file = File::open(path).map_err(refused)?;
        let length = file.metadata().map_err(refused)?.len();
        if length <= SMALL_FILE {
            let mut body = Vec::new();
            file.read_to_end(&mut body).map_err(refused)?;
            return self.answer(stream, encode_response(status, headers, &body)?);
        }
        let head = encode_head(status, headers, length)?.into_bytes();
        self.leave(stream, head, Some((file, length)))
    }

    /// What the connection takes at once goes at once. The rest leaves beside the next request:
    /// nothing here ever waits for a caller.
    fn answer(&self, stream: TcpStream, wire: Vec<u8>) -> Result<(), ServeError> {
        let io = |e: std::io::Error| ServeError::Io(format!("responding: {e}"));
        stream.set_nonblocking(true).map_err(io)?;
        let mut sent = 0;
        while sent < wire.len() {
            match Line::write(&stream, &wire[sent..]) {
                Ok(0) => return Err(ServeError::Io("responding: the caller is gone".into())),
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(io(e)),
            }
        }
        stream.set_nonblocking(false).map_err(io)?;
        if sent == wire.len() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
            return Ok(());
        }
        self.leave(stream, wire[sent..].to_vec(), None)
    }

    fn leave(
        &self,
        stream: TcpStream,
        bytes: Vec<u8>,
        file: Option<(File, u64)>,
    ) -> Result<(), ServeError> {
        let io = |e: std::io::Error| ServeError::Io(format!("responding: {e}"));
        let ours = stream.try_clone().map_err(io)?;
        let Some(place) = Place::take(&self.leaving, ours, bytes.len(), Instant::now()) else {
            return Err(ServeError::Io(
                "responding: too many answers are on their way".into(),
            ));
        };
        let slowest = self.slowest;
        std::thread::Builder::new()
            .name("blue-answer".into())
            .spawn(move || {
                let _place = place;
                let _ = send(&stream, &bytes, file, slowest, STILL);
            })
            .map(|_| ())
            .map_err(io)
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
    still: Duration,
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
        self.stream.set_write_timeout(Some(left.min(self.still)))?;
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
    still: Duration,
) -> Result<(), ServeError> {
    let length = bytes.len() as u64 + file.as_ref().map_or(0, |(_, n)| *n);
    let mut out = Within {
        stream,
        until: Instant::now() + within(length, slowest),
        still,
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

/// The answers of one listener that are on their way.
#[derive(Default)]
struct Leaving(Mutex<Vec<OnItsWay>>);

struct OnItsWay {
    id: u64,
    since: Instant,
    bytes: usize,
    stream: TcpStream,
}

impl Leaving {
    fn all(&self) -> std::sync::MutexGuard<'_, Vec<OnItsWay>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Place {
    leaving: Arc<Leaving>,
    id: u64,
}

impl Place {
    /// A place for `bytes`; one answer alone may be larger than all the room. When there is
    /// none, the answers that are on their way longest are cut off, once they had `LEAVES_IN`.
    fn take(leaving: &Arc<Leaving>, stream: TcpStream, bytes: usize, now: Instant) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut all = leaving.all();
        let fits = |all: &[OnItsWay]| {
            let held: usize = all.iter().map(|a| a.bytes).sum();
            all.is_empty()
                || (all.len() < MOST_BESIDE && held.saturating_add(bytes) <= MOST_BESIDE_BYTES)
        };
        while !fits(&all) {
            // They stand in the order they came.
            if now.saturating_duration_since(all[0].since) < LEAVES_IN {
                return None;
            }
            let _ = all.remove(0).stream.shutdown(std::net::Shutdown::Both);
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        all.push(OnItsWay {
            id,
            since: now,
            bytes,
            stream,
        });
        Some(Place {
            leaving: leaving.clone(),
            id,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.leaving.all().retain(|a| a.id != self.id);
    }
}

impl Drop for Listener {
    /// A program that answers and ends has not lost its answer.
    fn drop(&mut self) {
        let until = Instant::now() + LAST_ANSWERS;
        while !self.leaving.all().is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(ACCEPT_POLL_MS));
        }
    }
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
            .next(Duration::from_millis(ANSWER_MS + 2_500))
            .unwrap()
            .is_none());
        assert!(l.callers.lock().unwrap().is_idle());
        assert!(drip.join().unwrap() < Duration::from_millis(ANSWER_MS + 3_000));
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
            still: STILL,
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
    fn short_naps_between_two_calls_still_count() {
        let (l, addr) = with(ListenOptions::default());
        let c = half(addr, b"GET / HT");
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(ANSWER_MS + 700) {
            assert!(l.next(Duration::ZERO).unwrap().is_none());
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(l.callers.lock().unwrap().is_idle());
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
    fn who_sends_it_all_the_same_hears_why_it_was_refused() {
        let (l, addr) = with(ListenOptions::default());
        let c = std::thread::spawn(move || {
            let mut c = half(addr, b"POST / HTTP/1.1\r\nContent-Length: 5000000\r\n\r\n");
            c.write_all(&vec![b'x'; 5_000_000]).unwrap();
            told(c)
        });
        assert!(l.next(Duration::from_secs(1)).unwrap().is_none());
        assert!(c.join().unwrap().starts_with("HTTP/1.1 413 "));
    }

    #[test]
    fn a_head_has_only_so_many_headers_and_a_strange_space_is_no_space() {
        let head = |n: usize| {
            let lines: String = (0..n).map(|i| format!("x{i}: a\r\n")).collect();
            format!("GET / HTTP/1.1\r\n{lines}\r\n")
        };
        assert!(parse_request(head(100).as_bytes()).is_ok());
        let e = parse_request(head(101).as_bytes()).unwrap_err();
        assert!(matches!(e, ServeError::TooLarge(_)));
        let odd = "GET / HTTP/1.1\r\nContent-Length:\u{a0}2\r\n\r\nab";
        assert!(parse_request(odd.as_bytes()).is_err());
    }

    #[test]
    fn a_caller_who_takes_nothing_is_left_and_places_are_the_listeners_own() {
        let (_keep, there) = with(ListenOptions::default());
        let wire = || TcpStream::connect(there).unwrap();
        let leaving = Arc::new(Leaving::default());
        let now = Instant::now();
        let all: Vec<_> = (0..MOST_BESIDE)
            .map(|_| Place::take(&leaving, wire(), 1, now).unwrap())
            .collect();
        assert!(Place::take(&leaving, wire(), 1, now + LEAVES_IN / 2).is_none());
        assert!(Place::take(&Arc::new(Leaving::default()), wire(), 1, now).is_some());
        let later = Place::take(&leaving, wire(), 1, now + LEAVES_IN).unwrap();
        assert_eq!(leaving.all().len(), MOST_BESIDE);
        drop((all, later));
        assert!(leaving.all().is_empty());
        let large = Place::take(&leaving, wire(), 2 * MOST_BESIDE_BYTES, now).unwrap();
        assert!(Place::take(&leaving, wire(), 1, now).is_none());
        drop(large);
        assert!(Place::take(&leaving, wire(), 1, now).is_some());

        let (l, addr) = with(ListenOptions::default());
        let _deaf = half(addr, b"GET / HTTP/1.1\r\n\r\n");
        let (_req, stream) = l.next(Duration::from_secs(2)).unwrap().unwrap();
        let began = Instant::now();
        let big = vec![b'x'; 32 * 1024 * 1024];
        assert!(send(&stream, &big, None, SLOWEST, Duration::from_millis(300)).is_err());
        assert!(began.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_head_is_read_once_and_only_so_long() {
        let (l, addr) = with(ListenOptions::default());
        let c = std::thread::spawn(move || {
            let mut c = half(addr, b"GET / HTTP/1.1\r\nX: ");
            let _ = c.write_all(&vec![b'a'; 2 * super::super::callers::MAX_HEAD]);
            told(c)
        });
        assert!(l.next(Duration::from_millis(500)).unwrap().is_none());
        assert!(l.callers.lock().unwrap().is_idle());
        let said = c.join().unwrap();
        assert!(said.starts_with("HTTP/1.1 431 "), "{said}");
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
        let (l, addr) = with(ListenOptions::default());
        assert_eq!(l.callers.lock().unwrap().rules.places, 16);
        l.callers.lock().unwrap().rules.places = MOST_WAITING;
        // As many as there are files for, then a few files back for the server's side: how many
        // are free differs, since tests beside this one can leave some open in this process.
        let mut halves = Vec::new();
        while let Ok(mut c) = TcpStream::connect(addr) {
            c.write_all(b"GET /half").unwrap();
            halves.push(c);
        }
        assert!(halves.len() > 20);
        halves.truncate(halves.len() - 8);
        let _whole = half(addr, b"GET /whole HTTP/1.1\r\n\r\n");
        let (req, _stream) = l.next(Duration::from_secs(3)).unwrap().unwrap();
        assert_eq!(req.path, "/whole");
    }

    #[test]
    fn readers_who_take_nothing_stop_no_server_and_lose_their_place() {
        let (l, addr) = with(ListenOptions::default());
        let big = vec![b'x'; 8 * 1024 * 1024];
        let mut deaf = Vec::new();
        for _ in 0..10 {
            deaf.push(half(addr, b"GET /big HTTP/1.1\r\n\r\n"));
            let (_req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
            let began = Instant::now();
            let _ = l.respond(stream, 200, &[], &big);
            assert!(
                began.elapsed() < Duration::from_secs(1),
                "the loop waited for a caller"
            );
        }
        std::thread::sleep(LEAVES_IN + Duration::from_millis(100));
        let mut good = half(addr, b"GET /big HTTP/1.1\r\n\r\n");
        let (_req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        l.respond(stream, 200, &[], &big).unwrap();
        let mut all = Vec::new();
        good.read_to_end(&mut all).unwrap();
        assert!(all.len() > big.len());
        drop(deaf);
    }

    #[test]
    fn the_last_answer_is_whole_when_the_listener_ends() {
        let (l, addr) = with(ListenOptions::default());
        let slow = std::thread::spawn(move || {
            let mut c = half(addr, b"GET /big HTTP/1.1\r\n\r\n");
            std::thread::sleep(Duration::from_millis(300));
            let mut all = Vec::new();
            c.read_to_end(&mut all).unwrap();
            all.len()
        });
        let (_req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        let big = vec![b'x'; 16 * 1024 * 1024];
        l.respond(stream, 200, &[], &big).unwrap();
        let leaving = l.leaving.clone();
        assert!(!leaving.all().is_empty());
        drop(l);
        assert!(leaving.all().is_empty(), "the end did not wait");
        assert!(slow.join().unwrap() > big.len());
    }
}

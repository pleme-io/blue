use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::io::{copy, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const MAX_REQUEST: usize = 1024 * 1024;
const EXCHANGE_MS: u64 = 5_000;
const SLOWEST_BYTES_A_MS: u64 = 64;
const MOST_WAITING: usize = 256;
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

fn within(length: u64) -> Duration {
    Duration::from_millis(EXCHANGE_MS + length / SLOWEST_BYTES_A_MS)
}

fn declared_length(headers: &[(String, String)]) -> Result<usize, ServeError> {
    match headers.iter().find(|(k, _)| k == "content-length") {
        Some((_, v)) => v
            .parse::<usize>()
            .map_err(|_| bad(format!("content-length {v:?}"))),
        None => Ok(0),
    }
}

pub fn parse_request(buf: &[u8]) -> Result<Option<Request>, ServeError> {
    let Some(end) = find(buf, b"\r\n\r\n") else {
        return Ok(None);
    };
    let head = std::str::from_utf8(&buf[..end]).map_err(|_| bad("headers are not UTF-8"))?;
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
        if !is_token(name.trim()) {
            return Err(bad(format!("header line {l:?}")));
        }
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    if headers
        .iter()
        .any(|(k, v)| k == "transfer-encoding" && !v.eq_ignore_ascii_case("identity"))
    {
        return Err(bad("a chunked request body is not accepted"));
    }
    let len = declared_length(&headers)?;
    let rest = &buf[end + 4..];
    if rest.len() < len {
        return Ok(None);
    }
    Ok(Some(Request {
        method: method.to_string(),
        path,
        query,
        headers,
        body: rest[..len].to_vec(),
    }))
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
        409 => "Conflict",
        413 => "Content Too Large",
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
}

struct Waiting {
    stream: TcpStream,
    buf: Vec<u8>,
    until: Instant,
    sized: bool,
}

enum Heard {
    Whole(Request),
    Part,
    Gone,
}

pub struct Listener {
    inner: TcpListener,
    waiting: Mutex<VecDeque<Waiting>>,
    #[cfg(unix)]
    always: (
        std::os::unix::net::UnixStream,
        std::os::unix::net::UnixStream,
    ),
    max_request: usize,
    spool: Option<PathBuf>,
    spooled: AtomicU64,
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
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.iter().any(Waiting::stirs) {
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
            waiting: Mutex::new(VecDeque::new()),
            #[cfg(unix)]
            always: always_ready().map_err(|e| ServeError::Bind(format!("{addr}: {e}")))?,
            max_request: options.max_request.unwrap_or(MAX_REQUEST),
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
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            self.accept_all(&mut waiting)?;
            let mut i = 0;
            while i < waiting.len() {
                match waiting[i].hear(self.max_request) {
                    Heard::Part => i += 1,
                    Heard::Gone => {
                        waiting.remove(i);
                    }
                    Heard::Whole(req) => {
                        let Some(done) = waiting.remove(i) else {
                            continue;
                        };
                        done.stream
                            .set_nonblocking(false)
                            .map_err(|e| ServeError::Io(e.to_string()))?;
                        return Ok(Some((req, done.stream)));
                    }
                }
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let pause = Duration::from_millis(ACCEPT_POLL_MS);
            if left.is_zero() {
                return Ok(None);
            }
            std::thread::sleep(left.min(pause));
        }
    }

    fn accept_all(&self, waiting: &mut VecDeque<Waiting>) -> Result<(), ServeError> {
        for _ in 0..MOST_WAITING {
            match self.inner.accept() {
                Ok((stream, _)) => {
                    if stream.set_nonblocking(true).is_err() {
                        continue;
                    }
                    if waiting.len() == MOST_WAITING {
                        waiting.pop_front();
                    }
                    waiting.push_back(Waiting {
                        stream,
                        buf: Vec::new(),
                        until: Instant::now() + within(0),
                        sized: false,
                    });
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::Interrupted | ErrorKind::ConnectionAborted
                    ) => {}
                Err(e) => return Err(ServeError::Io(format!("accept: {e}"))),
            }
        }
        Ok(())
    }
}

impl Waiting {
    fn stirs(&self) -> bool {
        Instant::now() >= self.until
            || !matches!(
                self.stream.peek(&mut [0u8; 1]),
                Err(e) if e.kind() == ErrorKind::WouldBlock
            )
    }

    fn hear(&mut self, max_request: usize) -> Heard {
        let mut chunk = [0u8; 16 * 1024];
        loop {
            let n = match (&self.stream).read(&mut chunk) {
                Ok(0) => return Heard::Gone,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    return if Instant::now() < self.until {
                        Heard::Part
                    } else {
                        Heard::Gone
                    };
                }
                Err(_) => return Heard::Gone,
            };
            self.buf.extend_from_slice(&chunk[..n]);
            if self.buf.len() > max_request {
                return self.refuse(413, b"request too large");
            }
            match parse_request(&self.buf) {
                Ok(Some(req)) => return Heard::Whole(req),
                Ok(None) => self.size(),
                Err(e) => return self.refuse(400, e.to_string().as_bytes()),
            }
            if Instant::now() >= self.until {
                return Heard::Gone;
            }
        }
    }

    fn size(&mut self) {
        if self.sized {
            return;
        }
        let Some(end) = find(&self.buf, b"\r\n\r\n") else {
            return;
        };
        self.sized = true;
        let length = std::str::from_utf8(&self.buf[..end])
            .ok()
            .and_then(|head| {
                head.split("\r\n").find_map(|l| {
                    let (name, value) = l.split_once(':')?;
                    name.trim()
                        .eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<u64>().ok())?
                })
            })
            .unwrap_or(0);
        self.until = Instant::now() + within(length);
    }

    fn refuse(&self, status: u16, why: &[u8]) -> Heard {
        if let Ok(wire) = encode_response(status, &[], why) {
            let _ = (&self.stream).write(&wire);
            let _ = self.stream.shutdown(std::net::Shutdown::Both);
        }
        Heard::Gone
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

impl<'a> Within<'a> {
    fn new(stream: &'a TcpStream, length: u64) -> Self {
        Within {
            stream,
            until: Instant::now() + within(length),
        }
    }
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

pub fn respond(
    stream: &TcpStream,
    status: u16,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<(), ServeError> {
    let wire = encode_response(status, headers, body)?;
    let mut s = Within::new(stream, wire.len() as u64);
    s.write_all(&wire)
        .and_then(|()| s.flush())
        .map_err(|e| ServeError::Io(format!("responding: {e}")))?;
    let _ = stream.shutdown(std::net::Shutdown::Both);
    Ok(())
}

pub fn respond_file(
    stream: &TcpStream,
    status: u16,
    headers: &[(String, String)],
    path: &Path,
) -> Result<(), ServeError> {
    let mut file =
        File::open(path).map_err(|e| ServeError::Response(format!("{}: {e}", path.display())))?;
    let length = file
        .metadata()
        .map_err(|e| ServeError::Response(format!("{}: {e}", path.display())))?
        .len();
    let head = encode_head(status, headers, length)?;
    let mut s = Within::new(stream, length);
    s.write_all(head.as_bytes())
        .and_then(|()| copy(&mut file, &mut s).map(|_| ()))
        .and_then(|()| s.flush())
        .map_err(|e| ServeError::Io(format!("responding: {e}")))?;
    let _ = stream.shutdown(std::net::Shutdown::Both);
    Ok(())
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
        respond(&stream, 200, &[], b"ok").unwrap();
        client.join().unwrap();
    }

    #[test]
    fn a_request_past_the_limit_is_answered_413() {
        let l = Listener::bind_with(
            "127.0.0.1:0",
            ListenOptions {
                max_request: Some(64),
                spool: None,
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
        respond_file(&stream, 200, &[], &path).unwrap();
        let out = client.join().unwrap();
        assert!(out.ends_with(&bytes));
        assert!(String::from_utf8_lossy(&out).contains("Content-Length: 4\r\n"));
    }

    #[test]
    fn a_missing_file_is_refused_before_a_byte_is_sent() {
        let l = Listener::bind("127.0.0.1:0").unwrap();
        let client = raw_exchange(l.local_addr().unwrap(), b"GET /f HTTP/1.1\r\n\r\n".to_vec());
        let (_req, stream) = l.next(Duration::from_secs(5)).unwrap().unwrap();
        assert!(respond_file(&stream, 200, &[], Path::new("/no/such/file")).is_err());
        respond(&stream, 404, &[], b"gone").unwrap();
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
        respond(&stream, 200, &[], b"ok").unwrap();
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
            respond(&stream, 200, &[], b"ok").unwrap();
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
        assert!(l.waiting.lock().unwrap().is_empty());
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
        assert_eq!(within(0), Duration::from_secs(5));
        assert_eq!(within(640_000), Duration::from_secs(15));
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
}

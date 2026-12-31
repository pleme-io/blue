//! Host-side network primitives — NATS and HTTP, over std TCP.
//!
//! Installed by [`crate::sys::install_sys_stdlib`], so they are host imports
//! like every other sys name: absent from the wasm build, and granted to a
//! frame only through `Capability::Network`.
//!
//! ```text
//! nats_connect(url[, timeout_ms])             → connection
//! nats_publish(conn, subject, payload[, reply]) → nil
//! nats_inbox(conn)                            → a fresh reply subject
//! nats_request(conn, subject, payload, ms)    → the reply's payload
//! nats_subscribe(conn, subject[, queue])      → subscription
//! nats_next_message(sub, ms)                  → {subject:, payload:, reply:} or nil
//! nats_unsubscribe(sub)                       → nil
//! nats_close(conn)                            → nil
//! http_request(method, url, headers, body, ms) → {status:, headers:, body:}
//! http_pipe(method, url, headers, body_file, ms) → {status:, headers:, body_file:}
//! tcp_connect_ms(host, port, ms)              → connect time in ms, or [:error, why, detail]
//! tcp_listen(addr)                            → listener
//! udp_open(addr)                              → a bound datagram socket
//! udp_send(socket, bytes, to)                 → whether it went out
//! udp_read(socket[, :peek])                   → (bytes from), or nil
//! net_ends(x)                                 → {here, there}
//! tcp_port(listener)                          → the bound port
//! tcp_accept(listener)                        → connection, or nil when none waits
//! tcp_connect(addr, ms)                       → connection
//! tcp_read(conn, max)                         → bytes, [] when none are ready, nil once closed
//! tcp_write(conn, bytes)                      → how many went out, 0 when the socket is full
//! tcp_close(x)                                → nil
//! http_listen(addr[, opts])                   → listener
//! http_listener_port(listener)                → the bound port
//! http_next_request(listener, ms)             → {method:, path:, query:, headers:, body:, exchange:} or nil
//! http_respond(exchange, status, headers, body) → nil
//! pg_connect(url[, timeout_ms])               → connection
//! pg_query(conn, sql, params)                 → {columns:, rows:, command:}
//! pg_execute(conn, sql)                       → [command tag, …]
//! pg_close(conn)                              → nil
//! resp_connect(host, port, password, tls[, ms]) → connection
//! resp_command(conn, args)                    → the reply
//! resp_pipeline(conn, commands)               → [reply, …]
//! resp_next(conn, ms)                         → the next pushed reply or nil
//! resp_close(conn)                            → nil
//! ```
//!
//! A connection and a subscription are opaque `Value::Foreign` handles. Every
//! failure raises, naming the primitive; the one absence that is an answer is
//! `nats_next_message`'s nil when nothing arrived in time.

mod callers;
pub(crate) mod datagram;
pub mod http;
pub mod nats;
pub mod pg;
pub mod pipe;
pub mod resp;
pub mod serve;
pub mod stream;
pub mod tls;

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Map, MapKey, Value};

use crate::sys::{arg_int, arg_str};

const DEFAULT_CONNECT_MS: i64 = 5_000;

/// `host`, `host:port`, `[v6]` or `[v6]:port`.
pub fn split_host_port(s: &str, default_port: u16) -> Result<(String, u16), String> {
    let (host, port) = if let Some(rest) = s.strip_prefix('[') {
        let (h, after) = rest.split_once(']').ok_or("unclosed [ in host")?;
        (h, after.strip_prefix(':'))
    } else {
        match s.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (s, None),
        }
    };
    if host.is_empty() {
        return Err("no host".into());
    }
    let port = match port {
        Some(p) => p.parse().map_err(|_| format!("bad port {p:?}"))?,
        None => default_port,
    };
    Ok((host.to_string(), port))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialFailure {
    Unresolved,
    Timeout,
    Refused,
    Unreachable,
    Failed,
}

impl DialFailure {
    pub fn keyword(self) -> &'static str {
        match self {
            DialFailure::Unresolved => "unresolved",
            DialFailure::Timeout => "timeout",
            DialFailure::Refused => "refused",
            DialFailure::Unreachable => "unreachable",
            DialFailure::Failed => "failed",
        }
    }

    fn of(e: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        match e.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => DialFailure::Timeout,
            ErrorKind::ConnectionRefused => DialFailure::Refused,
            ErrorKind::HostUnreachable
            | ErrorKind::NetworkUnreachable
            | ErrorKind::AddrNotAvailable
            | ErrorKind::NetworkDown => DialFailure::Unreachable,
            _ => DialFailure::Failed,
        }
    }
}

#[derive(Debug)]
pub struct Dialed {
    pub stream: TcpStream,
    pub elapsed: Duration,
}

pub fn dial_timed(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<Dialed, (DialFailure, String)> {
    let addrs: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|_| {
            (
                DialFailure::Unresolved,
                format!("{host}:{port}: unresolved"),
            )
        })?
        .collect();
    let mut last = (
        DialFailure::Unresolved,
        format!("{host}:{port}: no address"),
    );
    let deadline = Instant::now() + timeout;
    for addr in addrs {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            last = (DialFailure::Timeout, format!("{host}:{port}: timed out"));
            break;
        }
        let start = Instant::now();
        match TcpStream::connect_timeout(&addr, left) {
            Ok(stream) => {
                let elapsed = start.elapsed();
                let _ = stream.set_nodelay(true);
                return Ok(Dialed { stream, elapsed });
            }
            Err(e) => {
                // The kind's own word, never the OS's errno text: a refused
                // connection is "refused" on every runtime, where the raw
                // io::Error Display carries "(os error 111)" here and a
                // different number under wasi — one message, all hosts.
                let kind = DialFailure::of(&e);
                last = (kind, format!("{host}:{port}: {}", kind.keyword()))
            }
        }
    }
    Err(last)
}

pub fn dial(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, String> {
    dial_timed(host, port, timeout)
        .map(|d| d.stream)
        .map_err(|(_, detail)| detail)
}

struct NatsConnection(Mutex<nats::Client>, crate::handles::Counted);

struct NatsSubscription {
    conn: Arc<NatsConnection>,
    sid: u64,
}

type Span = tatara_lisp::Span;

fn connection(
    v: &Value,
    fname: &'static str,
    span: Span,
) -> Result<Arc<NatsConnection>, EvalError> {
    if let Value::Foreign(any) = v {
        if let Ok(conn) = Arc::downcast::<NatsConnection>(any.clone()) {
            return Ok(conn);
        }
    }
    Err(EvalError::native_fn(
        fname,
        format!(
            "expected a NATS connection from nats_connect, got {}",
            v.type_name()
        ),
        span,
    ))
}

fn subscription(
    v: &Value,
    fname: &'static str,
    span: Span,
) -> Result<Arc<NatsSubscription>, EvalError> {
    if let Value::Foreign(any) = v {
        if let Ok(sub) = Arc::downcast::<NatsSubscription>(any.clone()) {
            return Ok(sub);
        }
    }
    Err(EvalError::native_fn(
        fname,
        format!(
            "expected a subscription from nats_subscribe, got {}",
            v.type_name()
        ),
        span,
    ))
}

fn with_client<T>(
    conn: &NatsConnection,
    fname: &'static str,
    span: Span,
    f: impl FnOnce(&mut nats::Client) -> Result<T, nats::NatsError>,
) -> Result<T, EvalError> {
    let mut client = conn
        .0
        .lock()
        .map_err(|_| EvalError::native_fn(fname, "the connection's lock is poisoned", span))?;
    f(&mut client).map_err(|e| EvalError::native_fn(fname, e.to_string(), span))
}

pub(crate) fn arg_ms(
    v: &Value,
    fname: &'static str,
    span: Span,
    zero_ok: bool,
) -> Result<Duration, EvalError> {
    let ms = arg_int(v, fname, span)?;
    if ms < 0 || (ms == 0 && !zero_ok) {
        return Err(EvalError::native_fn(
            fname,
            format!(
                "timeout must be {} milliseconds, got {ms}",
                if zero_ok { ">= 0" } else { "> 0" }
            ),
            span,
        ));
    }
    Ok(Duration::from_millis(ms as u64))
}

fn text(bytes: &[u8]) -> Value {
    Value::Str(Arc::from(String::from_utf8_lossy(bytes).as_ref()))
}

pub(crate) fn record(fields: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in fields {
        m.insert(MapKey::Keyword(Arc::from(k)), v);
    }
    Value::Map(Arc::new(m))
}

fn header_text(v: &Value, fname: &'static str, span: Span) -> Result<String, EvalError> {
    match v {
        Value::Str(s) | Value::Keyword(s) | Value::Symbol(s) => Ok(s.to_string()),
        Value::Int(n) => Ok(n.to_string()),
        other => Err(EvalError::native_fn(
            fname,
            format!(
                "a header name or value must be a string, got {}",
                other.type_name()
            ),
            span,
        )),
    }
}

/// nil, a map, or a list of `[name, value]` pairs. A malformed entry raises
/// rather than being skipped: a dropped `Authorization` would send the
/// request unauthenticated.
fn headers_arg(
    v: &Value,
    fname: &'static str,
    span: Span,
) -> Result<Vec<(String, String)>, EvalError> {
    match v {
        Value::Nil => Ok(Vec::new()),
        Value::Map(m) => {
            let mut out = Vec::with_capacity(m.len());
            for (k, val) in m.iter() {
                let name = match k {
                    MapKey::Str(s) | MapKey::Keyword(s) | MapKey::Symbol(s) => s.to_string(),
                    other => {
                        return Err(EvalError::native_fn(
                            fname,
                            format!("a header name must be a string, got {other:?}"),
                            span,
                        ));
                    }
                };
                out.push((name, header_text(val, fname, span)?));
            }
            out.sort();
            Ok(out)
        }
        Value::List(items) => items
            .iter()
            .map(|it| match it {
                Value::List(kv) if kv.len() == 2 => Ok((
                    header_text(&kv[0], fname, span)?,
                    header_text(&kv[1], fname, span)?,
                )),
                _ => Err(EvalError::native_fn(
                    fname,
                    "each header must be a [name, value] pair",
                    span,
                )),
            })
            .collect(),
        other => Err(EvalError::native_fn(
            fname,
            format!(
                "headers must be nil, a map or [[name, value], …], got {}",
                other.type_name()
            ),
            span,
        )),
    }
}

pub fn install_net<H: 'static>(interp: &mut Interpreter<H>) {
    install_nats(interp);
    install_http(interp);
    install_tcp(interp);
    stream::install(interp);
    install_serve(interp);
    install_pg(interp);
    install_resp(interp);
}

fn install_nats<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "nats_connect",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let url = arg_str(&args[0], "nats_connect", span)?;
            let timeout = match args.get(1) {
                Some(v) => arg_ms(v, "nats_connect", span, false)?,
                None => Duration::from_millis(DEFAULT_CONNECT_MS as u64),
            };
            let client = nats::Client::connect(&url, timeout)
                .map_err(|e| EvalError::native_fn("nats_connect", format!("{url}: {e}"), span))?;
            Ok(Value::Foreign(Arc::new(NatsConnection(
                Mutex::new(client),
                crate::handles::Counted::opened(),
            ))))
        },
    );

    interp.register_fn(
        "nats_publish",
        Arity::Range(3, 4),
        |args: &[Value], _h: &mut H, span| {
            let conn = connection(&args[0], "nats_publish", span)?;
            let subject = arg_str(&args[1], "nats_publish", span)?;
            let payload = arg_str(&args[2], "nats_publish", span)?;
            let reply = match args.get(3) {
                None | Some(Value::Nil) => None,
                Some(v) => Some(arg_str(v, "nats_publish", span)?),
            };
            with_client(&conn, "nats_publish", span, |c| {
                c.publish(&subject, reply.as_deref(), payload.as_bytes())
            })?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "nats_request",
        Arity::Exact(4),
        |args: &[Value], _h: &mut H, span| {
            let conn = connection(&args[0], "nats_request", span)?;
            let subject = arg_str(&args[1], "nats_request", span)?;
            let payload = arg_str(&args[2], "nats_request", span)?;
            let timeout = arg_ms(&args[3], "nats_request", span, false)?;
            let reply = with_client(&conn, "nats_request", span, |c| {
                c.request(&subject, payload.as_bytes(), timeout)
            })?;
            Ok(text(&reply.payload))
        },
    );

    interp.register_fn(
        "nats_subscribe",
        Arity::Range(2, 3),
        |args: &[Value], _h: &mut H, span| {
            let conn = connection(&args[0], "nats_subscribe", span)?;
            let subject = arg_str(&args[1], "nats_subscribe", span)?;
            let queue = match args.get(2) {
                Some(v) => Some(arg_str(v, "nats_subscribe", span)?),
                None => None,
            };
            let sid = with_client(&conn, "nats_subscribe", span, |c| {
                c.subscribe(&subject, queue.as_deref())
            })?;
            Ok(Value::Foreign(Arc::new(NatsSubscription { conn, sid })))
        },
    );

    interp.register_fn(
        "nats_next_message",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let sub = subscription(&args[0], "nats_next_message", span)?;
            let timeout = arg_ms(&args[1], "nats_next_message", span, true)?;
            let next = with_client(&sub.conn, "nats_next_message", span, |c| {
                c.next_message(sub.sid, timeout)
            })?;
            Ok(next.map_or(Value::Nil, |m| {
                let status = m.status();
                record(vec![
                    ("subject", Value::Str(Arc::from(m.subject))),
                    ("payload", text(&m.payload)),
                    (
                        "status",
                        status.map_or(Value::Nil, |n| Value::Int(i64::from(n))),
                    ),
                    ("headers", m.headers.as_deref().map_or(Value::Nil, text)),
                    (
                        "reply",
                        m.reply.map_or(Value::Nil, |r| Value::Str(Arc::from(r))),
                    ),
                ])
            }))
        },
    );

    interp.register_fn(
        "nats_inbox",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let conn = connection(&args[0], "nats_inbox", span)?;
            let inbox = with_client(&conn, "nats_inbox", span, |c| Ok(c.new_inbox()))?;
            Ok(Value::Str(Arc::from(inbox)))
        },
    );

    interp.register_fn(
        "nats_unsubscribe",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let sub = subscription(&args[0], "nats_unsubscribe", span)?;
            with_client(&sub.conn, "nats_unsubscribe", span, |c| {
                c.unsubscribe(sub.sid)
            })?;
            Ok(Value::Nil)
        },
    );

    interp.register_fn(
        "nats_close",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let conn = connection(&args[0], "nats_close", span)?;
            with_client(&conn, "nats_close", span, |c| {
                c.close();
                Ok(())
            })?;
            conn.1.close();
            Ok(Value::Nil)
        },
    );
}

/// The timeout of a request to a host this process has not measured, or of
/// every request under `BLUE_TIMEOUT=fixed` (rule R16).
const UNMEASURED: std::time::Duration = std::time::Duration::from_secs(30);

/// The least a measured timeout is, so one fast answer never makes the next
/// request's deadline too tight to cross a busy network.
const MEASURED_FLOOR: std::time::Duration = std::time::Duration::from_secs(1);

/// How many times the slowest answer a host gave its measured timeout is.
const MEASURED_TIMES: u32 = 10;

/// The slowest answer each host has given this process, by `host:port`.
static SLOWEST: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, std::time::Duration>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// The `host:port` of an http(s) url, the key its latency is kept under.
fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

/// The timeout of a request whose `timeout_ms` is nil (rule R16): ten times
/// the slowest answer its host has given this process, at least
/// [`MEASURED_FLOOR`], or [`UNMEASURED`] for a host it has not heard from.
/// `BLUE_TIMEOUT=fixed`, the switch the `kitei` registry names, keeps every
/// such request at [`UNMEASURED`].
fn measured_timeout(url: &str) -> std::time::Duration {
    if crate::kitei::switched_off("R16") {
        return UNMEASURED;
    }
    SLOWEST
        .lock()
        .ok()
        .and_then(|m| m.get(&host_of(url)).copied())
        .map_or(UNMEASURED, |slowest| {
            (slowest * MEASURED_TIMES).max(MEASURED_FLOOR)
        })
}

/// Record that `url`'s host answered in `took`.
fn answered_in(url: &str, took: std::time::Duration) {
    if let Ok(mut m) = SLOWEST.lock() {
        let slowest = m.entry(host_of(url)).or_default();
        *slowest = (*slowest).max(took);
    }
}

/// The requests R15 sends again: [`crate::effects::SAFE_METHODS`].
const RETRIED_METHODS: [&str; 3] = crate::effects::SAFE_METHODS;

/// How many times an idempotent request is sent again after a transient
/// failure, and the pause before each, doubling.
const RETRIES: u32 = 2;
const RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(50);

/// `send` within `timeout`, sent again (rule R15) when the method is
/// idempotent and the failure transient: the connection refused or reset
/// ([`http::HttpError::Io`]), never a timeout, a refusal or a malformed
/// answer. Every try shares the one deadline, so the caller's timeout still
/// bounds the call; each retry is counted in `--timings` as `retried`.
/// `BLUE_RETRY=off`, the switch the `kitei` registry names for R15, sends it
/// once.
fn retried<T>(
    method: &str,
    timeout: std::time::Duration,
    mut send: impl FnMut(std::time::Duration) -> Result<T, http::HttpError>,
) -> Result<T, http::HttpError> {
    let deadline = std::time::Instant::now() + timeout;
    let again = RETRIED_METHODS.contains(&method.to_ascii_uppercase().as_str())
        && !crate::kitei::switched_off("R15");
    let mut pause = RETRY_PAUSE;
    let mut tries = 0;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match send(left) {
            Err(http::HttpError::Io(_)) if again && tries < RETRIES && left > pause * 2 => {
                tries += 1;
                crate::timings::count("retried", 1);
                std::thread::sleep(pause);
                pause *= 2;
            }
            other => return other,
        }
    }
}

/// One HTTP request's arguments, read on the caller's thread so it can be
/// sent from another.
struct Request {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout: std::time::Duration,
}

impl Request {
    fn of(args: &[Value], fname: &'static str, span: Span) -> Result<Request, EvalError> {
        let method = arg_str(&args[0], fname, span)?.to_string();
        let url = arg_str(&args[1], fname, span)?.to_string();
        let headers = headers_arg(&args[2], fname, span)?;
        let body = match &args[3] {
            Value::Nil => None,
            other => Some(arg_str(other, fname, span)?.to_string()),
        };
        let timeout = match &args[4] {
            Value::Nil => measured_timeout(&url),
            given => arg_ms(given, fname, span, false)?,
        };
        Ok(Request {
            method,
            url,
            headers,
            body,
            timeout,
        })
    }

    fn send(&self) -> Result<http::Response, String> {
        let started = std::time::Instant::now();
        let resp = retried(&self.method, self.timeout, |left| {
            http::request(
                &self.method,
                &self.url,
                &self.headers,
                self.body.as_deref().map(str::as_bytes),
                left,
            )
        })
        .map_err(|e| e.to_string())?;
        answered_in(&self.url, started.elapsed());
        Ok(resp)
    }
}

fn answer(resp: http::Response) -> Value {
    record(vec![
        ("status", Value::Int(i64::from(resp.status))),
        (
            "headers",
            Value::list(
                resp.headers
                    .into_iter()
                    .map(|(k, v)| {
                        Value::list(vec![Value::Str(Arc::from(k)), Value::Str(Arc::from(v))])
                    })
                    .collect::<Vec<_>>(),
            ),
        ),
        ("body", text(&resp.body)),
    ])
}

fn install_http<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "http_request",
        Arity::Exact(5),
        |args: &[Value], _h: &mut H, span| {
            let req = Request::of(args, "http_request", span)?;
            req.send()
                .map(answer)
                .map_err(|e| EvalError::native_fn("http_request", e, span))
        },
    );

    interp.register_fn(
        "http_batch",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let rows = match &args[0] {
                Value::List(rows) => rows.to_vec(),
                Value::Nil => Vec::new(),
                other => {
                    return Err(EvalError::type_mismatch("list", other.type_name(), span));
                }
            };
            let reqs = rows
                .iter()
                .map(|row| match row {
                    Value::List(r) if r.len() == 5 => Request::of(&r.to_vec(), "http_batch", span),
                    other => Err(EvalError::native_fn(
                        "http_batch",
                        format!(
                            "each request is [method, url, headers, body, timeout_ms], got {}",
                            other.type_name()
                        ),
                        span,
                    )),
                })
                .collect::<Result<Vec<_>, _>>()?;
            let sent: Vec<Result<http::Response, String>> = if reqs.len() < 2 {
                reqs.iter().map(Request::send).collect()
            } else {
                std::thread::scope(|scope| {
                    let running: Vec<_> = reqs
                        .iter()
                        .map(|r| {
                            std::thread::Builder::new()
                                .spawn_scoped(scope, || r.send())
                                .map_err(|_| r)
                        })
                        .collect();
                    running
                        .into_iter()
                        .map(|t| match t {
                            Ok(handle) => handle
                                .join()
                                .unwrap_or_else(|_| Err("the request's thread died".into())),
                            Err(r) => r.send(),
                        })
                        .collect()
                })
            };
            if sent.len() > 1 {
                crate::timings::count("batched", 1);
            }
            let mut out = Vec::with_capacity(sent.len());
            for r in sent {
                out.push(answer(
                    r.map_err(|e| EvalError::native_fn("http_batch", e, span))?,
                ));
            }
            Ok(Value::list(out))
        },
    );

    interp.register_fn(
        "http_pipe",
        Arity::Exact(5),
        |args: &[Value], _h: &mut H, span| {
            let method = arg_str(&args[0], "http_pipe", span)?.to_string();
            let url = arg_str(&args[1], "http_pipe", span)?.to_string();
            let headers = headers_arg(&args[2], "http_pipe", span)?;
            let body_file = match &args[3] {
                Value::Nil => None,
                other => Some(std::path::PathBuf::from(
                    arg_str(other, "http_pipe", span)?.as_ref(),
                )),
            };
            let timeout = arg_ms(&args[4], "http_pipe", span, false)?;
            let piped = pipe::pipe(&method, &url, &headers, body_file.as_deref(), timeout)
                .map_err(|e| EvalError::native_fn("http_pipe", e.to_string(), span))?;
            let body = match piped.body_file {
                Some(path) => Value::Str(Arc::from(path.to_string_lossy().as_ref())),
                None => Value::Nil,
            };
            Ok(record(vec![
                ("status", Value::Int(i64::from(piped.status))),
                ("headers", pairs(piped.headers)),
                ("body_file", body),
            ]))
        },
    );
}

fn install_tcp<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "tcp_connect_ms",
        Arity::Exact(3),
        |args: &[Value], _h: &mut H, span| {
            let host = arg_str(&args[0], "tcp_connect_ms", span)?;
            let port = arg_int(&args[1], "tcp_connect_ms", span)?;
            let port = u16::try_from(port)
                .ok()
                .filter(|p| *p != 0)
                .ok_or_else(|| {
                    EvalError::native_fn(
                        "tcp_connect_ms",
                        format!("port must be 1..=65535, got {port}"),
                        span,
                    )
                })?;
            let timeout = arg_ms(&args[2], "tcp_connect_ms", span, false)?;
            Ok(match dial_timed(&host, port, timeout) {
                Ok(d) => {
                    drop(d.stream);
                    Value::Int(i64::try_from(d.elapsed.as_millis()).unwrap_or(i64::MAX))
                }
                Err((why, detail)) => Value::list(vec![
                    Value::Keyword(Arc::from("error")),
                    Value::Keyword(Arc::from(why.keyword())),
                    Value::Str(Arc::from(detail)),
                ]),
            })
        },
    );
}

struct HttpListener(serve::Listener, crate::handles::Counted);

#[cfg(unix)]
impl std::os::fd::AsFd for HttpListener {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.0.as_fd()
    }
}

#[cfg(not(unix))]
#[must_use]
pub(crate) fn fd_of(v: &Value) -> Option<blue_lang_proc::readiness::Pollable> {
    stream::fd_of(v)
}

#[cfg(unix)]
#[must_use]
pub(crate) fn fd_of(v: &Value) -> Option<blue_lang_proc::readiness::Pollable> {
    if let Value::Foreign(any) = v {
        if let Ok(l) = std::sync::Arc::downcast::<HttpListener>(any.clone()) {
            return Some(l as blue_lang_proc::readiness::Pollable);
        }
    }
    stream::fd_of(v)
}

struct HttpExchange {
    stream: Mutex<Option<TcpStream>>,
    listener: Arc<HttpListener>,
    head_only: bool,
    spooled: Option<std::path::PathBuf>,
}

fn listener(v: &Value, fname: &'static str, span: Span) -> Result<Arc<HttpListener>, EvalError> {
    if let Value::Foreign(any) = v {
        if let Ok(l) = Arc::downcast::<HttpListener>(any.clone()) {
            return Ok(l);
        }
    }
    Err(EvalError::native_fn(
        fname,
        format!(
            "expected a listener from http_listen, got {}",
            v.type_name()
        ),
        span,
    ))
}

fn exchange(v: &Value, fname: &'static str, span: Span) -> Result<Arc<HttpExchange>, EvalError> {
    let inner = match v {
        Value::Map(m) => m.get(&MapKey::Keyword(Arc::from("exchange"))).cloned(),
        other => Some(other.clone()),
    };
    if let Some(Value::Foreign(any)) = inner {
        if let Ok(x) = Arc::downcast::<HttpExchange>(any) {
            return Ok(x);
        }
    }
    Err(EvalError::native_fn(
        fname,
        format!(
            "expected a request from http_next_request, got {}",
            v.type_name()
        ),
        span,
    ))
}

fn pairs(headers: Vec<(String, String)>) -> Value {
    Value::list(
        headers
            .into_iter()
            .map(|(k, v)| Value::list(vec![Value::Str(Arc::from(k)), Value::Str(Arc::from(v))]))
            .collect::<Vec<_>>(),
    )
}

fn response_file(body: &Value) -> Option<std::path::PathBuf> {
    let Value::Map(m) = body else { return None };
    match m.get(&MapKey::Keyword(Arc::from("file"))) {
        Some(Value::Str(path)) => Some(std::path::PathBuf::from(path.as_ref())),
        _ => None,
    }
}

fn listen_options(given: Option<&Value>, span: Span) -> Result<serve::ListenOptions, EvalError> {
    let mut options = serve::ListenOptions::default();
    let Some(given) = given else {
        return Ok(options);
    };
    let Value::Map(m) = given else {
        return Err(EvalError::native_fn(
            "http_listen",
            format!("options are a record, got {}", given.type_name()),
            span,
        ));
    };
    if let Some(v) = m.get(&MapKey::Keyword(Arc::from("max_request"))) {
        let n = arg_int(v, "http_listen", span)?;
        options.max_request =
            Some(usize::try_from(n).ok().filter(|n| *n > 0).ok_or_else(|| {
                EvalError::native_fn(
                    "http_listen",
                    format!("max_request {n} is not positive"),
                    span,
                )
            })?);
    }
    if let Some(v) = m.get(&MapKey::Keyword(Arc::from("spool"))) {
        options.spool = Some(std::path::PathBuf::from(
            arg_str(v, "http_listen", span)?.to_string(),
        ));
    }
    if let Some(v) = m.get(&MapKey::Keyword(Arc::from("slowest"))) {
        let n = arg_int(v, "http_listen", span)?;
        options.slowest = Some(u64::try_from(n).ok().filter(|n| *n > 0).ok_or_else(|| {
            EvalError::native_fn("http_listen", format!("slowest {n} is not positive"), span)
        })?);
    }
    if let Some(v) = m.get(&MapKey::Keyword(Arc::from("beside"))) {
        let Value::Bool(on) = v else {
            return Err(EvalError::native_fn(
                "http_listen",
                format!("beside is true or false, got {}", v.type_name()),
                span,
            ));
        };
        options.beside = *on;
    }
    Ok(options)
}

fn install_serve<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "http_listen",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let addr = arg_str(&args[0], "http_listen", span)?;
            let options = listen_options(args.get(1), span)?;
            let l = serve::Listener::bind_with(&addr, options)
                .map_err(|e| EvalError::native_fn("http_listen", e.to_string(), span))?;
            Ok(Value::Foreign(Arc::new(HttpListener(
                l,
                crate::handles::Counted::opened(),
            ))))
        },
    );

    interp.register_fn(
        "http_listener_port",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let l = listener(&args[0], "http_listener_port", span)?;
            let addr =
                l.0.local_addr()
                    .map_err(|e| EvalError::native_fn("http_listener_port", e.to_string(), span))?;
            Ok(Value::Int(i64::from(addr.port())))
        },
    );

    interp.register_fn(
        "http_next_request",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let l = listener(&args[0], "http_next_request", span)?;
            let timeout = arg_ms(&args[1], "http_next_request", span, true)?;
            let next =
                l.0.next(timeout)
                    .map_err(|e| EvalError::native_fn("http_next_request", e.to_string(), span))?;
            let Some((req, stream)) = next else {
                return Ok(Value::Nil);
            };
            let spooled =
                l.0.spool_body(&req.body)
                    .map_err(|e| EvalError::native_fn("http_next_request", e.to_string(), span))?;
            let body = if spooled.is_some() && req.body.len() > serve::MAX_REQUEST {
                Value::Str(Arc::from(""))
            } else {
                text(&req.body)
            };
            let head_only = req.method == "HEAD";
            let mut fields = vec![
                ("method", Value::Str(Arc::from(req.method))),
                ("path", Value::Str(Arc::from(req.path))),
                ("query", Value::Str(Arc::from(req.query))),
                ("headers", pairs(req.headers)),
                ("body", body),
            ];
            if let Some(path) = &spooled {
                fields.push((
                    "body_file",
                    Value::Str(Arc::from(path.to_string_lossy().as_ref())),
                ));
            }
            fields.push((
                "exchange",
                Value::Foreign(Arc::new(HttpExchange {
                    stream: Mutex::new(Some(stream)),
                    listener: l.clone(),
                    head_only,
                    spooled,
                })),
            ));
            Ok(record(fields))
        },
    );

    interp.register_fn(
        "http_respond",
        Arity::Exact(4),
        |args: &[Value], _h: &mut H, span| {
            let x = exchange(&args[0], "http_respond", span)?;
            let status = arg_int(&args[1], "http_respond", span)?;
            let status = u16::try_from(status).map_err(|_| {
                EvalError::native_fn("http_respond", format!("{status} is not a status"), span)
            })?;
            let headers = headers_arg(&args[2], "http_respond", span)?;
            let file = response_file(&args[3]);
            let body = match (&args[3], &file) {
                (_, Some(_)) | (Value::Nil, _) => String::new(),
                (other, None) => arg_str(other, "http_respond", span)?.to_string(),
            };
            let stream = x
                .stream
                .lock()
                .map_err(|_| {
                    EvalError::native_fn("http_respond", "the exchange's lock is poisoned", span)
                })?
                .take()
                .ok_or_else(|| {
                    EvalError::native_fn("http_respond", "this request was already answered", span)
                })?;
            let l = &x.listener.0;
            let answered = match &file {
                Some(path) if x.head_only => {
                    let length = std::fs::metadata(path).map_err(|e| {
                        EvalError::native_fn(
                            "http_respond",
                            format!("{}: {e}", path.display()),
                            span,
                        )
                    })?;
                    l.respond_head(stream, status, &headers, length.len())
                }
                None if x.head_only => l.respond_head(stream, status, &headers, body.len() as u64),
                Some(path) => l.respond_file(stream, status, &headers, path),
                None => l.respond(stream, status, &headers, body.as_bytes()),
            };
            if let Some(spooled) = &x.spooled {
                let _ = std::fs::remove_file(spooled);
            }
            answered.map_err(|e| EvalError::native_fn("http_respond", e.to_string(), span))?;
            Ok(Value::Nil)
        },
    );
}

struct PgConnection(Mutex<Option<pg::Conn>>, crate::handles::Counted);

fn pg_conn(v: &Value, fname: &'static str, span: Span) -> Result<Arc<PgConnection>, EvalError> {
    if let Value::Foreign(any) = v {
        if let Ok(c) = Arc::downcast::<PgConnection>(any.clone()) {
            return Ok(c);
        }
    }
    Err(EvalError::native_fn(
        fname,
        format!(
            "expected a Postgres connection from pg_connect, got {}",
            v.type_name()
        ),
        span,
    ))
}

fn with_pg<T>(
    conn: &PgConnection,
    fname: &'static str,
    span: Span,
    f: impl FnOnce(&mut pg::Conn) -> Result<T, pg::PgError>,
) -> Result<T, EvalError> {
    let mut guard = conn
        .0
        .lock()
        .map_err(|_| EvalError::native_fn(fname, "the connection's lock is poisoned", span))?;
    let c = guard
        .as_mut()
        .ok_or_else(|| EvalError::native_fn(fname, "the connection is closed", span))?;
    f(c).map_err(|e| EvalError::native_fn(fname, e.to_string(), span))
}

fn pg_param(v: &Value, span: Span) -> Result<pg::Param, EvalError> {
    Ok(match v {
        Value::Nil => pg::Param::Null,
        Value::Bool(b) => pg::Param::Text(if *b { "t" } else { "f" }.to_string()),
        Value::Int(n) => pg::Param::Text(n.to_string()),
        Value::Float(x) => pg::Param::Text(x.to_string()),
        Value::Str(s) | Value::Keyword(s) => pg::Param::Text(s.to_string()),
        other => {
            return Err(EvalError::native_fn(
                "pg_query",
                format!(
                    "a parameter is nil, true/false, a number or text, got {}",
                    other.type_name()
                ),
                span,
            ))
        }
    })
}

fn pg_cell(type_oid: i32, cell: pg::Cell) -> Value {
    match cell {
        pg::Cell::Null => Value::Nil,
        pg::Cell::Text(t) => match type_oid {
            16 => Value::Bool(t == "t"),
            20 | 21 | 23 | 26 => t
                .parse()
                .map_or(Value::Str(Arc::from(t.as_str())), Value::Int),
            700 | 701 => t
                .parse()
                .map_or(Value::Str(Arc::from(t.as_str())), Value::Float),
            _ => Value::Str(Arc::from(t)),
        },
    }
}

fn install_pg<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "pg_connect",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let url = arg_str(&args[0], "pg_connect", span)?;
            let timeout = match args.get(1) {
                Some(v) => arg_ms(v, "pg_connect", span, false)?,
                None => Duration::from_millis(DEFAULT_CONNECT_MS as u64),
            };
            let target = pg::parse_url(&url)
                .map_err(|e| EvalError::native_fn("pg_connect", e.to_string(), span))?;
            let conn = pg::Conn::connect(&target, timeout).map_err(|e| {
                EvalError::native_fn(
                    "pg_connect",
                    format!("{}:{}/{}: {e}", target.host, target.port, target.database),
                    span,
                )
            })?;
            Ok(Value::Foreign(Arc::new(PgConnection(
                Mutex::new(Some(conn)),
                crate::handles::Counted::opened(),
            ))))
        },
    );

    interp.register_fn(
        "pg_query",
        Arity::Exact(3),
        |args: &[Value], _h: &mut H, span| {
            let conn = pg_conn(&args[0], "pg_query", span)?;
            let sql = arg_str(&args[1], "pg_query", span)?;
            let params = match &args[2] {
                Value::Nil => Vec::new(),
                Value::List(xs) => xs
                    .iter()
                    .map(|v| pg_param(v, span))
                    .collect::<Result<Vec<_>, _>>()?,
                other => {
                    return Err(EvalError::native_fn(
                        "pg_query",
                        format!("params must be a list, got {}", other.type_name()),
                        span,
                    ))
                }
            };
            let out = with_pg(&conn, "pg_query", span, |c| c.query(&sql, &params))?;
            let names: Vec<Value> = out
                .columns
                .iter()
                .map(|c| Value::Str(Arc::from(c.name.as_str())))
                .collect();
            let rows: Vec<Value> = out
                .rows
                .into_iter()
                .map(|row| {
                    Value::map(out.columns.iter().zip(row).map(|(col, cell)| {
                        (
                            MapKey::Str(Arc::from(col.name.as_str())),
                            pg_cell(col.type_oid, cell),
                        )
                    }))
                })
                .collect();
            Ok(record(vec![
                ("columns", Value::list(names)),
                ("rows", Value::list(rows)),
                (
                    "command",
                    out.commands
                        .last()
                        .map_or(Value::Nil, |c| Value::Str(Arc::from(c.as_str()))),
                ),
            ]))
        },
    );

    interp.register_fn(
        "pg_execute",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let conn = pg_conn(&args[0], "pg_execute", span)?;
            let sql = arg_str(&args[1], "pg_execute", span)?;
            let out = with_pg(&conn, "pg_execute", span, |c| c.execute(&sql))?;
            Ok(Value::list(
                out.commands
                    .into_iter()
                    .map(|c| Value::Str(Arc::from(c)))
                    .collect::<Vec<_>>(),
            ))
        },
    );

    interp.register_fn(
        "pg_close",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let conn = pg_conn(&args[0], "pg_close", span)?;
            let mut guard = conn.0.lock().map_err(|_| {
                EvalError::native_fn("pg_close", "the connection's lock is poisoned", span)
            })?;
            if let Some(mut c) = guard.take() {
                c.close();
            }
            conn.1.close();
            Ok(Value::Nil)
        },
    );
}

struct RespConnection {
    client: Mutex<resp::Client>,
    timeout: Duration,
    counted: crate::handles::Counted,
}

fn resp_conn(v: &Value, fname: &'static str, span: Span) -> Result<Arc<RespConnection>, EvalError> {
    if let Value::Foreign(any) = v {
        if let Ok(c) = Arc::downcast::<RespConnection>(any.clone()) {
            return Ok(c);
        }
    }
    Err(EvalError::native_fn(
        fname,
        format!(
            "expected a RESP connection from resp_connect, got {}",
            v.type_name()
        ),
        span,
    ))
}

fn with_resp<T>(
    conn: &RespConnection,
    fname: &'static str,
    span: Span,
    f: impl FnOnce(&mut resp::Client, Duration) -> Result<T, resp::RespError>,
) -> Result<T, EvalError> {
    let mut client = conn
        .client
        .lock()
        .map_err(|_| EvalError::native_fn(fname, "the connection's lock is poisoned", span))?;
    f(&mut client, conn.timeout).map_err(|e| EvalError::native_fn(fname, e.to_string(), span))
}

fn resp_args(v: &Value, fname: &'static str, span: Span) -> Result<Vec<Vec<u8>>, EvalError> {
    let Value::List(items) = v else {
        return Err(EvalError::native_fn(
            fname,
            format!("a command is a list of words, got {}", v.type_name()),
            span,
        ));
    };
    if items.is_empty() {
        return Err(EvalError::native_fn(
            fname,
            "a command names at least its verb",
            span,
        ));
    }
    items
        .iter()
        .map(|a| match a {
            Value::Str(s) | Value::Keyword(s) => Ok(s.as_bytes().to_vec()),
            Value::Int(n) => Ok(n.to_string().into_bytes()),
            Value::Float(x) => Ok(x.to_string().into_bytes()),
            other => Err(EvalError::native_fn(
                fname,
                format!(
                    "a command word is text or a number, got {}",
                    other.type_name()
                ),
                span,
            )),
        })
        .collect()
}

fn resp_value(r: resp::Reply, fname: &'static str, span: Span) -> Result<Value, EvalError> {
    Ok(match r {
        resp::Reply::Simple(s) => Value::Str(Arc::from(s)),
        resp::Reply::Bulk(b) => text(&b),
        resp::Reply::Int(n) => Value::Int(n),
        resp::Reply::Nil => Value::Nil,
        resp::Reply::Error(e) => {
            return Err(EvalError::native_fn(
                fname,
                format!("server error: {e}"),
                span,
            ))
        }
        resp::Reply::Array(items) => Value::list(
            items
                .into_iter()
                .map(|i| resp_value(i, fname, span))
                .collect::<Result<Vec<_>, _>>()?,
        ),
    })
}

fn install_resp<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "resp_connect",
        Arity::Range(4, 5),
        |args: &[Value], _h: &mut H, span| {
            let host = arg_str(&args[0], "resp_connect", span)?;
            let port = arg_int(&args[1], "resp_connect", span)?;
            let port = u16::try_from(port)
                .ok()
                .filter(|p| *p != 0)
                .ok_or_else(|| {
                    EvalError::native_fn(
                        "resp_connect",
                        format!("port must be 1..=65535, got {port}"),
                        span,
                    )
                })?;
            let password = match &args[2] {
                Value::Nil => None,
                other => Some(arg_str(other, "resp_connect", span)?.to_string()),
            };
            let tls = match &args[3] {
                Value::Bool(b) => *b,
                other => {
                    return Err(EvalError::native_fn(
                        "resp_connect",
                        format!("tls is true or false, got {}", other.type_name()),
                        span,
                    ))
                }
            };
            let timeout = match args.get(4) {
                Some(v) => arg_ms(v, "resp_connect", span, false)?,
                None => Duration::from_millis(DEFAULT_CONNECT_MS as u64),
            };
            let target = resp::Target {
                host: host.to_string(),
                port,
                password,
                tls,
            };
            let client = resp::Client::connect(&target, timeout).map_err(|e| {
                EvalError::native_fn("resp_connect", format!("{host}:{port}: {e}"), span)
            })?;
            Ok(Value::Foreign(Arc::new(RespConnection {
                client: Mutex::new(client),
                timeout,
                counted: crate::handles::Counted::opened(),
            })))
        },
    );

    interp.register_fn(
        "resp_command",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let conn = resp_conn(&args[0], "resp_command", span)?;
            let words = resp_args(&args[1], "resp_command", span)?;
            let reply = with_resp(&conn, "resp_command", span, |c, t| c.command(&words, t))?;
            resp_value(reply, "resp_command", span)
        },
    );

    interp.register_fn(
        "resp_pipeline",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let conn = resp_conn(&args[0], "resp_pipeline", span)?;
            let Value::List(cmds) = &args[1] else {
                return Err(EvalError::native_fn(
                    "resp_pipeline",
                    format!(
                        "commands are a list of commands, got {}",
                        args[1].type_name()
                    ),
                    span,
                ));
            };
            let cmds = cmds
                .iter()
                .map(|c| resp_args(c, "resp_pipeline", span))
                .collect::<Result<Vec<_>, _>>()?;
            let replies = with_resp(&conn, "resp_pipeline", span, |c, t| c.pipeline(&cmds, t))?;
            Ok(Value::list(
                replies
                    .into_iter()
                    .map(|r| resp_value(r, "resp_pipeline", span))
                    .collect::<Result<Vec<_>, _>>()?,
            ))
        },
    );

    interp.register_fn(
        "resp_next",
        Arity::Exact(2),
        |args: &[Value], _h: &mut H, span| {
            let conn = resp_conn(&args[0], "resp_next", span)?;
            let timeout = arg_ms(&args[1], "resp_next", span, true)?;
            match with_resp(&conn, "resp_next", span, |c, _| c.next(timeout))? {
                Some(r) => resp_value(r, "resp_next", span),
                None => Ok(Value::Nil),
            }
        },
    );

    interp.register_fn(
        "resp_close",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let conn = resp_conn(&args[0], "resp_close", span)?;
            with_resp(&conn, "resp_close", span, |c, _| {
                c.close();
                Ok(())
            })?;
            conn.counted.close();
            Ok(Value::Nil)
        },
    );
}

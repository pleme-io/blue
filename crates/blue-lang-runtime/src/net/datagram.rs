use std::io::ErrorKind;
use std::net::{ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tatara_lisp::Span;
use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, Value};

use super::stream::{byte_list, bytes_of, fail};
use crate::sys::{arg_int, arg_str};

const WHOLE: usize = 65_536;

pub struct Post {
    socket: UdpSocket,
    closed: AtomicBool,
    counted: crate::handles::Counted,
}

impl Post {
    pub(crate) fn is_open(&self) -> bool {
        !self.closed.load(Ordering::Relaxed)
    }

    pub(crate) fn close(&self) {
        if !self.closed.swap(true, Ordering::Relaxed) {
            self.counted.close();
        }
    }

    pub(crate) fn socket(&self) -> &UdpSocket {
        &self.socket
    }
}

#[cfg(unix)]
impl std::os::fd::AsFd for Post {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.socket.as_fd()
    }
}

pub(crate) fn post_of(v: &Value) -> Option<Arc<Post>> {
    match v {
        Value::Foreign(any) => Arc::downcast::<Post>(any.clone()).ok(),
        _ => None,
    }
}

fn open_post(v: &Value, name: &'static str, span: Span) -> Result<Arc<Post>, EvalError> {
    let p = post_of(v).ok_or_else(|| {
        fail(
            name,
            format!("expected a socket from udp_open, got {}", v.type_name()),
            span,
        )
    })?;
    if p.is_open() {
        Ok(p)
    } else {
        Err(fail(name, "the socket is closed", span))
    }
}

pub(super) fn install<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "udp_open",
        Arity::Exact(1),
        |args: &[Value], _h: &mut H, span| {
            let addr = arg_str(&args[0], "udp_open", span)?;
            let socket = UdpSocket::bind(addr.as_ref()).map_err(|e| fail("udp_open", e, span))?;
            socket
                .set_nonblocking(true)
                .map_err(|e| fail("udp_open", e, span))?;
            Ok(Value::Foreign(Arc::new(Post {
                socket,
                closed: AtomicBool::new(false),
                counted: crate::handles::Counted::opened(),
            })))
        },
    );
    interp.register_fn(
        "udp_send",
        Arity::Exact(3),
        |args: &[Value], _h: &mut H, span| {
            let p = open_post(&args[0], "udp_send", span)?;
            let bytes = bytes_of(&args[1], "udp_send", span)?;
            let to = arg_str(&args[2], "udp_send", span)?;
            let to = to
                .as_ref()
                .to_socket_addrs()
                .map_err(|e| fail("udp_send", e, span))?
                .next()
                .ok_or_else(|| fail("udp_send", format!("{to} resolves to no address"), span))?;
            match p.socket.send_to(&bytes, to) {
                Ok(_) => Ok(Value::Bool(true)),
                Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(Value::Bool(false)),
                Err(e) => Err(fail("udp_send", e, span)),
            }
        },
    );
    interp.register_fn(
        "udp_read",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let p = open_post(&args[0], "udp_read", span)?;
            let peek = match args.get(1) {
                None => false,
                Some(Value::Keyword(k)) if k.as_ref() == "peek" => true,
                Some(_) => return Err(fail("udp_read", "the second argument is :peek", span)),
            };
            let mut buf = vec![0u8; WHOLE];
            let got = if peek {
                p.socket.peek_from(&mut buf)
            } else {
                p.socket.recv_from(&mut buf)
            };
            match got {
                Ok((n, from)) => Ok(Value::list(vec![
                    byte_list(&buf[..n]),
                    Value::Str(from.to_string().into()),
                ])),
                Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(Value::Nil),
                Err(e) => Err(fail("udp_read", e, span)),
            }
        },
    );
}

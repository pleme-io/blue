//! The workspace's one TLS seam: rustls with the Mozilla root set.
//!
//! Every client that speaks TLS (`http_request` over `https://`, the RESP
//! client's `tls:` target) wraps its `TcpStream` here, so the provider, the
//! root store and the name verification live in one audited place. Server
//! certificates are verified — there is no `dangerous` configuration() to
//! reach.
//!
//! `BLUE_TLS_ROOTS` names a PEM file of the authorities to trust in place of
//! the Mozilla set, for a program that speaks to servers of one owner, such as
//! the API of a cluster. It is read once. A file that cannot be read, or holds
//! no certificate, refuses every connection: the Mozilla set never stands in.
//!
//! The wasm targets are a typed absence: `ring`'s C core carries no wasm
//! build (clang rejects its sources for wasm32 in the component toolchain —
//! a world-fact, not ours to dissolve), so there the `Tls` variant does not
//! exist and `Conn::tls` refuses by name rather than linking what cannot
//! build. Plain connections are unchanged.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug)]
/// A socket that can carry one deadline for all that is read and written on it, whoever does
/// it: under TLS the handshake reads and writes by itself.
pub struct Timed {
    sock: TcpStream,
    until: Option<Instant>,
}

impl Timed {
    fn left(&self) -> std::io::Result<Option<Duration>> {
        let left = self
            .until
            .map(|until| until.saturating_duration_since(Instant::now()));
        if left.is_some_and(|d| d.is_zero()) {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        Ok(left)
    }
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(left) = self.left()? {
            self.sock.set_read_timeout(Some(left))?;
        }
        self.sock.read(buf)
    }
}

impl Write for Timed {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Some(left) = self.left()? {
            self.sock.set_write_timeout(Some(left))?;
        }
        self.sock.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.sock.flush()
    }
}

pub enum Conn {
    Plain(Timed),
    #[cfg(not(target_arch = "wasm32"))]
    Tls(rustls::StreamOwned<rustls::ClientConnection, Timed>),
}

impl Conn {
    pub fn plain(stream: TcpStream) -> Self {
        Conn::Plain(Timed {
            sock: stream,
            until: None,
        })
    }

    pub fn tls(stream: TcpStream, host: &str) -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let conn = rustls::ClientConnection::new(config()?, server_name(host)?)
                .map_err(|e| format!("{host}: {e}"))?;
            Ok(Conn::Tls(rustls::StreamOwned::new(
                conn,
                Timed {
                    sock: stream,
                    until: None,
                },
            )))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (stream, host);
            Err(format!(
                "{host}: tls is absent on this target (ring's C carries no wasm build)"
            ))
        }
    }

    /// From now on everything on this connection ends at `deadline`.
    pub fn until(&mut self, deadline: Instant) {
        match self {
            Conn::Plain(s) => s.until = Some(deadline),
            #[cfg(not(target_arch = "wasm32"))]
            Conn::Tls(s) => s.sock.until = Some(deadline),
        }
    }

    /// The socket under the wire, for timeouts and peer facts.
    pub fn sock(&self) -> &TcpStream {
        match self {
            Conn::Plain(s) => &s.sock,
            #[cfg(not(target_arch = "wasm32"))]
            Conn::Tls(s) => &s.sock.sock,
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            #[cfg(not(target_arch = "wasm32"))]
            Conn::Tls(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            #[cfg(not(target_arch = "wasm32"))]
            Conn::Tls(s) => s.flush(),
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            #[cfg(not(target_arch = "wasm32"))]
            Conn::Tls(s) => s.read(buf),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
const ROOTS: &str = "BLUE_TLS_ROOTS";

#[cfg(not(target_arch = "wasm32"))]
fn roots(file: Option<&std::path::Path>) -> Result<rustls::RootCertStore, String> {
    use rustls::pki_types::pem::PemObject;
    let Some(file) = file else {
        return Ok(rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        });
    };
    let refused = |why: String| format!("{ROOTS} {}: {why}", file.display());
    let mut store = rustls::RootCertStore::empty();
    for cert in rustls::pki_types::CertificateDer::pem_file_iter(file)
        .map_err(|e| refused(e.to_string()))?
    {
        store
            .add(cert.map_err(|e| refused(e.to_string()))?)
            .map_err(|e| refused(e.to_string()))?;
    }
    if store.is_empty() {
        return Err(refused("it holds no certificate".into()));
    }
    Ok(store)
}

#[cfg(not(target_arch = "wasm32"))]
fn trusting(roots: rustls::RootCertStore) -> Arc<rustls::ClientConfig> {
    Arc::new(
        rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("ring supports rustls's safe default protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn config() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: std::sync::OnceLock<Result<Arc<rustls::ClientConfig>, String>> =
        std::sync::OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let file = std::env::var_os(ROOTS).map(std::path::PathBuf::from);
            roots(file.as_deref()).map(trusting)
        })
        .clone()
}

#[cfg(not(target_arch = "wasm32"))]
fn server_name(host: &str) -> Result<rustls::pki_types::ServerName<'static>, String> {
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        Ok(rustls::pki_types::ServerName::IpAddress(ip.into()))
    } else {
        rustls::pki_types::DnsName::try_from(host.to_string())
            .map(rustls::pki_types::ServerName::DnsName)
            .map_err(|e| format!("{host} is not a name TLS can verify: {e}"))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    const CA: &str = include_str!("../../tests/fixtures/tls/ca.pem");
    const CERT: &str = include_str!("../../tests/fixtures/tls/server.pem");

    fn file(name: &str, text: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("blue-roots-{}-{name}", std::process::id()));
        std::fs::write(&p, text).unwrap();
        p
    }

    fn trusts(roots: rustls::RootCertStore, host: &str) -> bool {
        use rustls::client::danger::ServerCertVerifier;
        use rustls::pki_types::{pem::PemObject, CertificateDer, UnixTime};
        rustls::client::WebPkiServerVerifier::builder_with_provider(
            Arc::new(roots),
            Arc::new(rustls::crypto::ring::default_provider()),
        )
        .build()
        .unwrap()
        .verify_server_cert(
            &CertificateDer::from_pem_slice(CERT.as_bytes()).unwrap(),
            &[],
            &server_name(host).unwrap(),
            &[],
            UnixTime::now(),
        )
        .is_ok()
    }

    #[test]
    fn a_server_of_the_named_authority_is_trusted_and_only_under_its_name() {
        let ca = file("ca", CA);
        assert!(trusts(roots(Some(&ca)).unwrap(), "127.0.0.1"));
        assert!(!trusts(roots(Some(&ca)).unwrap(), "elsewhere.test"));
        assert!(!trusts(roots(None).unwrap(), "127.0.0.1"));
    }

    #[test]
    fn the_named_authorities_stand_in_place_of_the_mozilla_set() {
        assert_eq!(roots(Some(&file("one", CA))).unwrap().len(), 1);
        assert!(roots(None).unwrap().len() > 50);
    }

    #[test]
    fn a_file_without_a_certificate_refuses_and_nothing_stands_in() {
        for (name, text) in [("empty", ""), ("words", "no certificate")] {
            let p = file(name, text);
            let why = roots(Some(&p)).unwrap_err();
            assert!(why.contains(ROOTS), "{why}");
        }
        assert!(roots(Some(std::path::Path::new("/no/such/roots.pem"))).is_err());
    }
}

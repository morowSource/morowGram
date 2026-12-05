//! Real TLS transports for the resolver (compiled with the `net` feature).
//!
//! - [`DohTransport`]: DNS-over-HTTPS POST per RFC 8484 (rustls via ureq).
//! - [`DotTransport`]: DNS-over-TLS per RFC 7858 using rustls directly.

use super::dot;
use super::resolver::Transport;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

const IO_TIMEOUT: Duration = Duration::from_secs(10);

/// DNS-over-HTTPS transport targeting a specific endpoint URL, e.g.
/// `https://cloudflare-dns.com/dns-query`.
pub struct DohTransport {
    endpoint: String,
}

impl DohTransport {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
        }
    }
}

impl Transport for DohTransport {
    fn query(&self, wire: &[u8]) -> Result<Vec<u8>, String> {
        let agent = ureq::AgentBuilder::new().timeout(IO_TIMEOUT).build();
        let resp = agent
            .post(&self.endpoint)
            .set("Content-Type", "application/dns-message")
            .set("Accept", "application/dns-message")
            .send_bytes(wire)
            .map_err(|e| format!("doh request: {e}"))?;
        let mut body = Vec::new();
        resp.into_reader()
            .read_to_end(&mut body)
            .map_err(|e| format!("doh body: {e}"))?;
        Ok(body)
    }
}

/// DNS-over-TLS transport. Connects to `host:853` (or a custom port) over TLS 1.2/1.3.
pub struct DotTransport {
    host: String,
    port: u16,
    roots: Arc<rustls::RootCertStore>,
}

impl DotTransport {
    pub fn new(host: impl Into<String>) -> Self {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        Self {
            host: host.into(),
            port: 853,
            roots: Arc::new(roots),
        }
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }
}

impl Transport for DotTransport {
    fn query(&self, wire: &[u8]) -> Result<Vec<u8>, String> {
        // Install the process default crypto provider once; idempotent if already set.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let config = rustls::ClientConfig::builder()
            .with_root_certificates(self.roots.clone())
            .with_no_client_auth();
        let server_name = rustls::pki_types::ServerName::try_from(self.host.clone())
            .map_err(|e| format!("server name: {e}"))?;
        let mut conn = rustls::ClientConnection::new(Arc::new(config), server_name)
            .map_err(|e| format!("tls init: {e}"))?;
        let mut sock = TcpStream::connect((self.host.as_str(), self.port))
            .map_err(|e| format!("connect: {e}"))?;
        sock.set_read_timeout(Some(IO_TIMEOUT)).ok();
        sock.set_write_timeout(Some(IO_TIMEOUT)).ok();

        let mut tls = rustls::Stream::new(&mut conn, &mut sock);
        let framed = dot::frame(wire).map_err(|e| e.to_string())?;
        tls.write_all(&framed).map_err(|e| format!("write: {e}"))?;
        tls.flush().map_err(|e| format!("flush: {e}"))?;

        let mut len_buf = [0u8; 2];
        tls.read_exact(&mut len_buf)
            .map_err(|e| format!("read len: {e}"))?;
        let len = u16::from_be_bytes(len_buf) as usize;
        let mut buf = vec![0u8; len];
        tls.read_exact(&mut buf).map_err(|e| format!("read body: {e}"))?;
        Ok(buf)
    }
}

//! Resolver orchestration: query build → transport → parse → TTL cache.
//!
//! The transport is pluggable (DoH over HTTPS, DoT over TLS, or a test double) so the exact same
//! caching/validation logic is shared by every upstream.

use super::dns::{self, Answer, DnsError};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub trait Transport: Send + Sync {
    /// Send a raw DNS query and return a raw DNS response.
    fn query(&self, wire: &[u8]) -> Result<Vec<u8>, String>;
}

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("dns: {0}")]
    Dns(#[from] DnsError),
    #[error("transport: {0}")]
    Transport(String),
    #[error("server returned rcode {0}")]
    Rcode(u8),
    #[error("response id mismatch (expected {expected}, got {got})")]
    Mismatch { expected: u16, got: u16 },
}

struct CacheEntry {
    answers: Vec<Answer>,
    expires: Instant,
}

pub struct Resolver {
    transport: Box<dyn Transport>,
    cache: Mutex<HashMap<(String, u16), CacheEntry>>,
    next_id: AtomicU16,
    ttl_cap: u32,
}

impl Resolver {
    pub fn new(transport: Box<dyn Transport>) -> Self {
        Self {
            transport,
            cache: Mutex::new(HashMap::new()),
            next_id: AtomicU16::new(1),
            ttl_cap: 300,
        }
    }

    /// Cap the maximum TTL honoured by the cache.
    pub fn with_ttl_cap(mut self, cap: u32) -> Self {
        self.ttl_cap = cap;
        self
    }

    pub fn clear_cache(&self) {
        self.cache.lock().unwrap().clear();
    }

    pub fn resolve(&self, name: &str, qtype: u16) -> Result<Vec<Answer>, ResolveError> {
        let key = (name.trim_end_matches('.').to_ascii_lowercase(), qtype);
        {
            let cache = self.cache.lock().unwrap();
            if let Some(entry) = cache.get(&key) {
                if entry.expires > Instant::now() {
                    return Ok(entry.answers.clone());
                }
            }
        }

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let query = dns::build_query(id, name, qtype)?;
        let response = self.transport.query(&query).map_err(ResolveError::Transport)?;
        let msg = dns::parse_message(&response)?;
        if msg.id != id {
            return Err(ResolveError::Mismatch {
                expected: id,
                got: msg.id,
            });
        }
        if msg.rcode != 0 {
            return Err(ResolveError::Rcode(msg.rcode));
        }

        let min_ttl = msg
            .answers
            .iter()
            .map(|a| a.ttl)
            .min()
            .unwrap_or(0)
            .min(self.ttl_cap);
        if min_ttl > 0 {
            let mut cache = self.cache.lock().unwrap();
            cache.insert(
                key,
                CacheEntry {
                    answers: msg.answers.clone(),
                    expires: Instant::now() + Duration::from_secs(min_ttl as u64),
                },
            );
        }
        Ok(msg.answers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net_core::dns::{encode_name, RData, TYPE_A};
    use std::net::Ipv4Addr;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    fn response_for(query: &[u8], ttl: u32, rcode: u8) -> Vec<u8> {
        let id = &query[..2];
        let mut m = Vec::new();
        m.extend_from_slice(id);
        let flags: u16 = 0x8180 | (rcode as u16 & 0x000f);
        m.extend_from_slice(&flags.to_be_bytes());
        m.extend_from_slice(&1u16.to_be_bytes()); // QD
        m.extend_from_slice(&1u16.to_be_bytes()); // AN
        m.extend_from_slice(&0u16.to_be_bytes());
        m.extend_from_slice(&0u16.to_be_bytes());
        encode_name("example.com", &mut m).unwrap();
        m.extend_from_slice(&TYPE_A.to_be_bytes());
        m.extend_from_slice(&1u16.to_be_bytes());
        m.extend_from_slice(&[0xC0, 0x0C]);
        m.extend_from_slice(&TYPE_A.to_be_bytes());
        m.extend_from_slice(&1u16.to_be_bytes());
        m.extend_from_slice(&ttl.to_be_bytes());
        m.extend_from_slice(&4u16.to_be_bytes());
        m.extend_from_slice(&[1, 2, 3, 4]);
        m
    }

    struct FakeTransport {
        ttl: u32,
        rcode: u8,
        calls: Arc<AtomicUsize>,
        wrong_id: bool,
    }

    impl Transport for FakeTransport {
        fn query(&self, wire: &[u8]) -> Result<Vec<u8>, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let mut resp = response_for(wire, self.ttl, self.rcode);
            if self.wrong_id {
                resp[0] ^= 0xff;
            }
            Ok(resp)
        }
    }

    #[test]
    fn resolves_and_caches() {
        let calls = Arc::new(AtomicUsize::new(0));
        let t = FakeTransport {
            ttl: 60,
            rcode: 0,
            calls: calls.clone(),
            wrong_id: false,
        };
        let r = Resolver::new(Box::new(t));
        let a = r.resolve("example.com", TYPE_A).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].data, RData::A(Ipv4Addr::new(1, 2, 3, 4)));
        let _ = r.resolve("example.com", TYPE_A).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1, "second lookup must be cached");
    }

    #[test]
    fn zero_ttl_not_cached() {
        let calls = Arc::new(AtomicUsize::new(0));
        let t = FakeTransport {
            ttl: 0,
            rcode: 0,
            calls: calls.clone(),
            wrong_id: false,
        };
        let r = Resolver::new(Box::new(t));
        let _ = r.resolve("example.com", TYPE_A).unwrap();
        let _ = r.resolve("example.com", TYPE_A).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn rcode_error() {
        let calls = Arc::new(AtomicUsize::new(0));
        let t = FakeTransport {
            ttl: 60,
            rcode: 3, // NXDOMAIN
            calls,
            wrong_id: false,
        };
        let r = Resolver::new(Box::new(t));
        assert!(matches!(r.resolve("nope.test", TYPE_A), Err(ResolveError::Rcode(3))));
    }

    #[test]
    fn id_mismatch_rejected() {
        let calls = Arc::new(AtomicUsize::new(0));
        let t = FakeTransport {
            ttl: 60,
            rcode: 0,
            calls,
            wrong_id: true,
        };
        let r = Resolver::new(Box::new(t));
        assert!(matches!(
            r.resolve("example.com", TYPE_A),
            Err(ResolveError::Mismatch { .. })
        ));
    }

    #[test]
    fn clear_cache_forces_refetch() {
        let calls = Arc::new(AtomicUsize::new(0));
        let t = FakeTransport {
            ttl: 60,
            rcode: 0,
            calls: calls.clone(),
            wrong_id: false,
        };
        let r = Resolver::new(Box::new(t));
        let _ = r.resolve("example.com", TYPE_A).unwrap();
        r.clear_cache();
        let _ = r.resolve("example.com", TYPE_A).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}

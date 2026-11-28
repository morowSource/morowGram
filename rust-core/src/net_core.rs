use once_cell::sync::Lazy;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::runtime::Runtime;

pub static TOKIO_RT: Lazy<Runtime> = Lazy::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("morow-net")
        .enable_all()
        .build()
        .expect("Failed to initialize morowGram Tokio runtime")
});

static TUNNEL_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_ACTIVITY_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DohProvider {
    Cloudflare,
    Google,
    AdGuard,
    Quad9,
    Custom(String),
}

impl DohProvider {
    pub fn from_name(name: &str, custom_url: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "cloudflare" => Self::Cloudflare,
            "google" => Self::Google,
            "adguard" => Self::AdGuard,
            "quad9" => Self::Quad9,
            _ => Self::Custom(custom_url.to_string()),
        }
    }

    pub fn endpoint(&self) -> &str {
        match self {
            Self::Cloudflare => "https://cloudflare-dns.com/dns-query",
            Self::Google => "https://dns.google/dns-query",
            Self::AdGuard => "https://dns.adguard-dns.com/dns-query",
            Self::Quad9 => "https://dns.quad9.net:5053/dns-query",
            Self::Custom(u) => u.as_str(),
        }
    }
}

/// Build an RFC 1035 / RFC 8484 DNS wire-format query packet for A (1) or AAAA (28) record.
pub fn build_dns_wire_query(domain: &str, qtype: u16) -> Result<Vec<u8>, String> {
    let trimmed = domain.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > 253 {
        return Err("Invalid domain length".to_string());
    }
    let mut pkt = Vec::with_capacity(64);
    // Header: ID=0x1337, RD=1 (0x0100), QDCOUNT=1
    pkt.extend_from_slice(&[0x13, 0x37, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(format!("Invalid DNS label: {}", label));
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00); // root
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QCLASS IN
    Ok(pkt)
}

pub fn set_tunnel_active(active: bool, now_ms: u64) {
    TUNNEL_ACTIVE.store(active, Ordering::SeqCst);
    LAST_ACTIVITY_MS.store(now_ms, Ordering::SeqCst);
}

pub fn should_auto_sleep(now_ms: u64, idle_timeout_ms: u64) -> bool {
    if !TUNNEL_ACTIVE.load(Ordering::SeqCst) {
        return false;
    }
    let last = LAST_ACTIVITY_MS.load(Ordering::SeqCst);
    now_ms.saturating_sub(last) >= idle_timeout_ms
}

pub fn runtime_worker_count() -> usize {
    let _ = &*TOKIO_RT;
    2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_doh_provider_endpoints() {
        assert_eq!(
            DohProvider::from_name("cloudflare", "").endpoint(),
            "https://cloudflare-dns.com/dns-query"
        );
        assert_eq!(
            DohProvider::from_name("custom", "https://dns.example/dns-query").endpoint(),
            "https://dns.example/dns-query"
        );
    }

    #[test]
    fn test_dns_wire_query() {
        let pkt = build_dns_wire_query("core.telegram.org", 1).unwrap();
        assert_eq!(&pkt[0..4], &[0x13, 0x37, 0x01, 0x00]);
        assert!(pkt.ends_with(&[0x00, 0x00, 0x01, 0x00, 0x01]));
    }

    #[test]
    fn test_tunnel_auto_sleep() {
        set_tunnel_active(true, 1000);
        assert!(!should_auto_sleep(2000, 5000));
        assert!(should_auto_sleep(7000, 5000));
        set_tunnel_active(false, 7000);
    }
}

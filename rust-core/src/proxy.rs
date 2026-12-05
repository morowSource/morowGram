//! proxy: parse user proxy URIs (`vless://`, `hysteria2://`, `ss://`, `trojan://`,
//! `tg://proxy`, `socks5://`, `http://`) into a normalized, validated config.
//!
//! This is pure parsing/validation; actual tunnelling for VLESS/Hysteria2/Shadowsocks/Trojan is
//! handled by libbox (sing-box) on the Java side. Here we produce the canonical fields it needs.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProxyKind {
    Vless,
    Hysteria2,
    Shadowsocks,
    Trojan,
    Socks5,
    Http,
    MtProto,
}

impl ProxyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProxyKind::Vless => "vless",
            ProxyKind::Hysteria2 => "hysteria2",
            ProxyKind::Shadowsocks => "shadowsocks",
            ProxyKind::Trojan => "trojan",
            ProxyKind::Socks5 => "socks5",
            ProxyKind::Http => "http",
            ProxyKind::MtProto => "mtproto",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub kind: ProxyKind,
    pub name: String,
    pub host: String,
    pub port: u16,
    /// UUID (vless), password (trojan/ss/hysteria2), base64 secret (mtproto) or userinfo.
    pub secret: String,
    /// Extra query parameters (sni, flow, path, security, type, obfs, ...).
    pub params: BTreeMap<String, String>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProxyError {
    #[error("unsupported scheme: {0}")]
    Scheme(String),
    #[error("missing host or port")]
    HostPort,
    #[error("invalid port: {0}")]
    Port(String),
    #[error("missing credentials")]
    Credentials,
    #[error("malformed URI")]
    Malformed,
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_host_port(s: &str) -> Result<(String, u16), ProxyError> {
    if s.is_empty() {
        return Err(ProxyError::HostPort);
    }
    // IPv6 literal: [::1]:443
    if let Some(rest) = s.strip_prefix('[') {
        let end = rest.find(']').ok_or(ProxyError::HostPort)?;
        let host = rest[..end].to_string();
        let port = rest[end + 1..]
            .strip_prefix(':')
            .ok_or(ProxyError::HostPort)?;
        let port: u16 = port.parse().map_err(|_| ProxyError::Port(port.to_string()))?;
        return Ok((host, port));
    }
    let (host, port) = s.rsplit_once(':').ok_or(ProxyError::HostPort)?;
    if host.is_empty() {
        return Err(ProxyError::HostPort);
    }
    let port: u16 = port.parse().map_err(|_| ProxyError::Port(port.to_string()))?;
    Ok((host.to_string(), port))
}

fn split_fragment(s: &str) -> (&str, String) {
    match s.split_once('#') {
        Some((main, frag)) => (main, url_decode(frag)),
        None => (s, String::new()),
    }
}

fn parse_params(query: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(url_decode(k), url_decode(v));
    }
    map
}

fn base64_decode_any(s: &str) -> Option<Vec<u8>> {
    use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
    use base64::Engine;
    let trimmed = s.trim_end_matches('=');
    URL_SAFE_NO_PAD
        .decode(trimmed)
        .or_else(|_| URL_SAFE.decode(s))
        .or_else(|_| STANDARD.decode(s))
        .ok()
}

/// Parse a proxy URI into a normalized config.
pub fn parse(uri: &str) -> Result<ProxyConfig, ProxyError> {
    let uri = uri.trim();
    let (scheme, rest) = uri
        .split_once("://")
        .ok_or(ProxyError::Malformed)?;
    let scheme = scheme.to_ascii_lowercase();
    match scheme.as_str() {
        "vless" => parse_userinfo_uri(ProxyKind::Vless, rest, true),
        "trojan" => parse_userinfo_uri(ProxyKind::Trojan, rest, true),
        "hysteria2" | "hy2" => parse_userinfo_uri(ProxyKind::Hysteria2, rest, true),
        "ss" => parse_ss(rest),
        "socks5" | "socks" => parse_standard(ProxyKind::Socks5, rest, true),
        "http" | "https" => parse_standard(ProxyKind::Http, rest, true),
        "tg" => parse_tg_proxy(uri),
        other => Err(ProxyError::Scheme(other.to_string())),
    }
}

/// vless/trojan/hysteria2: `scheme://userinfo@host:port?params#name`
fn parse_userinfo_uri(
    kind: ProxyKind,
    rest: &str,
    require_user: bool,
) -> Result<ProxyConfig, ProxyError> {
    let (without_frag, name) = split_fragment(rest);
    let (authority, params) = match without_frag.split_once('?') {
        Some((a, q)) => (a, parse_params(q)),
        None => (without_frag, BTreeMap::new()),
    };
    let (userinfo, hostport) = authority.rsplit_once('@').ok_or(ProxyError::Credentials)?;
    let secret = url_decode(userinfo);
    if require_user && secret.is_empty() {
        return Err(ProxyError::Credentials);
    }
    let (host, port) = parse_host_port(hostport)?;
    Ok(ProxyConfig {
        kind,
        name,
        host,
        port,
        secret,
        params,
    })
}

/// Shadowsocks SIP002 and legacy forms.
fn parse_ss(rest: &str) -> Result<ProxyConfig, ProxyError> {
    let (main, name) = split_fragment(rest);
    let main = main.split('?').next().unwrap_or(main);

    if let Some((userinfo, hostport)) = main.rsplit_once('@') {
        // SIP002: base64(method:password)@host:port (base64 may itself contain '@'? no).
        let decoded = base64_decode_any(userinfo)
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_else(|| url_decode(userinfo));
        let (host, port) = parse_host_port(hostport)?;
        Ok(ProxyConfig {
            kind: ProxyKind::Shadowsocks,
            name,
            host,
            port,
            secret: decoded,
            params: BTreeMap::new(),
        })
    } else {
        // Legacy: base64(method:password@host:port)
        let decoded = base64_decode_any(main).ok_or(ProxyError::Malformed)?;
        let text = String::from_utf8(decoded).map_err(|_| ProxyError::Malformed)?;
        let (creds, hostport) = text.rsplit_once('@').ok_or(ProxyError::Malformed)?;
        let (host, port) = parse_host_port(hostport)?;
        Ok(ProxyConfig {
            kind: ProxyKind::Shadowsocks,
            name,
            host,
            port,
            secret: creds.to_string(),
            params: BTreeMap::new(),
        })
    }
}

/// socks5/http: `scheme://user:pass@host:port`
fn parse_standard(kind: ProxyKind, rest: &str, _require: bool) -> Result<ProxyConfig, ProxyError> {
    let (without_frag, name) = split_fragment(rest);
    let (authority, params) = match without_frag.split_once('?') {
        Some((a, q)) => (a, parse_params(q)),
        None => (without_frag, BTreeMap::new()),
    };
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, h)) => (url_decode(u), h),
        None => (String::new(), authority),
    };
    let (host, port) = parse_host_port(hostport)?;
    Ok(ProxyConfig {
        kind,
        name,
        host,
        port,
        secret: userinfo,
        params,
    })
}

/// tg://proxy?server=HOST&port=PORT&secret=SECRET  and  https://t.me/proxy?...
fn parse_tg_proxy(uri: &str) -> Result<ProxyConfig, ProxyError> {
    let (_base, query) = uri.split_once('?').ok_or(ProxyError::Malformed)?;
    let params = parse_params(query);
    let host = params.get("server").cloned().ok_or(ProxyError::HostPort)?;
    let port_s = params.get("port").cloned().ok_or(ProxyError::HostPort)?;
    let port: u16 = port_s.parse().map_err(|_| ProxyError::Port(port_s.clone()))?;
    let secret = params.get("secret").cloned().ok_or(ProxyError::Credentials)?;
    Ok(ProxyConfig {
        kind: ProxyKind::MtProto,
        name: String::new(),
        host,
        port,
        secret,
        params,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vless() {
        let c = parse("vless://uuid-1234@example.com:443?security=reality&sni=ex.com&flow=xtls#My%20Node").unwrap();
        assert_eq!(c.kind, ProxyKind::Vless);
        assert_eq!(c.host, "example.com");
        assert_eq!(c.port, 443);
        assert_eq!(c.secret, "uuid-1234");
        assert_eq!(c.params.get("sni").unwrap(), "ex.com");
        assert_eq!(c.params.get("security").unwrap(), "reality");
        assert_eq!(c.name, "My Node");
    }

    #[test]
    fn trojan() {
        let c = parse("trojan://pass@1.2.3.4:8443?sni=a.b#T").unwrap();
        assert_eq!(c.kind, ProxyKind::Trojan);
        assert_eq!(c.secret, "pass");
        assert_eq!(c.port, 8443);
    }

    #[test]
    fn hysteria2() {
        let c = parse("hysteria2://secret@h.example:443?sni=h.example#H").unwrap();
        assert_eq!(c.kind, ProxyKind::Hysteria2);
        assert_eq!(c.host, "h.example");
    }

    #[test]
    fn ss_sip002() {
        // base64("aes-256-gcm:password") = YWVzLTI1Ni1nY206cGFzc3dvcmQ=
        let c = parse("ss://YWVzLTI1Ni1nY206cGFzc3dvcmQ=@s.example:8388#SS").unwrap();
        assert_eq!(c.kind, ProxyKind::Shadowsocks);
        assert_eq!(c.secret, "aes-256-gcm:password");
        assert_eq!(c.host, "s.example");
        assert_eq!(c.port, 8388);
    }

    #[test]
    fn ss_legacy() {
        // base64("aes-128-gcm:pw@s.example:8388")
        use base64::Engine;
        let inner = "aes-128-gcm:pw@s.example:8388";
        let enc = base64::engine::general_purpose::STANDARD.encode(inner);
        let uri = format!("ss://{enc}");
        let c = parse(&uri).unwrap();
        assert_eq!(c.secret, "aes-128-gcm:pw");
        assert_eq!(c.host, "s.example");
        assert_eq!(c.port, 8388);
    }

    #[test]
    fn mtproto() {
        let c = parse("tg://proxy?server=1.2.3.4&port=443&secret=dd0123").unwrap();
        assert_eq!(c.kind, ProxyKind::MtProto);
        assert_eq!(c.host, "1.2.3.4");
        assert_eq!(c.secret, "dd0123");
    }

    #[test]
    fn socks5_with_auth() {
        let c = parse("socks5://user:pass@10.0.0.1:1080").unwrap();
        assert_eq!(c.kind, ProxyKind::Socks5);
        assert_eq!(c.secret, "user:pass");
    }

    #[test]
    fn ipv6_host() {
        let c = parse("vless://id@[2001:db8::1]:443?security=tls").unwrap();
        assert_eq!(c.host, "2001:db8::1");
        assert_eq!(c.port, 443);
    }

    #[test]
    fn rejects_bad() {
        assert_eq!(parse("ftp://x"), Err(ProxyError::Scheme("ftp".into())));
        assert_eq!(parse("vless://no-host"), Err(ProxyError::Credentials));
        assert!(matches!(parse("vless://id@host:notaport"), Err(ProxyError::Port(_))));
        assert_eq!(parse("tg://resolve?domain=x"), Err(ProxyError::HostPort));
    }

    #[test]
    fn json_roundtrip() {
        let c = parse("vless://id@h:443?sni=x#n").unwrap();
        let json = serde_json::to_string(&c).unwrap();
        let back: ProxyConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(c, back);
    }
}

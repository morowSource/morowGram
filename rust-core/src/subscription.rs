//! subscription: decode proxy subscription payloads (plain text or base64) into proxy URIs.

use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;

/// Decode a subscription body into a list of proxy URIs, preserving order and dropping comments.
pub fn decode(payload: &str) -> Vec<String> {
    let trimmed = payload.trim();
    let text = if !trimmed.contains("://") {
        decode_base64(trimmed).unwrap_or_else(|| trimmed.to_string())
    } else {
        trimmed.to_string()
    };
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#') && l.contains("://"))
        .map(|l| l.to_string())
        .collect()
}

fn decode_base64(s: &str) -> Option<String> {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let no_pad = compact.trim_end_matches('=');
    URL_SAFE_NO_PAD
        .decode(no_pad)
        .or_else(|_| URL_SAFE.decode(&compact))
        .or_else(|_| STANDARD.decode(&compact))
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_lines() {
        let body = "# comment\nvless://a@h:443\n\ntrojan://p@h2:8443\n";
        let uris = decode(body);
        assert_eq!(uris, vec!["vless://a@h:443", "trojan://p@h2:8443"]);
    }

    #[test]
    fn base64_body() {
        let inner = "vless://a@h:443\ntrojan://p@h2:8443";
        let enc = STANDARD.encode(inner);
        let uris = decode(&enc);
        assert_eq!(uris.len(), 2);
        assert!(uris[0].starts_with("vless://"));
    }

    #[test]
    fn base64_with_newlines() {
        let inner = "ss://x@h:1\nss://y@h:2";
        let enc = URL_SAFE.encode(inner);
        // Wrap in newlines like some servers do.
        let wrapped = format!("\n{}\n", enc);
        let uris = decode(&wrapped);
        assert_eq!(uris.len(), 2);
    }

    #[test]
    fn invalid_is_empty() {
        assert!(decode("not a subscription at all").is_empty());
    }
}

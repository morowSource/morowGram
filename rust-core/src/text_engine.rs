//! text_engine: URL/Markdown/HTML processing, tracker stripping and anti-phishing analysis.
//!
//! Pure logic, no I/O. Everything here is unit-tested.

use serde::Serialize;
use url::Url;

/// Query parameters known to be pure tracking. Matched case-insensitively.
/// A prefix match on `utm_` is handled separately.
// Conservative: only parameters that never carry functional state. `utm_*` is a prefix match.
const TRACKING_PARAMS: &[&str] = &[
    "gclid", "dclid", "fbclid", "igshid", "igsh", "mc_eid", "mc_cid", "yclid", "msclkid", "twclid",
    "ttclid", "wickedid", "epik", "s_cid", "vero_id", "_ga", "_gl", "si", "spm", "scm",
    "mkt_tok", "oly_anon_id", "oly_enc_id", "rb_clickid",
];

/// Executable / installable file extensions that are dangerous to open blindly.
const DANGEROUS_EXTENSIONS: &[&str] = &[
    "apk", "apks", "apkm", "xapk", "exe", "msi", "msix", "bat", "cmd", "com", "scr", "pif", "jar",
    "dex", "sh", "bash", "dmg", "pkg", "vbs", "vbe", "js", "jse", "wsf", "wsh", "ps1", "hta",
    "lnk", "reg", "scf", "url",
];

/// Suspicious top-level domains frequently used for phishing / malware distribution.
const SUSPICIOUS_TLDS: &[&str] = &[
    "zip", "mov", "tk", "ml", "ga", "cf", "gq", "top", "xyz", "click", "link", "work", "support",
    "rest", "fit", "cam", "surf", "monster", "quest", "buzz", "icu", "cyou", "sbs", "cfd", "pw",
];

#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("invalid url: {0}")]
    InvalidUrl(String),
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UrlReport {
    /// Executable/installable extension if the URL path ends with one.
    pub dangerous_extension: Option<String>,
    /// Whether the host contains punycode (possible IDN homograph).
    pub is_punycode: bool,
    /// Whether the host mixes Latin and non-Latin scripts (homograph attack).
    pub mixed_scripts: bool,
    /// Whether the URL embeds `user:pass@host` userinfo (classic phishing trick).
    pub has_userinfo: bool,
    /// Whether the host is a raw IP literal.
    pub is_ip_literal: bool,
    /// Number of dots in the host; >4 is suspicious for consumer URLs.
    pub host_labels: usize,
    /// Free-form list of human readable suspicion reasons.
    pub reasons: Vec<String>,
    /// Overall score 0..=100, higher = more suspicious.
    pub score: u8,
}

impl UrlReport {
    pub fn is_suspicious(&self) -> bool {
        !self.reasons.is_empty()
    }
}

/// Returns true if the query key is a tracking parameter.
fn is_tracking_param(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.starts_with("utm_") || TRACKING_PARAMS.iter().any(|p| *p == k)
}

/// Remove tracker query parameters from a URL, preserving path, fragment and everything else.
pub fn strip_tracking_params(input: &str) -> Result<String, TextError> {
    let mut url = Url::parse(input).map_err(|e| TextError::InvalidUrl(e.to_string()))?;
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| !is_tracking_param(k))
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    url.set_query(None);
    if !pairs.is_empty() {
        let mut qp = url.query_pairs_mut();
        for (k, v) in &pairs {
            qp.append_pair(k, v);
        }
    }
    Ok(url.into())
}

/// Extract all URLs from arbitrary text. Recognizes http(s)://, tg://, www. prefixes.
pub fn extract_urls(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &text[i..];
        let start = if rest
            .get(..7)
            .map(|p| p.eq_ignore_ascii_case("http://"))
            .unwrap_or(false)
            || rest
                .get(..8)
                .map(|p| p.eq_ignore_ascii_case("https://"))
                .unwrap_or(false)
            || rest
                .get(..5)
                .map(|p| p.eq_ignore_ascii_case("tg://"))
                .unwrap_or(false)
        {
            Some(i)
        } else if rest
            .get(..4)
            .map(|p| p.eq_ignore_ascii_case("www."))
            .unwrap_or(false)
        {
            Some(i)
        } else {
            None
        };
        match start {
            Some(s) => {
                let mut end = s;
                // Consume until whitespace or a delimiter; URLs can contain most punctuation.
                for (off, ch) in text[s..].char_indices() {
                    if ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '«' | '»') {
                        break;
                    }
                    end = s + off + ch.len_utf8();
                }
                let mut candidate = &text[s..end];
                // Trim trailing punctuation that is almost never part of a URL.
                while let Some(last) = candidate.chars().last() {
                    if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '\'') {
                        candidate = &candidate[..candidate.len() - last.len_utf8()];
                    } else {
                        break;
                    }
                }
                if candidate.len() > 4 {
                    out.push(candidate.to_string());
                }
                i = end.max(s + 1);
            }
            None => {
                // Advance one char.
                let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                i += ch_len;
            }
        }
    }
    out
}

/// Extract the raw host (authority without userinfo/port) from a URL-ish string without IDNA.
fn raw_host(input: &str) -> Option<String> {
    let after_scheme = input
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(input);
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(after_scheme);
    // strip userinfo
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    // IPv6 literal [::1]:443
    if let Some(stripped) = host_port.strip_prefix('[') {
        let end = stripped.find(']')?;
        return Some(stripped[..end].to_string());
    }
    let host = host_port.split(':').next().unwrap_or(host_port);
    if host.is_empty() {
        None
    } else {
        Some(host.to_ascii_lowercase())
    }
}

fn script_of(c: char) -> u8 {
    // 1 = Latin, 2 = Cyrillic, 3 = Greek, 0 = other/neutral
    if c.is_ascii_alphabetic() {
        1
    } else if ('\u{0400}'..='\u{04FF}').contains(&c) {
        2
    } else if ('\u{0370}'..='\u{03FF}').contains(&c) {
        3
    } else {
        0
    }
}

fn is_ip_literal(host: &str) -> bool {
    if host.contains(':') {
        return true; // IPv6
    }
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok())
}

fn path_extension(url: &Url) -> Option<String> {
    let path = url.path();
    let last = path.rsplit('/').next().unwrap_or(path);
    let ext = last.rsplit_once('.').map(|(_, e)| e)?;
    let ext = ext.to_ascii_lowercase();
    if ext.is_empty() || ext.len() > 8 {
        None
    } else {
        Some(ext)
    }
}

/// Full anti-phishing / danger analysis of a single URL.
pub fn analyze_url(input: &str) -> UrlReport {
    let mut reasons = Vec::new();
    let mut report = UrlReport {
        dangerous_extension: None,
        is_punycode: false,
        mixed_scripts: false,
        has_userinfo: false,
        is_ip_literal: false,
        host_labels: 0,
        reasons: Vec::new(),
        score: 0,
    };

    let parsed = match Url::parse(input) {
        Ok(u) => u,
        Err(_) => {
            reasons.push("invalid or malformed URL".to_string());
            report.reasons = reasons;
            report.score = 90;
            return report;
        }
    };

    let scheme = parsed.scheme();
    if !matches!(scheme, "http" | "https" | "tg" | "ton" | "mailto") {
        reasons.push(format!("unusual scheme '{scheme}'"));
    }
    if scheme == "http" {
        reasons.push("plain HTTP (no TLS)".to_string());
    }

    if parsed.username() != "" || parsed.password().is_some() {
        report.has_userinfo = true;
        reasons.push("URL embeds credentials before @ (misleading host)".to_string());
    }

    let raw = raw_host(input).unwrap_or_default();
    if raw.contains("xn--") {
        report.is_punycode = true;
        reasons.push("punycode host (possible look-alike domain)".to_string());
    }

    // Mixed-script detection on the raw host (url crate would have IDNA'd it away).
    let mut seen_latin = false;
    let mut seen_nonlatin = false;
    for c in raw.chars() {
        match script_of(c) {
            1 => seen_latin = true,
            2 | 3 => seen_nonlatin = true,
            _ => {}
        }
    }
    if seen_latin && seen_nonlatin {
        report.mixed_scripts = true;
        reasons.push("host mixes Latin with Cyrillic/Greek letters (homograph)".to_string());
    }

    if is_ip_literal(raw.as_str()) {
        report.is_ip_literal = true;
        reasons.push("direct IP address host".to_string());
    }

    let labels = raw.split('.').filter(|s| !s.is_empty()).count();
    report.host_labels = labels;
    if labels > 4 {
        reasons.push(format!("deep subdomain nesting ({labels} labels)"));
    }
    if labels >= 2 {
        if let Some(tld) = raw.rsplit('.').next() {
            if SUSPICIOUS_TLDS.contains(&tld) {
                reasons.push(format!("suspicious TLD '.{tld}'"));
            }
        }
    }

    if let Some(ext) = path_extension(&parsed) {
        if DANGEROUS_EXTENSIONS.contains(&ext.as_str()) {
            reasons.push(format!("points to executable '.{ext}' file"));
            report.dangerous_extension = Some(ext);
        }
    }

    // Very long host is a weak signal.
    if raw.len() > 60 {
        reasons.push("unusually long host".to_string());
    }

    // Score: weighted sum, clamped.
    let mut score: u32 = 0;
    for r in &reasons {
        score += if r.contains("executable") {
            45
        } else if r.contains("homograph") || r.contains("punycode") || r.contains("credentials") {
            30
        } else if r.contains("plain HTTP") {
            10
        } else if r.contains("IP address") {
            20
        } else if r.contains("suspicious") || r.contains("look-alike") {
            20
        } else if r.contains("invalid") {
            60
        } else {
            8
        };
    }
    report.score = score.min(100) as u8;
    report.reasons = reasons;
    report
}

/// Convenience: true if the URL points at an installable/executable payload.
pub fn is_dangerous_file(input: &str) -> bool {
    analyze_url(input).dangerous_extension.is_some()
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '&' {
            out.push(c);
            continue;
        }
        // Find a closing ';' within a short window.
        let rest = &input[i + 1..];
        if let Some(semi) = rest.find(';').filter(|&s| s <= 10) {
            let entity = &rest[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some('\u{00A0}'),
                _ => {
                    if let Some(num) = entity.strip_prefix('#') {
                        let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                            u32::from_str_radix(hex, 16).ok()
                        } else {
                            num.parse::<u32>().ok()
                        };
                        code.and_then(char::from_u32)
                    } else {
                        None
                    }
                }
            };
            if let Some(d) = decoded {
                out.push(d);
                // Skip the entity + ';'
                for _ in 0..(semi + 1) {
                    chars.next();
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Convert a small HTML fragment to plain text: drop tags, decode entities, collapse whitespace.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut pending_space = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                pending_space = true;
            }
            _ if !in_tag => {
                if pending_space {
                    // Only bridge a tag boundary between two word characters; never before punctuation.
                    if out.chars().last().map(|p| p.is_alphanumeric()).unwrap_or(false)
                        && c.is_alphanumeric()
                    {
                        out.push(' ');
                    }
                    pending_space = false;
                }
                out.push(c);
            }
            _ => {}
        }
    }
    let decoded = decode_entities(&out);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Strip a small subset of Markdown to plain text.
pub fn strip_markdown(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let chars: Vec<char> = md.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // [text](url) -> text ; ![alt](url) -> ""
        if c == '[' {
            if let Some(close) = find_char(&chars, i + 1, ']') {
                if close + 1 < chars.len() && chars[close + 1] == '(' {
                    if let Some(end) = find_char(&chars, close + 2, ')') {
                        let is_image = i > 0 && chars[i - 1] == '!';
                        if is_image {
                            if let Some(prev) = out.pop() {
                                let _ = prev; // drop the already-emitted '!'
                            }
                        } else {
                            out.extend(&chars[i + 1..close]);
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        if matches!(c, '*' | '_' | '`' | '~') {
            i += 1;
            continue;
        }
        if c == '#' && (out.is_empty() || out.ends_with('\n')) {
            // heading marker
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out.trim().to_string()
}

fn find_char(chars: &[char], from: usize, target: char) -> Option<usize> {
    (from..chars.len()).find(|&i| chars[i] == target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_utm_and_click_ids() {
        let url = "https://example.com/page?id=42&utm_source=x&utm_medium=y&fbclid=abc&igshid=z#frag";
        let cleaned = strip_tracking_params(url).unwrap();
        assert_eq!(cleaned, "https://example.com/page?id=42#frag");
    }

    #[test]
    fn drops_empty_query() {
        let cleaned = strip_tracking_params("https://example.com/p?utm_source=a").unwrap();
        assert_eq!(cleaned, "https://example.com/p");
    }

    #[test]
    fn keeps_meaningful_params() {
        let cleaned = strip_tracking_params("https://youtu.be/x?t=42&si=abc").unwrap();
        assert_eq!(cleaned, "https://youtu.be/x?t=42");
    }

    #[test]
    fn extracts_urls_from_text() {
        let urls = extract_urls("look https://a.com/x, and www.b.org/y! ok tg://resolve?domain=z");
        assert_eq!(urls, vec!["https://a.com/x", "www.b.org/y", "tg://resolve?domain=z"]);
    }

    #[test]
    fn detects_apk_payload() {
        let r = analyze_url("https://evil.example.com/install/update.apk?x=1");
        assert_eq!(r.dangerous_extension.as_deref(), Some("apk"));
        assert!(r.is_suspicious());
        assert!(r.score >= 45);
    }

    #[test]
    fn detects_userinfo_phishing() {
        let r = analyze_url("https://telegram.org@evil.example/login");
        assert!(r.has_userinfo);
        assert!(r.reasons.iter().any(|s| s.contains("credentials")));
    }

    #[test]
    fn detects_punycode() {
        let r = analyze_url("https://xn--80ak6aa92e.com/");
        assert!(r.is_punycode);
    }

    #[test]
    fn detects_mixed_script() {
        // "аpple.com" with a Cyrillic 'а'.
        let r = analyze_url("https://аpple.com/");
        assert!(r.mixed_scripts);
    }

    #[test]
    fn detects_ip_literal() {
        assert!(analyze_url("http://192.168.0.1/x").is_ip_literal);
        assert!(analyze_url("http://[2001:db8::1]/").is_ip_literal);
    }

    #[test]
    fn clean_url_is_not_suspicious_low_score() {
        let r = analyze_url("https://example.com/article?id=7");
        assert!(!r.is_suspicious(), "reasons: {:?}", r.reasons);
        assert_eq!(r.score, 0);
    }

    #[test]
    fn html_entities_and_tags() {
        let t = html_to_text("<b>Hi</b> &amp; <a href='x'>bye</a>&#33;");
        assert_eq!(t, "Hi & bye!");
    }

    #[test]
    fn markdown_links_and_emphasis() {
        let t = strip_markdown("# Title\n[click](https://x) and **bold** `code`");
        assert_eq!(t, "Title\nclick and bold code");
    }

    #[test]
    fn dangerous_extension_case_insensitive() {
        assert!(is_dangerous_file("https://x/y/Setup.EXE"));
        assert!(!is_dangerous_file("https://x/y/photo.jpg"));
    }
}

/// True for Unicode combining-mark code points (used to detect zalgo text).
fn is_combining(cp: u32) -> bool {
    matches!(
        cp,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

/// Clean text for safe display/copy: drop zero-width and bidi-control characters, drop variation
/// selectors, cap runaway combining marks (zalgo) at two accents per base glyph, and collapse
/// repeated spaces. This mirrors the "filter zalgo / invisible characters" toggle.
pub fn sanitize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut combining_run = 0u32;
    let mut last_space = false;
    for c in input.chars() {
        let cp = c as u32;
        // Zero-width, bidi controls, soft hyphen, BOM, Mongolian vowel separator.
        if matches!(
            cp,
            0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF | 0x00AD | 0x180E
        ) {
            continue;
        }
        // Unicode variation selectors.
        if (0xFE00..=0xFE0F).contains(&cp) || (0xE0100..=0xE01EF).contains(&cp) {
            continue;
        }
        if is_combining(cp) {
            combining_run += 1;
            if combining_run > 2 {
                continue;
            }
            out.push(c);
            continue;
        }
        combining_run = 0;
        if c == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.push(c);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod sanitize_tests {
    use super::*;

    #[test]
    fn strips_zero_width_and_bidi() {
        assert_eq!(sanitize_text("a\u{200B}b\u{202E}c\u{FEFF}d"), "abcd");
        assert_eq!(sanitize_text("hello\u{00AD}world"), "helloworld");
    }

    #[test]
    fn caps_zalgo_combining_marks() {
        // 'e' + four combining accents → keep at most two.
        let out = sanitize_text("e\u{0301}\u{0302}\u{0303}\u{0304}");
        assert_eq!(out.chars().filter(|c| is_combining(*c as u32)).count(), 2);
        assert!(out.starts_with('e'));
    }

    #[test]
    fn keeps_normal_accents() {
        // "café" with a single combining acute is preserved.
        assert_eq!(sanitize_text("cafe\u{0301}"), "cafe\u{0301}");
    }

    #[test]
    fn collapses_repeated_spaces() {
        assert_eq!(sanitize_text("a   b    c"), "a b c");
    }

    #[test]
    fn trims_edges() {
        assert_eq!(sanitize_text("  spaced  "), "spaced");
    }
}

use serde::Serialize;
use url::Url;

const TRACKING_PARAMS: &[&str] = &[
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
    "utm_id", "fbclid", "igshid", "yclid", "gclid", "mc_cid", "mc_eid",
    "_hsenc", "_hsmi", "ref_src", "ref_url", "si",
];

const DANGEROUS_EXTENSIONS: &[&str] = &[
    ".apk", ".apks", ".xapk", ".exe", ".msi", ".bat", ".cmd", ".sh", ".dex", ".so",
];

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct LinkInspection {
    pub cleaned_url: String,
    pub is_punycode: bool,
    pub is_dangerous_file: bool,
    pub is_mismatched_display: bool,
    pub risk_level: u8, // 0 = safe, 1 = caution, 2 = high
}

/// Strip tracking query parameters (utm_*, fbclid, igshid, etc.) while preserving functional params.
pub fn clean_tracking_url(raw: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw.trim()) else {
        return raw.to_string();
    };
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let lower = k.to_ascii_lowercase();
            !lower.starts_with("utm_") && !TRACKING_PARAMS.contains(&lower.as_str())
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if pairs.is_empty() {
        parsed.set_query(None);
    } else {
        let mut qp = parsed.query_pairs_mut();
        qp.clear();
        for (k, v) in pairs {
            qp.append_pair(&k, &v);
        }
    }
    parsed.to_string()
}

/// Inspect a link (and optional display text) for phishing / punycode / dangerous APK/executables.
pub fn inspect_link(raw_url: &str, display_text: Option<&str>) -> LinkInspection {
    let cleaned = clean_tracking_url(raw_url);
    let parsed = Url::parse(&cleaned).ok();
    let host = parsed
        .as_ref()
        .and_then(|u| u.host_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let path = parsed
        .as_ref()
        .map(|u| u.path().to_ascii_lowercase())
        .unwrap_or_default();

    let is_punycode = host.contains("xn--");
    let is_dangerous_file = DANGEROUS_EXTENSIONS.iter().any(|ext| path.ends_with(ext));

    let is_mismatched_display = if let Some(disp) = display_text {
        if let Ok(disp_url) = Url::parse(disp.trim()) {
            let disp_host = disp_url.host_str().unwrap_or("").to_ascii_lowercase();
            !disp_host.is_empty() && !host.is_empty() && disp_host != host
        } else {
            false
        }
    } else {
        false
    };

    let risk_level = if is_mismatched_display || is_dangerous_file {
        2
    } else if is_punycode {
        1
    } else {
        0
    };

    LinkInspection {
        cleaned_url: cleaned,
        is_punycode,
        is_dangerous_file,
        is_mismatched_display,
        risk_level,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_tracking_url() {
        let cleaned = clean_tracking_url("https://example.com/post?id=42&utm_source=tg&fbclid=abc123&igshid=xyz");
        assert_eq!(cleaned, "https://example.com/post?id=42");
    }

    #[test]
    fn test_inspect_phishing_and_apk() {
        let apk = inspect_link("https://evil.com/payload.apk", None);
        assert!(apk.is_dangerous_file);
        assert_eq!(apk.risk_level, 2);

        let mismatch = inspect_link("https://evil.com/login", Some("https://telegram.org"));
        assert!(mismatch.is_mismatched_display);
        assert_eq!(mismatch.risk_level, 2);

        let puny = inspect_link("https://xn--tlegrm-1ua.com/", None);
        assert!(puny.is_punycode);
        assert_eq!(puny.risk_level, 1);
    }
}

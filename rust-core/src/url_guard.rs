//! URL sanitization and phishing risk inspection utilities.
//!
//! Pure-`std` implementation providing tracking parameter stripping and
//! heuristic phishing detection (punycode, mixed Cyrillic/Latin homoglyphs,
//! `@` userinfo authority tricks, IPv4 login/auth paths, lookalike domains
//! for Telegram/TON, and dangerous URL schemes).

const TRACKING_EXACT_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "si",
    "ref_src",
    "_hsenc",
    "_hsmi",
];

const DANGEROUS_SCHEMES: &[&str] = &["javascript", "data", "vbscript"];

const LOGIN_AUTH_TOKENS: &[&str] = &[
    "login",
    "logon",
    "signin",
    "auth",
    "oauth",
    "oauth2",
    "sso",
    "authenticate",
    "authorize",
    "password",
    "passwd",
];

const LOGIN_AUTH_SEGMENTS: &[&str] = &[
    "login",
    "log-in",
    "log_in",
    "logon",
    "signin",
    "sign-in",
    "sign_in",
    "auth",
    "oauth",
    "oauth2",
    "sso",
    "authenticate",
    "authorize",
    "verify",
    "password",
    "passwd",
    "2fa",
];

const OFFICIAL_DOMAINS: &[&str] = &["telegram.org", "t.me", "ton.org"];

/// Strips known tracking query parameters (`utm_*`, `fbclid`, `gclid`,
/// `yclid`, `mc_cid`, `mc_eid`, `igshid`, `si`, `ref_src`, `_hsenc`, `_hsmi`)
/// while preserving any remaining query parameters and the `#...` fragment.
pub fn strip_tracking_params(url: &str) -> String {
    let (before_frag, fragment) = match url.find('#') {
        Some(idx) => (&url[..idx], Some(&url[idx..])),
        None => (url, None),
    };

    let Some(q_idx) = before_frag.find('?') else {
        return url.to_string();
    };

    let base = &before_frag[..q_idx];
    let query = &before_frag[q_idx + 1..];

    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter(|pair| {
            let key = pair.split_once('=').map_or(*pair, |(k, _)| k);
            !is_tracking_param(key)
        })
        .collect();

    let mut out = String::with_capacity(url.len());
    out.push_str(base);
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(frag) = fragment {
        out.push_str(frag);
    }
    out
}

fn is_tracking_param(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.starts_with("utm_") || TRACKING_EXACT_PARAMS.contains(&lower.as_str())
}

/// Evaluates the phishing risk of a URL.
///
/// Returns:
/// - `0`: safe
/// - `1`: suspicious (punycode `xn--`, mixed Cyrillic/Latin homoglyphs,
///   `@` userinfo trick in authority, or IPv4 literal with a login/auth path)
/// - `2`: high risk (known lookalike domains for `telegram.org` / `t.me` /
///   `ton.org`, or dangerous schemes such as `javascript:` / `data:`)
pub fn check_phishing_risk(url: &str) -> u8 {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return 0;
    }

    if has_dangerous_scheme(trimmed) {
        return 2;
    }

    let parsed = parse_url_parts(trimmed);
    let authority = match parsed.authority {
        Some(auth) if !auth.is_empty() => auth,
        _ => return 0,
    };

    let has_userinfo_at = authority.contains('@');
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, hp)| hp);
    let raw_host = extract_host(host_port).trim_end_matches('.');
    if raw_host.is_empty() {
        return if has_userinfo_at { 1 } else { 0 };
    }

    let raw_host_lower = raw_host.to_lowercase();
    let labels: Vec<&str> = raw_host_lower.split('.').collect();
    let has_punycode = labels.iter().any(|l| l.starts_with("xn--"));

    let decoded_labels: Vec<String> = labels
        .iter()
        .map(|l| decode_punycode_label(l).unwrap_or_else(|| (*l).to_string()))
        .collect();
    let decoded_host = decoded_labels.join(".");

    if is_lookalike_domain(&raw_host_lower) || is_lookalike_domain(&decoded_host) {
        return 2;
    }

    let has_homoglyphs = has_mixed_cyrillic_latin(&labels)
        || has_mixed_cyrillic_latin_owned(&decoded_labels);
    let is_ipv4_auth = is_ipv4_literal(&raw_host_lower) && has_login_or_auth_path(parsed.path);

    if has_punycode || has_homoglyphs || has_userinfo_at || is_ipv4_auth {
        return 1;
    }

    0
}

struct UrlParts<'a> {
    authority: Option<&'a str>,
    path: &'a str,
}

fn has_dangerous_scheme(url: &str) -> bool {
    // Strip ASCII whitespace/control characters that browsers ignore before scheme parsing.
    let mut prefix = String::new();
    for ch in url.chars() {
        if ch.is_ascii_control() || ch.is_ascii_whitespace() {
            continue;
        }
        if ch == ':' {
            return DANGEROUS_SCHEMES.contains(&prefix.to_ascii_lowercase().as_str());
        }
        if ch == '/' || ch == '?' || ch == '#' {
            return false;
        }
        prefix.push(ch);
        if prefix.len() > 24 {
            return false;
        }
    }
    false
}

fn parse_url_parts(url: &str) -> UrlParts<'_> {
    let before_frag_query = url.split(['?', '#']).next().unwrap_or(url);

    if let Some(idx) = before_frag_query.find("://") {
        let rest = &url[idx + 3..];
        return split_authority_and_path(rest);
    }

    if let Some(rest) = url.strip_prefix("//") {
        return split_authority_and_path(rest);
    }

    if let Some(colon_idx) = before_frag_query.find(':') {
        let before_colon = &before_frag_query[..colon_idx];
        let after_colon = &before_frag_query[colon_idx + 1..];
        let after_before_slash = after_colon.split('/').next().unwrap_or(after_colon);

        let is_port = !after_before_slash.is_empty()
            && after_before_slash.chars().all(|c| c.is_ascii_digit());
        let valid_scheme = before_colon
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            && before_colon
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));

        // Non-authority scheme (e.g. mailto:user@example.com, tel:+123).
        if valid_scheme && !is_port && !before_colon.contains('.') {
            return UrlParts {
                authority: None,
                path: "",
            };
        }
    }

    split_authority_and_path(url)
}

fn split_authority_and_path(rest: &str) -> UrlParts<'_> {
    let end_auth = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end_auth];
    let after_auth = &rest[end_auth..];
    let path = after_auth.split(['?', '#']).next().unwrap_or("");
    UrlParts {
        authority: Some(authority),
        path,
    }
}

fn extract_host(host_port: &str) -> &str {
    if let Some(stripped) = host_port.strip_prefix('[') {
        if let Some(end) = stripped.find(']') {
            return &stripped[..end];
        }
    }
    host_port.split(':').next().unwrap_or(host_port)
}

fn is_ipv4_literal(host: &str) -> bool {
    let mut count = 0usize;
    for part in host.split('.') {
        count += 1;
        if count > 4 || part.is_empty() || part.len() > 3 || !part.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        if part.parse::<u8>().is_err() {
            return false;
        }
    }
    count == 4
}

fn has_login_or_auth_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    for raw_seg in lower.split('/') {
        if raw_seg.is_empty() {
            continue;
        }
        let seg = raw_seg.split('.').next().unwrap_or(raw_seg);
        if LOGIN_AUTH_SEGMENTS.contains(&seg) {
            return true;
        }
        for tok in seg.split(['-', '_']) {
            if LOGIN_AUTH_TOKENS.contains(&tok) {
                return true;
            }
        }
    }
    false
}

fn is_official_domain(host: &str) -> bool {
    OFFICIAL_DOMAINS.iter().any(|&official| {
        host == official
            || (host.len() > official.len()
                && host.ends_with(official)
                && host.as_bytes()[host.len() - official.len() - 1] == b'.')
    })
}

fn has_domain_prefix_impersonation(host: &str, official: &str) -> bool {
    let prefix = format!("{official}.");
    let nested = format!(".{official}.");
    host.starts_with(&prefix) || host.contains(&nested)
}

fn is_lookalike_domain(host: &str) -> bool {
    if host.is_empty() || is_official_domain(host) {
        return false;
    }

    let skeleton = to_confusable_skeleton(host);
    if is_official_domain(&skeleton) {
        return true;
    }

    let labels: Vec<&str> = host.split('.').collect();
    let skel_labels: Vec<&str> = skeleton.split('.').collect();

    // Subdomain/prefix impersonation like `telegram.org.evil.com`, `t.me.evil.com`, `ton.org.evil.com`.
    if has_domain_prefix_impersonation(host, "telegram.org")
        || has_domain_prefix_impersonation(host, "t.me")
        || has_domain_prefix_impersonation(host, "ton.org")
        || has_domain_prefix_impersonation(&skeleton, "telegram.org")
        || has_domain_prefix_impersonation(&skeleton, "t.me")
        || has_domain_prefix_impersonation(&skeleton, "ton.org")
    {
        return true;
    }

    // Impersonation of `t.me` (e.g. `t-me.org`, `t.ne`, `t.m3`, `t.mr`, `t.em`, `t.me.*`, homoglyphs).
    if check_t_me_lookalike(&labels) || check_t_me_lookalike(&skel_labels) {
        return true;
    }

    // Impersonation of `ton.org` (e.g. `ton-org.*`, `tonorg.*`, `ton.ogr`, `ton.orq`, `tonn.org`, `toon.org`).
    if check_ton_org_lookalike(&labels) || check_ton_org_lookalike(&skel_labels) {
        return true;
    }

    // Impersonation of `telegram.org` (brand label, hyphenated variants, or close typos).
    if check_telegram_lookalike(&labels) || check_telegram_lookalike(&skel_labels) {
        return true;
    }

    false
}

fn check_t_me_lookalike(labels: &[&str]) -> bool {
    if labels.len() >= 2 {
        let last2 = (labels[labels.len() - 2], labels[labels.len() - 1]);
        if matches!(
            last2,
            ("t", "ne") | ("t", "mr") | ("t", "em") | ("t", "m3") | ("tme", "org") | ("tme", "me")
        ) {
            return true;
        }
    }
    labels
        .iter()
        .any(|&l| l == "t-me" || l.starts_with("t-me-") || l.ends_with("-t-me"))
}

fn check_ton_org_lookalike(labels: &[&str]) -> bool {
    if labels.len() >= 2 {
        let sld = labels[labels.len() - 2];
        let tld = labels[labels.len() - 1];
        if (sld == "ton" && matches!(tld, "ogr" | "orq" | "0rg"))
            || (matches!(sld, "tonn" | "toon" | "tton" | "ton-org" | "tonorg") && tld == "org")
        {
            return true;
        }
    }
    labels
        .iter()
        .any(|&l| l == "ton-org" || l == "tonorg" || l.starts_with("ton-org-"))
}

fn check_telegram_lookalike(labels: &[&str]) -> bool {
    for &label in labels {
        if label.contains("telegram") || label.contains("telgram") || label.contains("telegam") {
            return true;
        }
        // Check Damerau-Levenshtein distance <= 2 against "telegram" for reasonably sized labels.
        let char_len = label.chars().count();
        if (6..=10).contains(&char_len) && damerau_levenshtein(label, "telegram") <= 2 {
            return true;
        }
        // Also check hyphen-separated parts (e.g. `telegrm-web.com`).
        for part in label.split('-') {
            let p_len = part.chars().count();
            if (6..=10).contains(&p_len) && damerau_levenshtein(part, "telegram") <= 2 {
                return true;
            }
        }
    }
    false
}

fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let n = a.len();
    let m = b.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }

    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }

    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut val = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                val = val.min(d[i - 2][j - 2] + cost);
            }
            d[i][j] = val;
        }
    }
    d[n][m]
}

/// Maps common Cyrillic, Greek, fullwidth, accented Latin, and ASCII leetspeak
/// homoglyphs to a canonical ASCII skeleton for lookalike comparison.
fn to_confusable_skeleton(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            // Cyrillic lowercase & uppercase homoglyphs
            'а' | 'А' | 'ɑ' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'α' => 'a',
            'в' | 'В' | 'ь' | 'Ь' | 'ß' => 'b',
            'с' | 'С' | 'ç' | 'ć' | 'č' => 'c',
            'ԁ' | 'Ԁ' | 'ď' | 'đ' => 'd',
            'е' | 'Е' | 'ё' | 'Ё' | 'є' | 'Є' | 'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ε' => 'e',
            'ғ' | 'Ғ' => 'f',
            'ɡ' | 'ġ' | 'ğ' | 'ģ' => 'g',
            'һ' | 'Һ' | 'н' | 'Н' | 'η' => 'h',
            'і' | 'І' | 'ї' | 'Ї' | 'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' | 'ı' | 'ι' | '1' | '|' => 'l',
            'ј' | 'Ј' => 'j',
            'к' | 'К' | 'ķ' | 'κ' => 'k',
            'ӏ' | 'Ӏ' | 'ļ' | 'ľ' | 'ł' => 'l',
            'м' | 'М' | 'ṁ' => 'm',
            'п' | 'ո' | 'ñ' | 'ń' | 'ň' | 'ņ' => 'n',
            'о' | 'О' | 'ө' | 'Ө' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ο' | '0' => 'o',
            'р' | 'Р' | 'ρ' => 'p',
            'ԛ' | 'գ' => 'q',
            'г' | 'Г' | 'ŕ' | 'ř' | 'ŗ' => 'r',
            'ѕ' | 'Ѕ' | 'ś' | 'š' | 'ş' | '5' | '$' => 's',
            'т' | 'Т' | 'ţ' | 'ť' | 'τ' | '7' => 't',
            'ц' | 'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'μ' => 'u',
            'ѵ' | 'Ѵ' | 'ν' => 'v',
            'ԝ' | 'Ԝ' | 'ա' => 'w',
            'х' | 'Х' | 'χ' => 'x',
            'у' | 'У' | 'ү' | 'Ү' | 'ý' | 'ÿ' => 'y',
            'ź' | 'ž' | 'ż' => 'z',
            // ASCII leetspeak digits not handled above
            '3' => 'e',
            '4' => 'a',
            '6' => 'g',
            // Fullwidth ASCII range
            '\u{FF01}'..='\u{FF5E}' => {
                let ascii = (ch as u32 - 0xFF01 + 0x21) as u8 as char;
                ascii.to_ascii_lowercase()
            }
            _ => ch,
        };
        out.push(mapped);
    }

    // Collapse common multi-character visual homoglyphs.
    out.replace("rn", "m").replace("vv", "w")
}

fn has_mixed_cyrillic_latin(labels: &[&str]) -> bool {
    let mut host_has_latin = false;
    let mut has_pure_cyrillic_confusable_label = false;

    for &label in labels {
        let mut has_latin = false;
        let mut has_cyrillic = false;
        let mut all_cyrillic_confusable = !label.is_empty();

        for ch in label.chars() {
            if is_latin_alpha(ch) {
                has_latin = true;
                all_cyrillic_confusable = false;
            } else if is_cyrillic(ch) {
                has_cyrillic = true;
                if !is_cyrillic_confusable(ch) {
                    all_cyrillic_confusable = false;
                }
            } else if !ch.is_ascii_digit() && ch != '-' {
                all_cyrillic_confusable = false;
            }
        }

        if has_latin && has_cyrillic {
            return true;
        }
        if has_latin {
            host_has_latin = true;
        }
        if has_cyrillic && all_cyrillic_confusable {
            has_pure_cyrillic_confusable_label = true;
        }
    }

    host_has_latin && has_pure_cyrillic_confusable_label
}

fn has_mixed_cyrillic_latin_owned(labels: &[String]) -> bool {
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    has_mixed_cyrillic_latin(&refs)
}

fn is_latin_alpha(ch: char) -> bool {
    ch.is_ascii_alphabetic()
        || ('\u{00C0}'..='\u{024F}').contains(&ch)
        || ('\u{1E00}'..='\u{1EFF}').contains(&ch)
}

fn is_cyrillic(ch: char) -> bool {
    ('\u{0400}'..='\u{04FF}').contains(&ch)
        || ('\u{0500}'..='\u{052F}').contains(&ch)
        || ('\u{2DE0}'..='\u{2DFF}').contains(&ch)
        || ('\u{A640}'..='\u{A69F}').contains(&ch)
}

fn is_cyrillic_confusable(ch: char) -> bool {
    matches!(
        ch,
        'а' | 'А'
            | 'в' | 'В'
            | 'е' | 'Е'
            | 'ё' | 'Ё'
            | 'є' | 'Є'
            | 'і' | 'І'
            | 'ї' | 'Ї'
            | 'ј' | 'Ј'
            | 'к' | 'К'
            | 'м' | 'М'
            | 'н' | 'Н'
            | 'о' | 'О'
            | 'р' | 'Р'
            | 'с' | 'С'
            | 'т' | 'Т'
            | 'у' | 'У'
            | 'х' | 'Х'
            | 'ѕ' | 'Ѕ'
            | 'һ' | 'Һ'
            | 'ԁ' | 'Ԁ'
            | 'ԛ' | 'ԝ' | 'Ԝ'
            | 'ѵ' | 'Ѵ'
            | 'ӏ' | 'Ӏ'
    )
}

/// Decodes a single RFC 3492 Punycode label (e.g. `xn--bcher-kva` -> `bücher`).
fn decode_punycode_label(label: &str) -> Option<String> {
    const BASE: usize = 36;
    const TMIN: usize = 1;
    const TMAX: usize = 26;
    const SKEW: usize = 38;
    const DAMP: usize = 700;
    const INITIAL_BIAS: usize = 72;
    const INITIAL_N: u32 = 128;

    let lower = label.to_ascii_lowercase();
    let encoded = lower.strip_prefix("xn--")?;
    if encoded.is_empty() {
        return None;
    }

    let (basic, extended) = match encoded.rfind('-') {
        Some(pos) => (&encoded[..pos], &encoded[pos + 1..]),
        None => ("", encoded),
    };

    if !basic.is_ascii() {
        return None;
    }

    let mut output: Vec<char> = basic.chars().collect();
    let mut n: u32 = INITIAL_N;
    let mut i: usize = 0;
    let mut bias: usize = INITIAL_BIAS;

    let ext_bytes = extended.as_bytes();
    let mut idx = 0;
    while idx < ext_bytes.len() {
        let oldi = i;
        let mut w: usize = 1;
        let mut k: usize = BASE;

        loop {
            if idx >= ext_bytes.len() {
                return None;
            }
            let b = ext_bytes[idx];
            idx += 1;

            let digit = match b {
                b'a'..=b'z' => (b - b'a') as usize,
                b'A'..=b'Z' => (b - b'A') as usize,
                b'0'..=b'9' => (b - b'0' + 26) as usize,
                _ => return None,
            };

            i = i.checked_add(digit.checked_mul(w)?)?;
            let t = if k <= bias {
                TMIN
            } else if k >= bias + TMAX {
                TMAX
            } else {
                k - bias
            };

            if digit < t {
                break;
            }
            w = w.checked_mul(BASE - t)?;
            k += BASE;
        }

        let len_plus_1 = output.len() + 1;
        bias = {
            let mut d = if oldi == 0 {
                (i - oldi) / DAMP
            } else {
                (i - oldi) / 2
            };
            d += d / len_plus_1;
            let mut k = 0;
            while d > ((BASE - TMIN) * TMAX) / 2 {
                d /= BASE - TMIN;
                k += BASE;
            }
            k + (((BASE - TMIN + 1) * d) / (d + SKEW))
        };

        let n_inc = u32::try_from(i / len_plus_1).ok()?;
        n = n.checked_add(n_inc)?;
        i %= len_plus_1;

        let ch = char::from_u32(n)?;
        output.insert(i, ch);
        i += 1;
    }

    Some(output.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_all_specified_tracking_params_and_keep_others() {
        let url = "https://example.com/watch?v=dQw4w9WgXcQ&utm_source=tg&utm_medium=chat&utm_campaign=spring&utm_term=rust&utm_content=btn&fbclid=fb1&gclid=gc1&yclid=yc1&mc_cid=mc1&mc_eid=mc2&igshid=ig1&si=yt1&ref_src=tw&ref=keep&_hsenc=hs1&_hsmi=hs2#t=42s";
        let cleaned = strip_tracking_params(url);
        assert_eq!(cleaned, "https://example.com/watch?v=dQw4w9WgXcQ&ref=keep#t=42s");
    }

    #[test]
    fn strip_tracking_params_preserves_fragment_when_no_params_remain() {
        let url = "https://t.me/morowgram?utm_source=share&si=abc123#post-99";
        assert_eq!(strip_tracking_params(url), "https://t.me/morowgram#post-99");
    }

    #[test]
    fn strip_tracking_params_handles_no_query_and_case_insensitivity() {
        assert_eq!(
            strip_tracking_params("https://telegram.org/faq#privacy"),
            "https://telegram.org/faq#privacy"
        );
        assert_eq!(
            strip_tracking_params("https://example.com/p?UTM_SOURCE=x&FbClId=y&site=kept&page=2"),
            "https://example.com/p?site=kept&page=2"
        );
    }

    #[test]
    fn strip_tracking_params_handles_flag_params_and_equals_in_values() {
        let url = "https://example.com/auth?token=abc==&fbclid&flag&si=123";
        assert_eq!(
            strip_tracking_params(url),
            "https://example.com/auth?token=abc==&flag"
        );
    }

    #[test]
    fn strip_tracking_params_does_not_remove_partial_matches_like_site() {
        let url = "https://example.com/?site=telegram&signal=1&utm_id=99&ref_src_extra=keep";
        assert_eq!(
            strip_tracking_params(url),
            "https://example.com/?site=telegram&signal=1&ref_src_extra=keep"
        );
    }

    #[test]
    fn safe_urls_return_zero() {
        assert_eq!(check_phishing_risk("https://telegram.org"), 0);
        assert_eq!(check_phishing_risk("https://web.telegram.org/k/#@durov"), 0);
        assert_eq!(check_phishing_risk("https://t.me/durov"), 0);
        assert_eq!(check_phishing_risk("https://t.me/@username"), 0);
        assert_eq!(check_phishing_risk("https://ton.org/en/wallets"), 0);
        assert_eq!(check_phishing_risk("https://docs.ton.org/develop/overview"), 0);
        assert_eq!(check_phishing_risk("https://proton.org/mail"), 0);
        assert_eq!(check_phishing_risk("https://boston.org/news"), 0);
        assert_eq!(check_phishing_risk("https://tonkeeper.com"), 0);
        assert_eq!(check_phishing_risk("mailto:support@telegram.org"), 0);
        assert_eq!(check_phishing_risk("http://192.168.1.1:8080/status"), 0);
        assert_eq!(check_phishing_risk("http://10.0.0.1/blog/author/admin"), 0);
    }

    #[test]
    fn suspicious_punycode_homoglyphs_userinfo_and_ipv4_auth_return_one() {
        // Punycode
        assert_eq!(check_phishing_risk("https://xn--bcher-kva.de/books"), 1);
        assert_eq!(check_phishing_risk("https://XN--E1AWD7F.XN--P1AI"), 1);

        // Mixed Cyrillic/Latin homoglyphs (non-Telegram/TON domains)
        assert_eq!(check_phishing_risk("https://p\u{0430}ypal.com/home"), 1);
        assert_eq!(check_phishing_risk("https://g\u{043e}\u{043e}gle.com"), 1);
        assert_eq!(check_phishing_risk("https://\u{043e}.com"), 1);

        // @ userinfo trick in authority
        assert_eq!(check_phishing_risk("https://telegram.org@evil.com/phish"), 1);
        assert_eq!(check_phishing_risk("https://user:pass@example.org"), 1);

        // IPv4 literal with login/auth path
        assert_eq!(check_phishing_risk("http://192.168.1.10/login"), 1);
        assert_eq!(check_phishing_risk("https://203.0.113.5:8443/oauth2/authorize"), 1);
        assert_eq!(check_phishing_risk("http://45.33.32.156/user-auth/sign-in"), 1);
        assert_eq!(check_phishing_risk("198.51.100.2/admin/login.php"), 1);
    }

    #[test]
    fn high_risk_dangerous_schemes_return_two() {
        assert_eq!(check_phishing_risk("javascript:alert(1)"), 2);
        assert_eq!(check_phishing_risk("  JAVASCRIPT:void(0)"), 2);
        assert_eq!(check_phishing_risk("java\tscript:alert(document.cookie)"), 2);
        assert_eq!(check_phishing_risk("data:text/html,<script>alert(1)</script>"), 2);
        assert_eq!(check_phishing_risk("DATA:text/plain;base64,SGVsbG8="), 2);
        assert_eq!(check_phishing_risk("vbscript:msgbox(1)"), 2);
    }

    #[test]
    fn high_risk_lookalike_domains_return_two() {
        // Homoglyph lookalikes for telegram.org / t.me / ton.org
        assert_eq!(check_phishing_risk("https://t\u{0435}legram.org"), 2);
        assert_eq!(check_phishing_risk("https://t.m\u{0435}/airdrop"), 2);
        assert_eq!(check_phishing_risk("https://\u{0442}.me/claim"), 2);
        assert_eq!(check_phishing_risk("https://t\u{043e}n.org"), 2);

        // Punycode-encoded homoglyph of telegram.org (`tеlegram.org` with Cyrillic е)
        assert_eq!(check_phishing_risk("https://xn--tlegram-7gg.org"), 2);

        // Typosquatting / leetspeak / impersonation domains
        assert_eq!(check_phishing_risk("https://te1egram.org/web"), 2);
        assert_eq!(check_phishing_risk("https://telegrarn.org"), 2);
        assert_eq!(check_phishing_risk("https://telgram.org"), 2);
        assert_eq!(check_phishing_risk("https://telegram-login.com"), 2);
        assert_eq!(check_phishing_risk("https://telegram.org.evil.com"), 2);
        assert_eq!(check_phishing_risk("https://t-me.org/channel"), 2);
        assert_eq!(check_phishing_risk("https://t.me.phishing.xyz"), 2);
        assert_eq!(check_phishing_risk("https://t0n.org/stake"), 2);
        assert_eq!(check_phishing_risk("https://ton-org.com/connect"), 2);
        assert_eq!(check_phishing_risk("https://ton.org.claim-airdrop.net"), 2);
        assert_eq!(check_phishing_risk("https://wallet.ton.org.evil.com"), 2);
    }

    #[test]
    fn punycode_decoder_handles_valid_and_invalid_labels() {
        assert_eq!(decode_punycode_label("xn--bcher-kva").as_deref(), Some("bücher"));
        assert_eq!(
            decode_punycode_label("xn--tlegram-7gg").as_deref(),
            Some("t\u{0435}legram")
        );
        assert_eq!(decode_punycode_label("example"), None);
        assert_eq!(decode_punycode_label("xn--"), None);
    }
}

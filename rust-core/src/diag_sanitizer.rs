//! Diagnostic log sanitizer for `RustDiagnosticsPreferencesEntry`.
//!
//! Redacts sensitive credentials (Telegram bot tokens, HTTP Bearer tokens,
//! `api_hash` / `password` assignments, and E.164 phone numbers) using a
//! pure-`std`, allocation-conscious scanner without external regex dependencies.

const SECRET_KEYS: &[&str] = &["api_hash", "password"];

const REDACTED: &str = "[REDACTED]";
const REDACTED_BOT_TOKEN: &str = "[REDACTED_BOT_TOKEN]";
const REDACTED_PHONE: &str = "[REDACTED_PHONE]";

/// Sanitizes a single diagnostic log line by masking Telegram bot tokens,
/// Bearer tokens, `api_hash=...`, `password=...`, and phone numbers (`+\d{7,15}`).
pub fn sanitize_log_line(line: &str) -> String {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut last_copied = 0;
    let mut i = 0;

    while i < len {
        let b = bytes[i];
        if b >= 0x80 {
            let ch_len = line[i..].chars().next().map_or(1, |c| c.len_utf8());
            i += ch_len;
            continue;
        }

        if let Some((match_end, replacement)) = try_match_kv_secret(line, i) {
            out.push_str(&line[last_copied..i]);
            out.push_str(&replacement);
            i = match_end;
            last_copied = match_end;
            continue;
        }

        if let Some((match_end, replacement)) = try_match_bearer(line, i) {
            out.push_str(&line[last_copied..i]);
            out.push_str(&replacement);
            i = match_end;
            last_copied = match_end;
            continue;
        }

        if let Some(match_end) = try_match_bot_token(bytes, i) {
            out.push_str(&line[last_copied..i]);
            out.push_str(REDACTED_BOT_TOKEN);
            i = match_end;
            last_copied = match_end;
            continue;
        }

        if let Some(match_end) = try_match_phone(bytes, i) {
            out.push_str(&line[last_copied..i]);
            out.push_str(REDACTED_PHONE);
            i = match_end;
            last_copied = match_end;
            continue;
        }

        i += 1;
    }

    if last_copied == 0 {
        return line.to_string();
    }
    out.push_str(&line[last_copied..]);
    out
}

/// Sanitizes a multi-line diagnostic log block, retaining at most the last
/// `max_lines` lines with normalized `\n` line endings.
pub fn sanitize_log_block(log: &str, max_lines: usize) -> String {
    if max_lines == 0 || log.is_empty() {
        return String::new();
    }

    let lines: Vec<&str> = log.lines().collect();
    if lines.is_empty() {
        return String::new();
    }

    let start = lines.len().saturating_sub(max_lines);
    let mut out = String::new();
    for (idx, line) in lines[start..].iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&sanitize_log_line(line));
    }
    out
}

fn is_word_boundary_before(bytes: &[u8], idx: usize) -> bool {
    idx == 0 || (!bytes[idx - 1].is_ascii_alphanumeric() && bytes[idx - 1] != b'_')
}

fn starts_with_ascii_ignore_case(haystack: &[u8], prefix: &[u8]) -> bool {
    haystack.len() >= prefix.len() && haystack[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn skip_hspace(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'\t') {
        idx += 1;
    }
    idx
}

fn is_redacted_placeholder(rest: &str) -> bool {
    rest.starts_with(REDACTED)
        || rest.starts_with(REDACTED_BOT_TOKEN)
        || rest.starts_with(REDACTED_PHONE)
}

fn is_token_delimiter(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            ',' | ';' | '&' | ')' | ']' | '}' | '>' | '<' | '"' | '\''
        )
}

fn scan_unquoted_value_end(rest: &str) -> usize {
    for (idx, ch) in rest.char_indices() {
        if is_token_delimiter(ch) {
            return idx;
        }
    }
    rest.len()
}

fn scan_bearer_token_end(rest: &str) -> usize {
    for (idx, ch) in rest.char_indices() {
        if ch.is_whitespace()
            || matches!(ch, ',' | ';' | ')' | ']' | '}' | '>' | '<' | '"' | '\'')
        {
            return idx;
        }
    }
    rest.len()
}

/// Scans inside a quoted string starting immediately after the opening quote.
/// Returns `(bytes_consumed_including_closing_quote_if_any, inner_end_offset, closed)`.
fn scan_quoted_body(rest: &str, quote: char) -> (usize, usize, bool) {
    let mut escaped = false;
    for (idx, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            return (idx + ch.len_utf8(), idx, true);
        }
    }
    (rest.len(), rest.len(), false)
}

fn try_match_kv_secret(line: &str, idx: usize) -> Option<(usize, String)> {
    let bytes = line.as_bytes();

    // JSON-style: `"api_hash": "value"` or `"password": "value"`
    if bytes[idx] == b'"' {
        for key in SECRET_KEYS {
            let key_bytes = key.as_bytes();
            let after_key = idx + 1 + key_bytes.len();
            if after_key < bytes.len()
                && starts_with_ascii_ignore_case(&bytes[idx + 1..], key_bytes)
                && bytes[after_key] == b'"'
            {
                let colon_pos = skip_hspace(bytes, after_key + 1);
                if colon_pos < bytes.len() && bytes[colon_pos] == b':' {
                    let quote_pos = skip_hspace(bytes, colon_pos + 1);
                    if quote_pos < bytes.len() && bytes[quote_pos] == b'"' {
                        let body_start = quote_pos + 1;
                        let (consumed, inner_end, closed) =
                            scan_quoted_body(&line[body_start..], '"');
                        let inner = &line[body_start..body_start + inner_end];
                        if inner.is_empty() || inner == REDACTED {
                            return None;
                        }
                        let mut masked = String::from(&line[idx..body_start]);
                        masked.push_str(REDACTED);
                        if closed {
                            masked.push('"');
                        }
                        return Some((body_start + consumed, masked));
                    }
                }
            }
        }
        return None;
    }

    if !is_word_boundary_before(bytes, idx) {
        return None;
    }

    for key in SECRET_KEYS {
        let key_bytes = key.as_bytes();
        if !starts_with_ascii_ignore_case(&bytes[idx..], key_bytes) {
            continue;
        }
        let after_key = idx + key_bytes.len();
        let eq_pos = skip_hspace(bytes, after_key);
        if eq_pos >= bytes.len() || bytes[eq_pos] != b'=' {
            continue;
        }
        let val_start = skip_hspace(bytes, eq_pos + 1);
        if val_start >= bytes.len() {
            return None;
        }

        let first = bytes[val_start];
        if first == b'"' || first == b'\'' {
            let quote = first as char;
            let body_start = val_start + 1;
            let (consumed, inner_end, closed) = scan_quoted_body(&line[body_start..], quote);
            let inner = &line[body_start..body_start + inner_end];
            if inner.is_empty() || inner == REDACTED {
                return None;
            }
            let mut masked = String::from(&line[idx..body_start]);
            masked.push_str(REDACTED);
            if closed {
                masked.push(quote);
            }
            return Some((body_start + consumed, masked));
        }

        let val_len = scan_unquoted_value_end(&line[val_start..]);
        if val_len == 0 || is_redacted_placeholder(&line[val_start..]) {
            return None;
        }
        let mut masked = String::from(&line[idx..val_start]);
        masked.push_str(REDACTED);
        return Some((val_start + val_len, masked));
    }

    None
}

fn try_match_bearer(line: &str, idx: usize) -> Option<(usize, String)> {
    let bytes = line.as_bytes();
    const BEARER: &[u8] = b"bearer";

    if !is_word_boundary_before(bytes, idx)
        || !starts_with_ascii_ignore_case(&bytes[idx..], BEARER)
    {
        return None;
    }

    let after_word = idx + BEARER.len();
    let token_start = skip_hspace(bytes, after_word);
    if token_start == after_word || token_start >= bytes.len() {
        return None;
    }

    let token_len = scan_bearer_token_end(&line[token_start..]);
    if token_len == 0 || is_redacted_placeholder(&line[token_start..]) {
        return None;
    }

    let mut masked = String::from(&line[idx..token_start]);
    masked.push_str(REDACTED);
    Some((token_start + token_len, masked))
}

fn try_match_bot_token(bytes: &[u8], idx: usize) -> Option<usize> {
    if !bytes[idx].is_ascii_digit() {
        return None;
    }
    if idx > 0 && bytes[idx - 1].is_ascii_digit() {
        return None;
    }

    let mut j = idx;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        j += 1;
    }
    if j - idx < 6 || j >= bytes.len() || bytes[j] != b':' {
        return None;
    }

    let secret_start = j + 1;
    let mut k = secret_start;
    while k < bytes.len()
        && (bytes[k].is_ascii_alphanumeric() || bytes[k] == b'_' || bytes[k] == b'-')
    {
        k += 1;
    }

    if k - secret_start >= 20 {
        Some(k)
    } else {
        None
    }
}

fn try_match_phone(bytes: &[u8], idx: usize) -> Option<usize> {
    if bytes[idx] != b'+' {
        return None;
    }
    if idx > 0 && (bytes[idx - 1].is_ascii_alphanumeric() || bytes[idx - 1] == b'+') {
        return None;
    }

    let mut j = idx + 1;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        j += 1;
    }

    let digit_count = j - (idx + 1);
    if (7..=15).contains(&digit_count) {
        Some(j)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_telegram_bot_tokens_standalone_and_in_urls() {
        let token = "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";
        assert_eq!(sanitize_log_line(token), "[REDACTED_BOT_TOKEN]");

        let url = format!("POST https://api.telegram.org/bot{token}/sendMessage?chat_id=42");
        assert_eq!(
            sanitize_log_line(&url),
            "POST https://api.telegram.org/bot[REDACTED_BOT_TOKEN]/sendMessage?chat_id=42"
        );

        let file_url = format!("GET https://api.telegram.org/file/bot123456:abc_DEF-0123456789_xyz/a.jpg");
        assert_eq!(
            sanitize_log_line(&file_url),
            "GET https://api.telegram.org/file/bot[REDACTED_BOT_TOKEN]/a.jpg"
        );
    }

    #[test]
    fn ignores_non_bot_token_colons() {
        let short_id = "12345:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";
        assert_eq!(sanitize_log_line(short_id), short_id);

        let short_secret = "123456789:short_secret_19char";
        assert_eq!(sanitize_log_line(short_secret), short_secret);

        let timestamp = "2026-11-29 12:34:56 info started";
        assert_eq!(sanitize_log_line(timestamp), timestamp);
    }

    #[test]
    fn masks_bearer_tokens_case_insensitively() {
        assert_eq!(
            sanitize_log_line("Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.abc.def"),
            "Authorization: Bearer [REDACTED]"
        );
        assert_eq!(
            sanitize_log_line("header authorization: bearer tok_123-abc/xyz=="),
            "header authorization: bearer [REDACTED]"
        );
        assert_eq!(
            sanitize_log_line(r#"{"Authorization": "Bearer secret_jwt_token"}"#),
            r#"{"Authorization": "Bearer [REDACTED]"}"#
        );
        // Word boundary & empty token checks
        assert_eq!(
            sanitize_log_line("custom_bearer token123"),
            "custom_bearer token123"
        );
        assert_eq!(sanitize_log_line("Bearer   "), "Bearer   ");
    }

    #[test]
    fn masks_api_hash_and_password_assignments() {
        assert_eq!(
            sanitize_log_line("init api_hash=0123456789abcdef0123456789abcdef api_id=12345"),
            "init api_hash=[REDACTED] api_id=12345"
        );
        assert_eq!(
            sanitize_log_line("url?api_id=99&API_HASH=deadbeef1234&debug=1"),
            "url?api_id=99&API_HASH=[REDACTED]&debug=1"
        );
        assert_eq!(
            sanitize_log_line(r#"login password="my \"secret\" pass" user=alice"#),
            r#"login password="[REDACTED]" user=alice"#
        );
        assert_eq!(
            sanitize_log_line("login Password = 's3cr3t!'; ok=true"),
            "login Password = '[REDACTED]'; ok=true"
        );
        assert_eq!(
            sanitize_log_line(r#"{"api_hash": "abcd1234", "password": "pw"}"#),
            r#"{"api_hash": "[REDACTED]", "password": "[REDACTED]"}"#
        );
        // Should not mask unrelated keys sharing prefix or empty values
        assert_eq!(
            sanitize_log_line("password_min_len=8 api_hash= "),
            "password_min_len=8 api_hash= "
        );
    }

    #[test]
    fn masks_phone_numbers_within_e164_bounds() {
        assert_eq!(
            sanitize_log_line("auth sent code to +14155552671 via sms"),
            "auth sent code to [REDACTED_PHONE] via sms"
        );
        assert_eq!(
            sanitize_log_line("phone=+1234567 (+123456789012345)"),
            "phone=[REDACTED_PHONE] ([REDACTED_PHONE])"
        );
        // Too short (<7) or too long (>15) or preceded by alphanumeric
        assert_eq!(sanitize_log_line("short +123456"), "short +123456");
        assert_eq!(
            sanitize_log_line("long +1234567890123456"),
            "long +1234567890123456"
        );
        assert_eq!(sanitize_log_line("expr 1+12345678"), "expr 1+12345678");
        assert_eq!(
            sanitize_log_line("b64 abc+1234567890"),
            "b64 abc+1234567890"
        );
    }

    #[test]
    fn handles_utf8_and_multiple_secrets_on_one_line() {
        let input = "Пользователь +79991234567 вошёл: password=секрет_пароль, Bearer токен123, bot 1234567:AAHxxxxxxxxxxxxxxxxxxxx";
        let expected = "Пользователь [REDACTED_PHONE] вошёл: password=[REDACTED], Bearer [REDACTED], bot [REDACTED_BOT_TOKEN]";
        assert_eq!(sanitize_log_line(input), expected);
        // Idempotent
        assert_eq!(sanitize_log_line(&expected), expected);
    }

    #[test]
    fn handles_edge_cases_and_is_idempotent() {
        assert_eq!(sanitize_log_line(""), "");
        assert_eq!(sanitize_log_line("plain log line 12345:abc"), "plain log line 12345:abc");
        assert_eq!(sanitize_log_line("password="), "password=");
        assert_eq!(sanitize_log_line("password=\"\""), "password=\"\"");
        assert_eq!(sanitize_log_line("password=\"unclosed"), "password=\"[REDACTED]");
        assert_eq!(sanitize_log_line("password=\"trailing\\"), "password=\"[REDACTED]");

        let multi = r#"{"api_hash": "secret", "auth": "Bearer tok.123"} phone=+79001112233 bot123456:ABCDEFGHIJKLMNOPQRST"#;
        let once = sanitize_log_line(multi);
        assert_eq!(
            once,
            r#"{"api_hash": "[REDACTED]", "auth": "Bearer [REDACTED]"} phone=[REDACTED_PHONE] bot[REDACTED_BOT_TOKEN]"#
        );
        assert_eq!(sanitize_log_line(&once), once);
    }

    #[test]
    fn sanitizes_log_block_and_respects_max_lines() {
        let log = "line1 ok\r\nline2 phone=+14155552671\nline3 api_hash=secret123\nline4 Bearer tok999\n";
        assert_eq!(sanitize_log_block(log, 0), "");
        assert_eq!(sanitize_log_block("", 10), "");
        assert_eq!(
            sanitize_log_block(log, 2),
            "line3 api_hash=[REDACTED]\nline4 Bearer [REDACTED]"
        );
        assert_eq!(
            sanitize_log_block(log, 10),
            "line1 ok\nline2 phone=[REDACTED_PHONE]\nline3 api_hash=[REDACTED]\nline4 Bearer [REDACTED]"
        );
    }
}

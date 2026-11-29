/// Seconds in a standard 24-hour day (no leap-second adjustment for Unix time).
const SECS_PER_DAY: i64 = 86_400;

/// Unicode ellipsis character appended when truncating preview text.
const ELLIPSIS: char = '\u{2026}';

/// Format a Unix timestamp (seconds since 1970-01-01T00:00:00Z) into a clock string.
///
/// Uses pure `std` integer arithmetic with no external crates and handles negative
/// timestamps, arbitrary `tz_offset_secs`, and `i64` extremes without overflow.
///
/// Output formats:
/// - `use_24h = true,  with_seconds = false` -> `HH:MM` (e.g. `"09:05"`, `"23:59"`)
/// - `use_24h = true,  with_seconds = true`  -> `HH:MM:SS` (e.g. `"09:05:07"`)
/// - `use_24h = false, with_seconds = false` -> `h:MM AM/PM` (e.g. `"12:00 AM"`, `"2:05 PM"`)
/// - `use_24h = false, with_seconds = true`  -> `h:MM:SS AM/PM` (e.g. `"12:00:01 PM"`)
pub fn format_unix_time(
    unix_secs: i64,
    tz_offset_secs: i32,
    with_seconds: bool,
    use_24h: bool,
) -> String {
    // Reduce both terms modulo SECS_PER_DAY before adding so extreme i64/i32 inputs never overflow.
    let unix_mod = unix_secs.rem_euclid(SECS_PER_DAY);
    let tz_mod = i64::from(tz_offset_secs).rem_euclid(SECS_PER_DAY);
    let secs_of_day = (unix_mod + tz_mod).rem_euclid(SECS_PER_DAY) as u32;

    let hour = (secs_of_day / 3_600) as u8;
    let rem = secs_of_day % 3_600;
    let minute = (rem / 60) as u8;
    let second = (rem % 60) as u8;

    // Max length is "12:59:59 PM" (11 ASCII bytes).
    let mut out = String::with_capacity(11);

    if use_24h {
        push_two_digits(&mut out, hour);
        out.push(':');
        push_two_digits(&mut out, minute);
        if with_seconds {
            out.push(':');
            push_two_digits(&mut out, second);
        }
    } else {
        let (display_hour, suffix) = match hour {
            0 => (12, " AM"),
            1..=11 => (hour, " AM"),
            12 => (12, " PM"),
            _ => (hour - 12, " PM"),
        };
        if display_hour >= 10 {
            out.push('1');
            out.push(char::from(b'0' + (display_hour - 10)));
        } else {
            out.push(char::from(b'0' + display_hour));
        }
        out.push(':');
        push_two_digits(&mut out, minute);
        if with_seconds {
            out.push(':');
            push_two_digits(&mut out, second);
        }
        out.push_str(suffix);
    }

    out
}

#[inline]
fn push_two_digits(out: &mut String, value: u8) {
    debug_assert!(value < 100);
    out.push(char::from(b'0' + (value / 10)));
    out.push(char::from(b'0' + (value % 10)));
}

#[inline]
fn is_zero_width_copy_char(ch: char) -> bool {
    matches!(ch, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}')
}

/// Strip invisible zero-width formatting characters (`U+200B`, `U+200C`, `U+200D`, `U+FEFF`)
/// when copying user names or message text to the clipboard.
pub fn sanitize_zero_width_for_copy(input: &str) -> String {
    let mut out: Option<String> = None;
    let mut last = 0;

    for (idx, ch) in input.char_indices() {
        if is_zero_width_copy_char(ch) {
            let buf = out.get_or_insert_with(|| String::with_capacity(input.len()));
            buf.push_str(&input[last..idx]);
            last = idx + ch.len_utf8();
        }
    }

    match out {
        Some(mut buf) => {
            buf.push_str(&input[last..]);
            buf
        }
        None => input.to_owned(),
    }
}

/// Truncate `input` to at most `max_chars` Unicode scalar values on a valid UTF-8 char boundary.
///
/// If `input` contains more than `max_chars` characters, the returned string contains the first
/// `max_chars - 1` characters followed by `'…'` (`U+2026`), or `""` when `max_chars == 0`.
/// If `input` already fits within `max_chars`, it is returned unchanged without `'…'`.
pub fn truncate_preview(input: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }

    let mut cut_idx = 0;
    for (count, (byte_idx, _)) in input.char_indices().enumerate() {
        if count == max_chars - 1 {
            cut_idx = byte_idx;
        } else if count == max_chars {
            let mut out = String::with_capacity(cut_idx + ELLIPSIS.len_utf8());
            out.push_str(&input[..cut_idx]);
            out.push(ELLIPSIS);
            return out;
        }
    }

    input.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_unix_time_24h_variants() {
        // 1970-01-01 00:00:00 UTC
        assert_eq!(format_unix_time(0, 0, false, true), "00:00");
        assert_eq!(format_unix_time(0, 0, true, true), "00:00:00");

        // 14:05:09 UTC
        let secs = 14 * 3600 + 5 * 60 + 9;
        assert_eq!(format_unix_time(secs, 0, false, true), "14:05");
        assert_eq!(format_unix_time(secs, 0, true, true), "14:05:09");

        // 23:59:59 UTC
        assert_eq!(format_unix_time(86_399, 0, true, true), "23:59:59");
    }

    #[test]
    fn test_format_unix_time_12h_variants() {
        // Midnight -> 12:00 AM
        assert_eq!(format_unix_time(0, 0, false, false), "12:00 AM");
        assert_eq!(format_unix_time(5, 0, true, false), "12:00:05 AM");

        // 01:09:03 -> 1:09 AM / 1:09:03 AM
        assert_eq!(format_unix_time(3600 + 9 * 60 + 3, 0, false, false), "1:09 AM");
        assert_eq!(format_unix_time(3600 + 9 * 60 + 3, 0, true, false), "1:09:03 AM");

        // 11:59:59 -> 11:59:59 AM
        assert_eq!(format_unix_time(12 * 3600 - 1, 0, true, false), "11:59:59 AM");

        // Noon -> 12:00 PM
        assert_eq!(format_unix_time(12 * 3600, 0, false, false), "12:00 PM");
        assert_eq!(format_unix_time(12 * 3600 + 42, 0, true, false), "12:00:42 PM");

        // 13:05:07 -> 1:05 PM / 1:05:07 PM
        assert_eq!(format_unix_time(13 * 3600 + 5 * 60 + 7, 0, false, false), "1:05 PM");
        assert_eq!(format_unix_time(13 * 3600 + 5 * 60 + 7, 0, true, false), "1:05:07 PM");

        // 23:59:59 -> 11:59:59 PM
        assert_eq!(format_unix_time(86_399, 0, true, false), "11:59:59 PM");
    }

    #[test]
    fn test_format_unix_time_timezone_offsets_and_half_hours() {
        // UTC+3 (Moscow)
        assert_eq!(format_unix_time(0, 3 * 3600, false, true), "03:00");
        // UTC+5:30 (IST)
        assert_eq!(format_unix_time(0, 5 * 3600 + 1800, false, true), "05:30");
        // UTC-5 (wraps back to previous day 19:00)
        assert_eq!(format_unix_time(0, -5 * 3600, false, true), "19:00");
        assert_eq!(format_unix_time(0, -5 * 3600, false, false), "7:00 PM");
        // UTC+14 crossing midnight forward
        assert_eq!(format_unix_time(12 * 3600, 14 * 3600, false, true), "02:00");
        // Multi-day epoch timestamp (2026-11-29 01:18:28 UTC = 1795915108)
        assert_eq!(format_unix_time(1_795_915_108, 0, true, true), "01:18:28");
        assert_eq!(format_unix_time(1_795_915_108, -3600, true, false), "12:18:28 AM");
    }

    #[test]
    fn test_format_unix_time_negative_and_extreme_timestamps() {
        // 1969-12-31 23:59:59 UTC
        assert_eq!(format_unix_time(-1, 0, true, true), "23:59:59");
        assert_eq!(format_unix_time(-86_400, 0, true, true), "00:00:00");
        assert_eq!(format_unix_time(-3_600, 3_600, true, true), "00:00:00");

        // Must never panic or overflow at i64/i32 limits
        let min_out = format_unix_time(i64::MIN, i32::MIN, true, true);
        assert_eq!(min_out.len(), 8);
        let max_out = format_unix_time(i64::MAX, i32::MAX, true, true);
        assert_eq!(max_out.len(), 8);
    }

    #[test]
    fn test_sanitize_zero_width_for_copy() {
        // Fast path: unchanged ASCII and Unicode without target zero-width chars
        assert_eq!(sanitize_zero_width_for_copy(""), "");
        assert_eq!(sanitize_zero_width_for_copy("Alice Bob 🚀"), "Alice Bob 🚀");

        // Strips all four target characters
        let dirty = "\u{FEFF}Al\u{200B}ic\u{200C}e \u{200D}Bo\u{200B}b\u{FEFF}";
        assert_eq!(sanitize_zero_width_for_copy(dirty), "Alice Bob");

        // String consisting solely of zero-width characters
        assert_eq!(
            sanitize_zero_width_for_copy("\u{200B}\u{200C}\u{200D}\u{FEFF}"),
            ""
        );

        // Preserves non-target invisible/whitespace characters (e.g. normal space, NBSP)
        assert_eq!(sanitize_zero_width_for_copy("a\u{00A0}\u{200B}b"), "a\u{00A0}b");

        // Realistic emoji ZWJ sequence where ZWJ is intentionally stripped for copy sanitization
        assert_eq!(sanitize_zero_width_for_copy("👩\u{200D}💻"), "👩💻");
    }

    #[test]
    fn test_truncate_preview() {
        // Empty and zero max_chars
        assert_eq!(truncate_preview("", 0), "");
        assert_eq!(truncate_preview("", 10), "");
        assert_eq!(truncate_preview("hello", 0), "");

        // Fits exactly or under limit -> no ellipsis
        assert_eq!(truncate_preview("hello", 5), "hello");
        assert_eq!(truncate_preview("hello", 6), "hello");
        assert_eq!(truncate_preview("a", 1), "a");

        // Truncates with ellipsis keeping total char count == max_chars
        assert_eq!(truncate_preview("hello!", 5), "hell…");
        assert_eq!(truncate_preview("hello", 1), "…");

        // Multibyte UTF-8 (Cyrillic, CJK, 4-byte emoji) char-boundary safety
        let text = "Привет 🌍 мир";
        let truncated = truncate_preview(text, 9);
        assert_eq!(truncated, "Привет 🌍…");
        assert_eq!(truncated.chars().count(), 9);

        let emojis = "😀😃😄😁";
        assert_eq!(truncate_preview(emojis, 4), "😀😃😄😁");
        assert_eq!(truncate_preview(emojis, 3), "😀😃…");
        assert_eq!(truncate_preview(emojis, 2), "😀…");
        assert_eq!(truncate_preview(emojis, 1), "…");

        // Multi-byte Cyrillic exact boundary
        assert_eq!(truncate_preview("абвгд", 4), "абв…");
    }
}

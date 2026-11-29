//! Fast `.plugin` metadata and security validator compatible with exteraGram / morowGram PySDK.

/// Zero-copy metadata extracted from a `.plugin` Python header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginMeta<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub min_sdk: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TripleQuote {
    Double,
    Single,
}

impl TripleQuote {
    #[inline]
    fn marker(self) -> &'static [u8; 3] {
        match self {
            TripleQuote::Double => b"\"\"\"",
            TripleQuote::Single => b"'''",
        }
    }
}

/// Parses `__id__`, `__name__`, `__version__`, and `__min_version__` from a Python `.plugin` header.
///
/// Scanning stops immediately once all four required metadata fields have been located.
/// Triple-quoted docstrings and `#` comments are skipped so example snippets do not shadow real headers.
pub fn parse_plugin_header(source: &str) -> Result<PluginMeta<'_>, &'static str> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    if source.trim().is_empty() {
        return Err("empty plugin source");
    }

    let mut id: Option<&str> = None;
    let mut name: Option<&str> = None;
    let mut version: Option<&str> = None;
    let mut min_sdk: Option<&str> = None;

    let mut triple_state: Option<TripleQuote> = None;

    for line in source.lines() {
        if triple_state.is_none() {
            if let Some((key, value)) = parse_header_assignment(line)? {
                match key {
                    "__id__" => {
                        if id.is_none() {
                            if value.is_empty() {
                                return Err("empty __id__");
                            }
                            id = Some(value);
                        }
                    }
                    "__name__" => {
                        if name.is_none() {
                            if value.is_empty() {
                                return Err("empty __name__");
                            }
                            name = Some(value);
                        }
                    }
                    "__version__" => {
                        if version.is_none() {
                            if value.is_empty() {
                                return Err("empty __version__");
                            }
                            version = Some(value);
                        }
                    }
                    "__min_version__" => {
                        if min_sdk.is_none() {
                            if value.is_empty() {
                                return Err("empty __min_version__");
                            }
                            min_sdk = Some(value);
                        }
                    }
                    _ => {}
                }

                if id.is_some() && name.is_some() && version.is_some() && min_sdk.is_some() {
                    break;
                }
            }
        }

        advance_triple_quote_state(line.as_bytes(), &mut triple_state);
    }

    Ok(PluginMeta {
        id: id.ok_or("missing __id__")?,
        name: name.ok_or("missing __name__")?,
        version: version.ok_or("missing __version__")?,
        min_sdk: min_sdk.ok_or("missing __min_version__")?,
    })
}

/// Scans Python plugin source for risky patterns (`os.system`, `subprocess`, `eval(`, `exec(`)
/// and returns deduplicated warning identifiers for UI warning badges.
pub fn scan_dangerous_imports(source: &str) -> Vec<&'static str> {
    const PAT_OS_SYSTEM: usize = 0;
    const PAT_SUBPROCESS: usize = 1;
    const PAT_EVAL: usize = 2;
    const PAT_EXEC: usize = 3;

    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut seen = [false; 4];
    let mut findings = Vec::with_capacity(4);

    let mut i = 0;
    let mut in_single_quote: Option<u8> = None;
    let mut in_triple_quote: Option<TripleQuote> = None;
    let mut in_comment = false;

    while i < len {
        let b = bytes[i];

        if in_comment {
            if b == b'\n' {
                in_comment = false;
            }
            i += 1;
            continue;
        }

        if let Some(tq) = in_triple_quote {
            if b == b'\\' {
                i += if i + 1 < len { 2 } else { 1 };
                continue;
            }
            if i + 3 <= len && &bytes[i..i + 3] == tq.marker() {
                in_triple_quote = None;
                i += 3;
                continue;
            }
        } else if let Some(quote) = in_single_quote {
            if b == b'\\' {
                i += if i + 1 < len { 2 } else { 1 };
                continue;
            }
            if b == quote || b == b'\n' {
                in_single_quote = None;
                i += 1;
                continue;
            }
        } else {
            if b == b'#' {
                in_comment = true;
                i += 1;
                continue;
            }
            if i + 3 <= len && &bytes[i..i + 3] == b"\"\"\"" {
                in_triple_quote = Some(TripleQuote::Double);
                i += 3;
                continue;
            }
            if i + 3 <= len && &bytes[i..i + 3] == b"'''" {
                in_triple_quote = Some(TripleQuote::Single);
                i += 3;
                continue;
            }
            if b == b'"' || b == b'\'' {
                in_single_quote = Some(b);
                i += 1;
                continue;
            }
        }

        if !seen[PAT_OS_SYSTEM] && matches_os_system(bytes, i) {
            seen[PAT_OS_SYSTEM] = true;
            findings.push("os.system");
        } else if !seen[PAT_SUBPROCESS] && matches_subprocess(bytes, i) {
            seen[PAT_SUBPROCESS] = true;
            findings.push("subprocess");
        } else if !seen[PAT_EVAL] && matches_call(bytes, i, b"eval") {
            seen[PAT_EVAL] = true;
            findings.push("eval(");
        } else if !seen[PAT_EXEC] && matches_call(bytes, i, b"exec") {
            seen[PAT_EXEC] = true;
            findings.push("exec(");
        }

        if findings.len() == 4 {
            break;
        }

        i += 1;
    }

    findings
}

#[inline]
fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[inline]
fn has_prefix_boundary(bytes: &[u8], idx: usize, allow_dot: bool) -> bool {
    if idx == 0 {
        return true;
    }
    let prev = bytes[idx - 1];
    !is_ident_byte(prev) && (allow_dot || prev != b'.')
}

#[inline]
fn matches_os_system(bytes: &[u8], idx: usize) -> bool {
    const PAT: &[u8] = b"os.system";
    if idx + PAT.len() > bytes.len() || &bytes[idx..idx + PAT.len()] != PAT {
        return false;
    }
    if !has_prefix_boundary(bytes, idx, false) {
        return false;
    }
    idx + PAT.len() == bytes.len() || !is_ident_byte(bytes[idx + PAT.len()])
}

#[inline]
fn matches_subprocess(bytes: &[u8], idx: usize) -> bool {
    const PAT: &[u8] = b"subprocess";
    if idx + PAT.len() > bytes.len() || &bytes[idx..idx + PAT.len()] != PAT {
        return false;
    }
    if !has_prefix_boundary(bytes, idx, false) {
        return false;
    }
    idx + PAT.len() == bytes.len() || !is_ident_byte(bytes[idx + PAT.len()])
}

#[inline]
fn matches_call(bytes: &[u8], idx: usize, name: &[u8]) -> bool {
    if idx + name.len() >= bytes.len() || &bytes[idx..idx + name.len()] != name {
        return false;
    }
    if !has_prefix_boundary(bytes, idx, true) {
        return false;
    }
    let mut j = idx + name.len();
    while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
        j += 1;
    }
    j < bytes.len() && bytes[j] == b'('
}

fn parse_header_assignment(line: &str) -> Result<Option<(&'static str, &str)>, &'static str> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    if trimmed.is_empty() || trimmed.starts_with('#') || !trimmed.starts_with("__") {
        return Ok(None);
    }

    let key = if trimmed.starts_with("__id__") {
        "__id__"
    } else if trimmed.starts_with("__name__") {
        "__name__"
    } else if trimmed.starts_with("__version__") {
        "__version__"
    } else if trimmed.starts_with("__min_version__") {
        "__min_version__"
    } else {
        return Ok(None);
    };

    let mut rest = trimmed[key.len()..].trim_start_matches([' ', '\t']);

    // Allow optional Python type annotation such as `__id__: str = "..."`
    if let Some(after_colon) = rest.strip_prefix(':') {
        let Some(eq_idx) = after_colon.find('=') else {
            return Ok(None);
        };
        rest = &after_colon[eq_idx..];
    }

    let Some(after_eq) = rest.strip_prefix('=') else {
        return Ok(None);
    };
    let mut val = after_eq.trim_start_matches([' ', '\t']);

    // Support optional `r` / `u` string prefixes (e.g. `r"1.0.0"`).
    if let Some(first) = val.as_bytes().first().copied() {
        if matches!(first, b'r' | b'R' | b'u' | b'U')
            && matches!(val.as_bytes().get(1), Some(b'"' | b'\''))
        {
            val = &val[1..];
        }
    }

    let (inner, trailing) = if let Some(after_open) = val.strip_prefix("\"\"\"") {
        extract_single_line_triple(after_open, "\"\"\"")?
    } else if let Some(after_open) = val.strip_prefix("'''") {
        extract_single_line_triple(after_open, "'''")?
    } else if let Some(after_open) = val.strip_prefix('"') {
        extract_quoted_value(after_open, b'"')?
    } else if let Some(after_open) = val.strip_prefix('\'') {
        extract_quoted_value(after_open, b'\'')?
    } else {
        return Err("header value must be a string literal");
    };

    let trailing = trailing.trim_start_matches([' ', '\t']);
    if !trailing.is_empty() && !trailing.starts_with('#') {
        return Err("unexpected trailing tokens in header");
    }

    Ok(Some((key, inner)))
}

fn extract_quoted_value(input: &str, quote: u8) -> Result<(&str, &str), &'static str> {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += if i + 1 < bytes.len() { 2 } else { 1 };
            continue;
        }
        if bytes[i] == quote {
            return Ok((&input[..i], &input[i + 1..]));
        }
        i += 1;
    }
    Err("unterminated header string literal")
}

fn extract_single_line_triple<'a>(
    input: &'a str,
    delimiter: &str,
) -> Result<(&'a str, &'a str), &'static str> {
    let bytes = input.as_bytes();
    let delim = delimiter.as_bytes();
    let mut i = 0;
    while i + 3 <= bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if &bytes[i..i + 3] == delim {
            return Ok((&input[..i], &input[i + 3..]));
        }
        i += 1;
    }
    Err("unterminated header string literal")
}

fn advance_triple_quote_state(bytes: &[u8], state: &mut Option<TripleQuote>) {
    let mut i = 0;
    let mut single_quote: Option<u8> = None;

    while i < bytes.len() {
        let b = bytes[i];

        if let Some(tq) = *state {
            if b == b'\\' {
                i += if i + 1 < bytes.len() { 2 } else { 1 };
                continue;
            }
            if i + 3 <= bytes.len() && &bytes[i..i + 3] == tq.marker() {
                *state = None;
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }

        if let Some(q) = single_quote {
            if b == b'\\' {
                i += if i + 1 < bytes.len() { 2 } else { 1 };
                continue;
            }
            if b == q {
                single_quote = None;
            }
            i += 1;
            continue;
        }

        if b == b'#' {
            break;
        }
        if i + 3 <= bytes.len() && &bytes[i..i + 3] == b"\"\"\"" {
            *state = Some(TripleQuote::Double);
            i += 3;
            continue;
        }
        if i + 3 <= bytes.len() && &bytes[i..i + 3] == b"'''" {
            *state = Some(TripleQuote::Single);
            i += 3;
            continue;
        }
        if b == b'"' || b == b'\'' {
            single_quote = Some(b);
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_valid_exteragram_header() {
        let src = r#"
# -*- coding: utf-8 -*-
__id__ = "better_forward"
__name__ = "Better Forward"
__version__ = "1.4.2"
__min_version__ = "11.12.0"
__author__ = "morow"

from base_plugin import BasePlugin
"#;

        let meta = parse_plugin_header(src).expect("should parse valid header");
        assert_eq!(
            meta,
            PluginMeta {
                id: "better_forward",
                name: "Better Forward",
                version: "1.4.2",
                min_sdk: "11.12.0",
            }
        );
    }

    #[test]
    fn test_parse_single_quotes_bom_crlf_and_comments() {
        let src = "\u{FEFF}# Header\r\n\
                   __id__: str = 'my_plugin'  # plugin id\r\n\
                   __name__ = u'My Plugin'\r\n\
                   __version__ = r\"2.0.1\" # release\r\n\
                   __min_version__ = '11.9.0'\r\n";

        let meta = parse_plugin_header(src).expect("should parse BOM, CRLF, and single quotes");
        assert_eq!(meta.id, "my_plugin");
        assert_eq!(meta.name, "My Plugin");
        assert_eq!(meta.version, "2.0.1");
        assert_eq!(meta.min_sdk, "11.9.0");
    }

    #[test]
    fn test_parse_ignores_triple_quoted_docstrings_and_comments() {
        let src = r#"
"""
Example usage:
__id__ = "fake_id"
__name__ = "Fake Name"
__version__ = "0.0.0"
__min_version__ = "0.0.0"
"""
# __id__ = "commented_id"
__id__ = "real_id"
__description__ = """
__version__ = "9.9.9"
"""
__name__ = "Real Plugin"
__version__ = "1.0.0"
__min_version__ = "11.12.0"
"#;

        let meta = parse_plugin_header(src).expect("should skip docstrings and comments");
        assert_eq!(meta.id, "real_id");
        assert_eq!(meta.name, "Real Plugin");
        assert_eq!(meta.version, "1.0.0");
        assert_eq!(meta.min_sdk, "11.12.0");
    }

    #[test]
    fn test_parse_single_line_triple_quotes_and_escaped_quotes() {
        let src = r#"
__id__ = """triple_id"""
__name__ = "Plugin \"Pro\""
__version__ = "0.5.0"
__min_version__ = "11.10.0"
"#;
        let meta = parse_plugin_header(src).expect("should support single-line triple and escaped quotes");
        assert_eq!(meta.id, "triple_id");
        assert_eq!(meta.name, r#"Plugin \"Pro\""#);
        assert_eq!(meta.version, "0.5.0");
        assert_eq!(meta.min_sdk, "11.10.0");
    }

    #[test]
    fn test_parse_missing_or_invalid_fields() {
        assert_eq!(parse_plugin_header(""), Err("empty plugin source"));
        assert_eq!(parse_plugin_header("   \n\t "), Err("empty plugin source"));

        let missing_id = r#"
__name__ = "Test"
__version__ = "1.0"
__min_version__ = "11.0"
"#;
        assert_eq!(parse_plugin_header(missing_id), Err("missing __id__"));

        let missing_name = r#"
__id__ = "test"
__version__ = "1.0"
__min_version__ = "11.0"
"#;
        assert_eq!(parse_plugin_header(missing_name), Err("missing __name__"));

        let missing_version = r#"
__id__ = "test"
__name__ = "Test"
__min_version__ = "11.0"
"#;
        assert_eq!(
            parse_plugin_header(missing_version),
            Err("missing __version__")
        );

        let missing_min = r#"
__id__ = "test"
__name__ = "Test"
__version__ = "1.0"
"#;
        assert_eq!(
            parse_plugin_header(missing_min),
            Err("missing __min_version__")
        );

        let empty_id = r#"
__id__ = ""
__name__ = "Test"
__version__ = "1.0"
__min_version__ = "11.0"
"#;
        assert_eq!(parse_plugin_header(empty_id), Err("empty __id__"));

        let non_string = r#"
__id__ = 123
__name__ = "Test"
__version__ = "1.0"
__min_version__ = "11.0"
"#;
        assert_eq!(
            parse_plugin_header(non_string),
            Err("header value must be a string literal")
        );

        let unterminated = "__id__ = \"abc\n__name__ = \"Test\"";
        assert_eq!(
            parse_plugin_header(unterminated),
            Err("unterminated header string literal")
        );

        let trailing_code = r#"
__id__ = "abc" + "def"
__name__ = "Test"
__version__ = "1.0"
__min_version__ = "11.0"
"#;
        assert_eq!(
            parse_plugin_header(trailing_code),
            Err("unexpected trailing tokens in header")
        );
    }

    #[test]
    fn test_scan_dangerous_imports_detects_all_risky_patterns_deduplicated() {
        let src = r#"
import os
import subprocess
from subprocess import Popen

def run(cmd, code):
    os.system(cmd)
    os.system("echo twice")
    subprocess.run(["ls", "-la"])
    eval(code)
    exec ("print(1)")
"#;
        let warnings = scan_dangerous_imports(src);
        assert_eq!(warnings, vec!["subprocess", "os.system", "eval(", "exec("]);
    }

    #[test]
    fn test_scan_dangerous_imports_avoids_comments_and_partial_identifiers() {
        let safe_src = r#"
# Do not use os.system, subprocess, eval(, or exec( here!
__id__ = "safe_plugin"
__name__ = "Safe Plugin"
__version__ = "1.0.0"
__min_version__ = "11.12.0"

def medieval(value):
    subprocess_mock = value
    my_os.system_check = True
    return execute(subprocess_mock)
"#;
        assert!(scan_dangerous_imports(safe_src).is_empty());
    }

    #[test]
    fn test_scan_dangerous_imports_handles_strings_with_hashes_and_escaped_quotes() {
        let src = r#"
note = "hash # inside string \" still active"
eval("os.system('id')")
"#;
        let warnings = scan_dangerous_imports(src);
        assert_eq!(warnings, vec!["eval(", "os.system"]);
    }
}

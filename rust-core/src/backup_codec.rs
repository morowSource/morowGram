//! Pure-std backup envelope and FNV-1a / CRC-32 integrity codec for `morowGram`
//! configuration backups (`MorowBackupManager`).

/// Magic identifier required in all v2 backup envelopes.
pub const BACKUP_ENVELOPE_MAGIC: &str = "MOROW_BAK_V2";

const CRC32_POLY_REFLECTED: u32 = 0xEDB8_8320;
const FNV1A_64_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01B3;
const FNV1A_32_OFFSET_BASIS: u32 = 0x811C_9DC5;
const FNV1A_32_PRIME: u32 = 0x0100_0193;
const MAX_JSON_SKIP_DEPTH: usize = 64;

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ CRC32_POLY_REFLECTED
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = build_crc32_table();

/// Compute standard IEEE 802.3 CRC-32 checksum over `data`.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        let idx = ((crc ^ (byte as u32)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    !crc
}

/// Compute 64-bit FNV-1a hash over `data`.
pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in data {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

/// Compute 32-bit FNV-1a hash over `data`.
pub fn fnv1a_32(data: &[u8]) -> u32 {
    let mut hash = FNV1A_32_OFFSET_BASIS;
    for &byte in data {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(FNV1A_32_PRIME);
    }
    hash
}

/// Encode `payload_json` and `app_version` into a deterministic JSON backup
/// envelope containing `magic`, `version`, `crc32` (8-digit lowercase hex),
/// `length` (payload UTF-8 byte length), and safely escaped `payload`.
pub fn encode_backup_envelope(payload_json: &str, app_version: &str) -> String {
    let checksum = crc32(payload_json.as_bytes());
    let byte_len = payload_json.len();

    // Pre-size buffer: fixed keys + ~20% overhead for escaping.
    let mut out = String::with_capacity(96 + app_version.len() + byte_len + byte_len / 5);
    out.push_str(r#"{"magic":""#);
    out.push_str(BACKUP_ENVELOPE_MAGIC);
    out.push_str(r#"","version":""#);
    push_json_escaped(&mut out, app_version);
    out.push_str(r#"","crc32":""#);
    push_hex_u32_lower(&mut out, checksum);
    out.push_str(r#"","length":"#);
    push_usize_decimal(&mut out, byte_len);
    out.push_str(r#","payload":""#);
    push_json_escaped(&mut out, payload_json);
    out.push_str(r#""}"#);
    out
}

/// Parse and verify a backup JSON envelope, validating `magic`, payload byte
/// `length`, and `crc32` checksum. Returns the unescaped payload string on success.
pub fn verify_backup_envelope(envelope_json: &str) -> Result<String, &'static str> {
    let mut parser = JsonParser::new(envelope_json.as_bytes());
    parser.skip_ws();
    parser.expect_byte(b'{', "envelope must be a json object")?;
    parser.skip_ws();

    let mut magic: Option<String> = None;
    let mut version_seen = false;
    let mut crc32_str: Option<String> = None;
    let mut length: Option<usize> = None;
    let mut payload: Option<String> = None;

    if parser.peek() == Some(b'}') {
        parser.pos += 1;
    } else {
        loop {
            parser.skip_ws();
            let key = parser.parse_string()?;
            parser.skip_ws();
            parser.expect_byte(b':', "expected ':' after object key")?;
            parser.skip_ws();

            match key.as_str() {
                "magic" => {
                    if magic.is_some() {
                        return Err("duplicate magic field");
                    }
                    magic = Some(parser.parse_string()?);
                }
                "version" => {
                    if version_seen {
                        return Err("duplicate version field");
                    }
                    let _ = parser.parse_string()?;
                    version_seen = true;
                }
                "crc32" => {
                    if crc32_str.is_some() {
                        return Err("duplicate crc32 field");
                    }
                    crc32_str = Some(parser.parse_string()?);
                }
                "length" => {
                    if length.is_some() {
                        return Err("duplicate length field");
                    }
                    length = Some(parser.parse_usize()?);
                }
                "payload" => {
                    if payload.is_some() {
                        return Err("duplicate payload field");
                    }
                    payload = Some(parser.parse_string()?);
                }
                _ => {
                    parser.skip_value(0)?;
                }
            }

            parser.skip_ws();
            match parser.next_byte() {
                Some(b',') => continue,
                Some(b'}') => break,
                _ => return Err("expected ',' or '}' in object"),
            }
        }
    }

    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err("trailing characters after json envelope");
    }

    let magic = magic.ok_or("missing magic field")?;
    if magic != BACKUP_ENVELOPE_MAGIC {
        return Err("invalid magic");
    }

    let expected_crc_hex = crc32_str.ok_or("missing crc32 field")?;
    let expected_crc = parse_crc32_hex(&expected_crc_hex)?;

    let expected_len = length.ok_or("missing length field")?;
    let payload = payload.ok_or("missing payload field")?;

    if payload.len() != expected_len {
        return Err("payload length mismatch");
    }

    let actual_crc = crc32(payload.as_bytes());
    if actual_crc != expected_crc {
        return Err("payload crc32 mismatch");
    }

    Ok(payload)
}

fn push_json_escaped(out: &mut String, input: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut chunk_start = 0usize;

    for (idx, ch) in input.char_indices() {
        let escaped: Option<&str> = match ch {
            '"' => Some(r#"\""#),
            '\\' => Some(r#"\\"#),
            '\x08' => Some(r#"\b"#),
            '\x0C' => Some(r#"\f"#),
            '\n' => Some(r#"\n"#),
            '\r' => Some(r#"\r"#),
            '\t' => Some(r#"\t"#),
            c if (c as u32) < 0x20 => {
                out.push_str(&input[chunk_start..idx]);
                let code = c as u8;
                out.push_str(r#"\u00"#);
                out.push(HEX[(code >> 4) as usize] as char);
                out.push(HEX[(code & 0x0F) as usize] as char);
                chunk_start = idx + ch.len_utf8();
                continue;
            }
            _ => None,
        };

        if let Some(esc) = escaped {
            out.push_str(&input[chunk_start..idx]);
            out.push_str(esc);
            chunk_start = idx + ch.len_utf8();
        }
    }

    out.push_str(&input[chunk_start..]);
}

fn push_hex_u32_lower(out: &mut String, val: u32) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut shift = 28;
    loop {
        let nibble = ((val >> shift) & 0x0F) as usize;
        out.push(HEX[nibble] as char);
        if shift == 0 {
            break;
        }
        shift -= 4;
    }
}

fn push_usize_decimal(out: &mut String, mut val: usize) {
    if val == 0 {
        out.push('0');
        return;
    }
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    while val > 0 {
        idx -= 1;
        buf[idx] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    // SAFETY-free conversion: all bytes in buf[idx..] are ASCII '0'..='9'.
    if let Ok(s) = std::str::from_utf8(&buf[idx..]) {
        out.push_str(s);
    }
}

fn parse_crc32_hex(s: &str) -> Result<u32, &'static str> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid crc32 format");
    }
    u32::from_str_radix(s, 16).map_err(|_| "invalid crc32 format")
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn expect_byte(&mut self, expected: u8, err: &'static str) -> Result<(), &'static str> {
        match self.next_byte() {
            Some(b) if b == expected => Ok(()),
            _ => Err(err),
        }
    }

    fn expect_bytes(&mut self, expected: &[u8], err: &'static str) -> Result<(), &'static str> {
        let end = self.pos.checked_add(expected.len()).ok_or(err)?;
        if self.bytes.get(self.pos..end) == Some(expected) {
            self.pos = end;
            Ok(())
        } else {
            Err(err)
        }
    }

    fn parse_string(&mut self) -> Result<String, &'static str> {
        self.expect_byte(b'"', "expected string")?;
        let mut out = String::new();
        let mut chunk_start = self.pos;

        while let Some(b) = self.peek() {
            if b == b'"' {
                let slice = std::str::from_utf8(&self.bytes[chunk_start..self.pos])
                    .map_err(|_| "invalid utf-8 in string")?;
                out.push_str(slice);
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                let slice = std::str::from_utf8(&self.bytes[chunk_start..self.pos])
                    .map_err(|_| "invalid utf-8 in string")?;
                out.push_str(slice);
                self.pos += 1;
                let esc = self.next_byte().ok_or("unterminated escape sequence")?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0C'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            self.expect_bytes(br"\u", "unpaired high unicode surrogate")?;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("invalid low unicode surrogate");
                            }
                            let combined =
                                0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            let ch = char::from_u32(combined)
                                .ok_or("invalid unicode surrogate pair")?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err("unpaired low unicode surrogate");
                        } else {
                            let ch = char::from_u32(code as u32).ok_or("invalid unicode escape")?;
                            out.push(ch);
                        }
                    }
                    _ => return Err("invalid escape sequence"),
                }
                chunk_start = self.pos;
                continue;
            }
            if b < 0x20 {
                return Err("unescaped control character in string");
            }
            self.pos += 1;
        }

        Err("unterminated string")
    }

    fn parse_hex4(&mut self) -> Result<u16, &'static str> {
        let mut val = 0u16;
        for _ in 0..4 {
            let b = self.next_byte().ok_or("incomplete unicode escape")?;
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => return Err("invalid hex digit in unicode escape"),
            };
            val = (val << 4) | (digit as u16);
        }
        Ok(val)
    }

    fn parse_usize(&mut self) -> Result<usize, &'static str> {
        let first = self.next_byte().ok_or("expected length integer")?;
        let mut val: usize = match first {
            b'0' => {
                if matches!(self.peek(), Some(b'0'..=b'9' | b'.' | b'e' | b'E')) {
                    return Err("invalid length integer");
                }
                return Ok(0);
            }
            b'1'..=b'9' => (first - b'0') as usize,
            _ => return Err("invalid length integer"),
        };

        while let Some(b) = self.peek() {
            match b {
                b'0'..=b'9' => {
                    self.pos += 1;
                    val = val
                        .checked_mul(10)
                        .and_then(|v| v.checked_add((b - b'0') as usize))
                        .ok_or("length integer overflow")?;
                }
                b'.' | b'e' | b'E' => return Err("length must be an integer"),
                _ => break,
            }
        }
        Ok(val)
    }

    fn skip_value(&mut self, depth: usize) -> Result<(), &'static str> {
        if depth > MAX_JSON_SKIP_DEPTH {
            return Err("json nesting too deep");
        }
        self.skip_ws();
        match self.peek().ok_or("unexpected end of json")? {
            b'"' => {
                let _ = self.parse_string()?;
                Ok(())
            }
            b'{' => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_ws();
                    let _ = self.parse_string()?;
                    self.skip_ws();
                    self.expect_byte(b':', "expected ':' in nested object")?;
                    self.skip_value(depth + 1)?;
                    self.skip_ws();
                    match self.next_byte() {
                        Some(b',') => continue,
                        Some(b'}') => return Ok(()),
                        _ => return Err("expected ',' or '}' in nested object"),
                    }
                }
            }
            b'[' => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(());
                }
                loop {
                    self.skip_value(depth + 1)?;
                    self.skip_ws();
                    match self.next_byte() {
                        Some(b',') => continue,
                        Some(b']') => return Ok(()),
                        _ => return Err("expected ',' or ']' in nested array"),
                    }
                }
            }
            b't' => self.expect_bytes(b"true", "invalid literal"),
            b'f' => self.expect_bytes(b"false", "invalid literal"),
            b'n' => self.expect_bytes(b"null", "invalid literal"),
            b'-' | b'0'..=b'9' => self.skip_number(),
            _ => Err("unexpected json token"),
        }
    }

    fn skip_number(&mut self) -> Result<(), &'static str> {
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.next_byte() {
            Some(b'0') => {}
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err("invalid json number"),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("invalid json fraction");
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("invalid json exponent");
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc32_known_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn test_fnv1a_known_vectors() {
        assert_eq!(fnv1a_64(b""), 0xCBF2_9CE4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xAF63_DC4C_8601_EC8C);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_F739_67E8);

        assert_eq!(fnv1a_32(b""), 0x811C_9DC5);
        assert_eq!(fnv1a_32(b"a"), 0xE40C_292C);
        assert_eq!(fnv1a_32(b"foobar"), 0xBF9C_F968);
    }

    #[test]
    fn test_encode_deterministic_and_structure() {
        let payload = r#"{"theme":"amoled","fontSize":14}"#;
        let e1 = encode_backup_envelope(payload, "1.2.3");
        let e2 = encode_backup_envelope(payload, "1.2.3");
        assert_eq!(e1, e2);

        let expected_crc = format!("{:08x}", crc32(payload.as_bytes()));
        let expected = format!(
            r#"{{"magic":"MOROW_BAK_V2","version":"1.2.3","crc32":"{}","length":{},"payload":"{}"}}"#,
            expected_crc,
            payload.len(),
            r#"{\"theme\":\"amoled\",\"fontSize\":14}"#
        );
        assert_eq!(e1, expected);
    }

    #[test]
    fn test_round_trip_empty_payload() {
        let env = encode_backup_envelope("", "0.0.1");
        assert!(env.contains(r#""crc32":"00000000""#));
        assert!(env.contains(r#""length":0"#));
        let verified = verify_backup_envelope(&env).expect("empty payload should verify");
        assert_eq!(verified, "");
    }

    #[test]
    fn test_round_trip_escapes_control_chars_and_unicode() {
        let tricky_payload = concat!(
            "{\"msg\":\"hello \\ \"world\" / \n\r\t\x08\x0C\x00\x1F\",",
            "\"emoji\":\"🚀🔥\",\"cyrillic\":\"Привет\",\"fake\":\"\\\"magic\\\":\\\"BAD\\\"\"}"
        );
        let tricky_version = "2.0.0-\"beta\"\\dev\n";

        let env = encode_backup_envelope(tricky_payload, tricky_version);
        let recovered = verify_backup_envelope(&env).expect("tricky payload should verify");
        assert_eq!(recovered, tricky_payload);
    }

    #[test]
    fn test_verify_reordered_whitespace_uppercase_crc_and_extra_fields() {
        let payload = r#"{"a":1,"b":"ok"}"#;
        let crc_upper = format!("{:08X}", crc32(payload.as_bytes()));
        let env = format!(
            " \n\t{{\n  \"extra\": [1, true, null, {{\"nested\": \"x\"}}],\n  \"payload\": \"{{\\\"a\\\":1,\\\"b\\\":\\\"ok\\\"}}\",\n  \"length\": {},\n  \"crc32\": \"{}\",\n  \"magic\": \"MOROW_BAK_V2\"\n}} \r\n",
            payload.len(),
            crc_upper
        );
        let recovered = verify_backup_envelope(&env).expect("reordered envelope should verify");
        assert_eq!(recovered, payload);
    }

    #[test]
    fn test_verify_unicode_surrogate_pair_in_payload() {
        // \uD83D\uDE80 == 🚀 (4 UTF-8 bytes)
        let rocket = "🚀";
        let crc_hex = format!("{:08x}", crc32(rocket.as_bytes()));
        let env = format!(
            r#"{{"magic":"MOROW_BAK_V2","crc32":"{}","length":{},"payload":"\uD83D\uDE80"}}"#,
            crc_hex,
            rocket.len()
        );
        let recovered = verify_backup_envelope(&env).expect("surrogate pair should verify");
        assert_eq!(recovered, rocket);
    }

    #[test]
    fn test_reject_invalid_magic() {
        let env = encode_backup_envelope(r#"{"k":1}"#, "1.0.0")
            .replace("MOROW_BAK_V2", "MOROW_BAK_V1");
        let err = verify_backup_envelope(&env).unwrap_err();
        assert_eq!(err, "invalid magic");
    }

    #[test]
    fn test_reject_crc32_mismatch() {
        let payload = r#"{"k":1}"#;
        let env = encode_backup_envelope(payload, "1.0.0");
        // Flip a character in the payload without updating crc32 (same byte length).
        let tampered = env.replace(r#"\"k\":1"#, r#"\"k\":2"#);
        let err = verify_backup_envelope(&tampered).unwrap_err();
        assert_eq!(err, "payload crc32 mismatch");
    }

    #[test]
    fn test_reject_length_mismatch() {
        let payload = r#"{"k":1}"#;
        let env = encode_backup_envelope(payload, "1.0.0")
            .replace(r#""length":7"#, r#""length":8"#);
        let err = verify_backup_envelope(&env).unwrap_err();
        assert_eq!(err, "payload length mismatch");
    }

    #[test]
    fn test_reject_malformed_crc_and_missing_fields() {
        let base = r#"{"magic":"MOROW_BAK_V2","crc32":"+0000001","length":2,"payload":"{}"}"#;
        assert_eq!(verify_backup_envelope(base).unwrap_err(), "invalid crc32 format");

        let short_crc = r#"{"magic":"MOROW_BAK_V2","crc32":"0001","length":2,"payload":"{}"}"#;
        assert_eq!(verify_backup_envelope(short_crc).unwrap_err(), "invalid crc32 format");

        let missing_magic = r#"{"crc32":"00000000","length":0,"payload":""}"#;
        assert_eq!(verify_backup_envelope(missing_magic).unwrap_err(), "missing magic field");

        let missing_payload = r#"{"magic":"MOROW_BAK_V2","crc32":"00000000","length":0}"#;
        assert_eq!(verify_backup_envelope(missing_payload).unwrap_err(), "missing payload field");

        let missing_length = r#"{"magic":"MOROW_BAK_V2","crc32":"00000000","payload":""}"#;
        assert_eq!(verify_backup_envelope(missing_length).unwrap_err(), "missing length field");
    }

    #[test]
    fn test_reject_duplicate_keys_trailing_data_and_bad_escapes() {
        let dup_magic = r#"{"magic":"MOROW_BAK_V2","magic":"MOROW_BAK_V2","crc32":"00000000","length":0,"payload":""}"#;
        assert_eq!(verify_backup_envelope(dup_magic).unwrap_err(), "duplicate magic field");

        let trailing = format!("{} garbage", encode_backup_envelope("{}", "1.0"));
        assert_eq!(
            verify_backup_envelope(&trailing).unwrap_err(),
            "trailing characters after json envelope"
        );

        let unescaped_ctrl = "{\"magic\":\"MOROW_BAK_V2\",\"crc32\":\"00000000\",\"length\":1,\"payload\":\"\n\"}";
        assert_eq!(
            verify_backup_envelope(unescaped_ctrl).unwrap_err(),
            "unescaped control character in string"
        );

        let bad_surrogate = r#"{"magic":"MOROW_BAK_V2","crc32":"00000000","length":0,"payload":"\uD83D"}"#;
        assert_eq!(
            verify_backup_envelope(bad_surrogate).unwrap_err(),
            "unpaired high unicode surrogate"
        );
    }

    #[test]
    fn test_reject_deeply_nested_extra_field() {
        let mut deep = String::from(r#"{"magic":"MOROW_BAK_V2","crc32":"00000000","length":0,"payload":"","x":"#);
        for _ in 0..70 {
            deep.push('[');
        }
        deep.push('1');
        for _ in 0..70 {
            deep.push(']');
        }
        deep.push('}');
        assert_eq!(verify_backup_envelope(&deep).unwrap_err(), "json nesting too deep");
    }
}

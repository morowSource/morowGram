//! Fast compact binary buffer/mmap cache for Telegram dialog items (cold-start boost).
//!
//! Pure `std` implementation with IEEE 802.3 CRC-32 integrity verification,
//! little-endian fixed-width numeric fields, and ULEB128 varint title lengths.

use std::convert::TryFrom;

/// 8-byte magic header identifying a serialized morowGram dialog cache buffer.
pub const DIALOG_CACHE_MAGIC: [u8; 8] = *b"MROW_DLG";

/// Current binary cache format version.
pub const DIALOG_CACHE_VERSION: u16 = 1;

/// Flag bit indicating a pinned dialog (`flags & DIALOG_FLAG_PINNED != 0`).
pub const DIALOG_FLAG_PINNED: u32 = 1 << 0;

/// Flag bit indicating a muted dialog.
pub const DIALOG_FLAG_MUTED: u32 = 1 << 1;

/// Flag bit indicating a dialog manually marked as unread.
pub const DIALOG_FLAG_UNREAD_MARK: u32 = 1 << 2;

/// Flag bit indicating an archived dialog.
pub const DIALOG_FLAG_ARCHIVED: u32 = 1 << 3;

const HEADER_LEN: usize = 8 + 2 + 2 + 4; // magic (8) + version (2) + header_flags (2) + count (4)
const CRC_LEN: usize = 4;
const MIN_RECORD_LEN: usize = 8 + 4 + 4 + 4 + 4 + 1; // numeric fields (24) + min 1-byte varint title_len
const CRC32_POLY_REFLECTED: u32 = 0xEDB8_8320;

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
#[inline]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        let idx = ((crc ^ (byte as u32)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    !crc
}

/// Compact cached representation of a single dialog row for cold-start rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedDialog {
    pub id: i64,
    pub unread_count: i32,
    pub date: i32,
    pub top_message_id: i32,
    pub title: String,
    pub flags: u32,
}

impl CachedDialog {
    /// Returns `true` when [`DIALOG_FLAG_PINNED`] is set in `self.flags`.
    #[inline]
    pub fn is_pinned(&self) -> bool {
        (self.flags & DIALOG_FLAG_PINNED) != 0
    }
}

/// Decoded header metadata from a serialized dialog cache buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogCacheHeader {
    pub version: u16,
    pub header_flags: u16,
    pub count: u32,
    pub crc32: u32,
}

/// Serialize `dialogs` into a compact binary buffer framed with `MROW_DLG` magic
/// and a trailing IEEE 802.3 CRC-32 checksum.
///
/// Layout:
/// - `[0..8]`: `MROW_DLG` magic bytes
/// - `[8..10]`: format version (`u16` LE, currently `1`)
/// - `[10..12]`: reserved header flags (`u16` LE, currently `0`)
/// - `[12..16]`: dialog count (`u32` LE)
/// - `[16..N-4]`: `count` packed dialog records (`id`, `unread_count`, `date`,
///   `top_message_id`, `flags` in LE + ULEB128 `title_len` + UTF-8 `title`)
/// - `[N-4..N]`: CRC-32 (`u32` LE) over `[0..N-4]`
pub fn serialize_dialogs(dialogs: &[CachedDialog]) -> Vec<u8> {
    let count = u32::try_from(dialogs.len()).expect("dialog count exceeds u32::MAX");
    let estimated_payload: usize = dialogs
        .iter()
        .fold(0usize, |acc, d| acc.saturating_add(MIN_RECORD_LEN + d.title.len()));
    let mut buf = Vec::with_capacity(
        HEADER_LEN
            .saturating_add(estimated_payload)
            .saturating_add(CRC_LEN),
    );

    buf.extend_from_slice(&DIALOG_CACHE_MAGIC);
    buf.extend_from_slice(&DIALOG_CACHE_VERSION.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());

    for dialog in dialogs {
        buf.extend_from_slice(&dialog.id.to_le_bytes());
        buf.extend_from_slice(&dialog.unread_count.to_le_bytes());
        buf.extend_from_slice(&dialog.date.to_le_bytes());
        buf.extend_from_slice(&dialog.top_message_id.to_le_bytes());
        buf.extend_from_slice(&dialog.flags.to_le_bytes());

        let title_len =
            u32::try_from(dialog.title.len()).expect("dialog title byte length exceeds u32::MAX");
        encode_varint_u32(title_len, &mut buf);
        buf.extend_from_slice(dialog.title.as_bytes());
    }

    let checksum = crc32(&buf);
    buf.extend_from_slice(&checksum.to_le_bytes());
    buf
}

/// Inspect and validate the header of a serialized dialog cache buffer in O(1)
/// without decoding individual dialog records or verifying the full payload CRC.
pub fn inspect_dialog_cache_header(bytes: &[u8]) -> Result<DialogCacheHeader, &'static str> {
    if bytes.len() < HEADER_LEN + CRC_LEN {
        return Err("buffer too short for dialog cache header");
    }
    if bytes[..8] != DIALOG_CACHE_MAGIC {
        return Err("invalid dialog cache magic");
    }

    let version = u16::from_le_bytes([bytes[8], bytes[9]]);
    if version != DIALOG_CACHE_VERSION {
        return Err("unsupported dialog cache version");
    }

    let header_flags = u16::from_le_bytes([bytes[10], bytes[11]]);
    if header_flags != 0 {
        return Err("unsupported dialog cache header flags");
    }

    let count = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let crc_offset = bytes.len() - CRC_LEN;
    let stored_crc = u32::from_le_bytes([
        bytes[crc_offset],
        bytes[crc_offset + 1],
        bytes[crc_offset + 2],
        bytes[crc_offset + 3],
    ]);

    Ok(DialogCacheHeader {
        version,
        header_flags,
        count,
        crc32: stored_crc,
    })
}

/// Validate magic, version, header flags, and CRC-32 checksum, then decode
/// all [`CachedDialog`] items from a binary buffer (or mmap slice).
pub fn deserialize_dialogs(bytes: &[u8]) -> Result<Vec<CachedDialog>, &'static str> {
    let header = inspect_dialog_cache_header(bytes)?;

    let body_end = bytes.len() - CRC_LEN;
    let actual_crc = crc32(&bytes[..body_end]);
    if actual_crc != header.crc32 {
        return Err("dialog cache crc32 checksum mismatch");
    }

    let payload = &bytes[HEADER_LEN..body_end];
    let count = header.count as usize;
    // Prevent huge pre-allocations on crafted payloads with inflated dialog counts.
    if count
        .checked_mul(MIN_RECORD_LEN)
        .map_or(true, |min_bytes| min_bytes > payload.len())
    {
        return Err("dialog count exceeds available payload");
    }

    let mut dialogs = Vec::with_capacity(count);
    let mut cursor = 0usize;

    for _ in 0..count {
        let id = i64::from_le_bytes(read_bytes::<8>(payload, &mut cursor)?);
        let unread_count = i32::from_le_bytes(read_bytes::<4>(payload, &mut cursor)?);
        let date = i32::from_le_bytes(read_bytes::<4>(payload, &mut cursor)?);
        let top_message_id = i32::from_le_bytes(read_bytes::<4>(payload, &mut cursor)?);
        let flags = u32::from_le_bytes(read_bytes::<4>(payload, &mut cursor)?);

        let title_len = decode_varint_u32(payload, &mut cursor)? as usize;
        let title_end = cursor
            .checked_add(title_len)
            .ok_or("dialog title length overflow")?;
        let title_bytes = payload
            .get(cursor..title_end)
            .ok_or("unexpected end of dialog title")?;
        cursor = title_end;

        let title = std::str::from_utf8(title_bytes)
            .map_err(|_| "invalid utf-8 in dialog title")?
            .to_owned();

        dialogs.push(CachedDialog {
            id,
            unread_count,
            date,
            top_message_id,
            title,
            flags,
        });
    }

    if cursor != payload.len() {
        return Err("trailing bytes in dialog cache payload");
    }

    Ok(dialogs)
}

/// Sort `dialogs` in-place (pinned dialogs first, then by `date` descending)
/// and truncate the vector to at most `max_count` items.
pub fn sort_and_truncate_dialogs(dialogs: &mut Vec<CachedDialog>, max_count: usize) {
    dialogs.sort_by(|a, b| {
        b.is_pinned()
            .cmp(&a.is_pinned())
            .then_with(|| b.date.cmp(&a.date))
    });
    dialogs.truncate(max_count);
}

#[inline]
fn read_bytes<const N: usize>(buf: &[u8], cursor: &mut usize) -> Result<[u8; N], &'static str> {
    let end = cursor
        .checked_add(N)
        .ok_or("dialog cache cursor overflow")?;
    let slice = buf
        .get(*cursor..end)
        .ok_or("unexpected end of dialog cache payload")?;
    *cursor = end;
    let mut out = [0u8; N];
    out.copy_from_slice(slice);
    Ok(out)
}

#[inline]
fn encode_varint_u32(mut value: u32, out: &mut Vec<u8>) {
    loop {
        let low = (value & 0x7F) as u8;
        value >>= 7;
        if value == 0 {
            out.push(low);
            break;
        }
        out.push(low | 0x80);
    }
}

#[inline]
fn decode_varint_u32(buf: &[u8], cursor: &mut usize) -> Result<u32, &'static str> {
    let mut result = 0u32;
    let mut shift = 0u32;

    loop {
        let &byte = buf
            .get(*cursor)
            .ok_or("unexpected end of varint in dialog cache")?;
        *cursor += 1;

        // 5th byte of a u32 ULEB128 can contribute at most bits 28..31 (<= 0x0F).
        if shift == 28 && (byte & 0xF0) != 0 {
            return Err("varint overflow in dialog title length");
        }

        result |= ((byte & 0x7F) as u32) << shift;
        if (byte & 0x80) == 0 {
            return Ok(result);
        }

        shift += 7;
        if shift > 28 {
            return Err("varint overflow in dialog title length");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_dialog(id: i64, date: i32, pinned: bool, title: &str) -> CachedDialog {
        CachedDialog {
            id,
            unread_count: (id.abs() % 100) as i32,
            date,
            top_message_id: date.saturating_add(10),
            title: title.to_owned(),
            flags: if pinned { DIALOG_FLAG_PINNED } else { 0 },
        }
    }

    /// Helper to resign a raw cache buffer after mutating header/payload in negative tests.
    fn resign_crc(buf: &mut [u8]) {
        let body_end = buf.len() - CRC_LEN;
        let new_crc = crc32(&buf[..body_end]);
        buf[body_end..].copy_from_slice(&new_crc.to_le_bytes());
    }

    #[test]
    fn test_crc32_known_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn test_empty_roundtrip() {
        let bytes = serialize_dialogs(&[]);
        assert_eq!(bytes.len(), HEADER_LEN + CRC_LEN);
        assert_eq!(&bytes[..8], b"MROW_DLG");

        let header = inspect_dialog_cache_header(&bytes).expect("valid empty header");
        assert_eq!(header.version, DIALOG_CACHE_VERSION);
        assert_eq!(header.header_flags, 0);
        assert_eq!(header.count, 0);

        let decoded = deserialize_dialogs(&bytes).expect("empty roundtrip should succeed");
        assert!(decoded.is_empty());
    }

    #[test]
    fn test_roundtrip_multiple_dialogs_and_unicode() {
        let long_title_200 = "A".repeat(200);
        let long_title_17000 = "Ж".repeat(8500); // 17000 UTF-8 bytes -> 3-byte varint

        let dialogs = vec![
            CachedDialog {
                id: 42,
                unread_count: 0,
                date: 1_700_000_000,
                top_message_id: 999,
                title: String::new(),
                flags: 0,
            },
            CachedDialog {
                id: -1001234567890123,
                unread_count: 15,
                date: 1_700_005_555,
                top_message_id: 500_001,
                title: "morowGram 🚀 Разработка • العربية".to_owned(),
                flags: DIALOG_FLAG_PINNED | DIALOG_FLAG_MUTED | DIALOG_FLAG_UNREAD_MARK,
            },
            CachedDialog {
                id: i64::MIN,
                unread_count: i32::MIN,
                date: i32::MIN,
                top_message_id: i32::MIN,
                title: long_title_200,
                flags: u32::MAX,
            },
            CachedDialog {
                id: i64::MAX,
                unread_count: i32::MAX,
                date: i32::MAX,
                top_message_id: i32::MAX,
                title: long_title_17000,
                flags: DIALOG_FLAG_ARCHIVED,
            },
        ];

        let encoded = serialize_dialogs(&dialogs);
        assert_eq!(&encoded[..8], b"MROW_DLG");

        let header = inspect_dialog_cache_header(&encoded).expect("header ok");
        assert_eq!(header.count, 4);

        let decoded = deserialize_dialogs(&encoded).expect("roundtrip should decode identically");
        assert_eq!(decoded, dialogs);
    }

    #[test]
    fn test_compact_size_check() {
        let d = make_dialog(1, 100, false, "Chat");
        let encoded = serialize_dialogs(&[d]);
        // 16 header + (24 fixed + 1 varint + 4 title) + 4 crc = 49 bytes
        assert_eq!(encoded.len(), 49);
    }

    #[test]
    fn test_rejects_short_buffers() {
        assert_eq!(
            deserialize_dialogs(&[]),
            Err("buffer too short for dialog cache header")
        );
        assert_eq!(
            deserialize_dialogs(&[0u8; 19]),
            Err("buffer too short for dialog cache header")
        );
    }

    #[test]
    fn test_rejects_bad_magic_version_and_header_flags() {
        let mut buf = serialize_dialogs(&[make_dialog(1, 100, false, "hi")]);

        // Bad magic
        let mut bad_magic = buf.clone();
        bad_magic[0] = b'X';
        assert_eq!(
            deserialize_dialogs(&bad_magic),
            Err("invalid dialog cache magic")
        );

        // Bad version
        let mut bad_ver = buf.clone();
        bad_ver[8..10].copy_from_slice(&2u16.to_le_bytes());
        resign_crc(&mut bad_ver);
        assert_eq!(
            deserialize_dialogs(&bad_ver),
            Err("unsupported dialog cache version")
        );

        // Bad header flags
        buf[10..12].copy_from_slice(&1u16.to_le_bytes());
        resign_crc(&mut buf);
        assert_eq!(
            deserialize_dialogs(&buf),
            Err("unsupported dialog cache header flags")
        );
    }

    #[test]
    fn test_detects_crc_bit_flips_anywhere() {
        let orig = serialize_dialogs(&[
            make_dialog(10, 1000, true, "Pinned Chat"),
            make_dialog(20, 900, false, "Regular Chat"),
        ]);

        // Flip every byte position past the magic/version/flags check (bytes 12..len)
        for pos in 12..orig.len() {
            let mut corrupted = orig.clone();
            corrupted[pos] ^= 0x01;
            assert_eq!(
                deserialize_dialogs(&corrupted),
                Err("dialog cache crc32 checksum mismatch"),
                "bit flip at byte {pos} must fail CRC check"
            );
        }
    }

    #[test]
    fn test_rejects_inflated_count_without_oom() {
        let mut buf = serialize_dialogs(&[]);
        buf[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        resign_crc(&mut buf);

        assert_eq!(
            deserialize_dialogs(&buf),
            Err("dialog count exceeds available payload")
        );
    }

    #[test]
    fn test_rejects_truncated_record_and_title() {
        let full = serialize_dialogs(&[make_dialog(1, 100, false, "HelloWorld")]);
        let body_len = full.len() - CRC_LEN;

        // Truncate inside title
        let mut trunc_title = full[..body_len - 3].to_vec();
        trunc_title.extend_from_slice(&[0u8; CRC_LEN]);
        resign_crc(&mut trunc_title);
        assert_eq!(
            deserialize_dialogs(&trunc_title),
            Err("unexpected end of dialog title")
        );

        // Truncate inside fixed record fields
        let mut trunc_fields = full[..HEADER_LEN + 10].to_vec();
        // Keep count = 1, adjust payload to 10 bytes (< MIN_RECORD_LEN) -> rejected by count check
        trunc_fields.extend_from_slice(&[0u8; CRC_LEN]);
        resign_crc(&mut trunc_fields);
        assert_eq!(
            deserialize_dialogs(&trunc_fields),
            Err("dialog count exceeds available payload")
        );
    }

    #[test]
    fn test_rejects_invalid_utf8_in_title() {
        let mut buf = serialize_dialogs(&[make_dialog(1, 100, false, "abcd")]);
        let title_start = HEADER_LEN + 24 + 1;
        buf[title_start] = 0xFF;
        buf[title_start + 1] = 0xFE;
        resign_crc(&mut buf);

        assert_eq!(
            deserialize_dialogs(&buf),
            Err("invalid utf-8 in dialog title")
        );
    }

    #[test]
    fn test_rejects_varint_overflow_and_trailing_bytes() {
        // Trailing byte after valid payload
        let orig = serialize_dialogs(&[make_dialog(1, 100, false, "ok")]);
        let body_end = orig.len() - CRC_LEN;
        let mut with_trailing = Vec::with_capacity(orig.len() + 1);
        with_trailing.extend_from_slice(&orig[..body_end]);
        with_trailing.push(0xAA);
        with_trailing.extend_from_slice(&[0u8; CRC_LEN]);
        resign_crc(&mut with_trailing);
        assert_eq!(
            deserialize_dialogs(&with_trailing),
            Err("trailing bytes in dialog cache payload")
        );

        // Varint overflow (5th byte > 0x0F)
        let mut bad_varint = Vec::new();
        bad_varint.extend_from_slice(&DIALOG_CACHE_MAGIC);
        bad_varint.extend_from_slice(&DIALOG_CACHE_VERSION.to_le_bytes());
        bad_varint.extend_from_slice(&0u16.to_le_bytes());
        bad_varint.extend_from_slice(&1u32.to_le_bytes());
        bad_varint.extend_from_slice(&[0u8; 24]); // id, unread, date, top_msg, flags
        bad_varint.extend_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x10]); // > u32::MAX
        bad_varint.extend_from_slice(&[0u8; CRC_LEN]);
        resign_crc(&mut bad_varint);
        assert_eq!(
            deserialize_dialogs(&bad_varint),
            Err("varint overflow in dialog title length")
        );
    }

    #[test]
    fn test_sort_and_truncate_pinned_first_then_date_desc() {
        let mut dialogs = vec![
            make_dialog(1, 500, false, "Unpinned 500"),
            make_dialog(2, 100, true, "Pinned Old 100"),
            make_dialog(3, 900, false, "Unpinned New 900"),
            make_dialog(4, 300, true, "Pinned Newer 300"),
            make_dialog(5, 700, false, "Unpinned 700"),
        ];

        sort_and_truncate_dialogs(&mut dialogs, 4);

        let ids: Vec<i64> = dialogs.iter().map(|d| d.id).collect();
        // Pinned sorted by date desc: [4 (300), 2 (100)]
        // Unpinned sorted by date desc: [3 (900), 5 (700)] (1 dropped by truncate(4))
        assert_eq!(ids, vec![4, 2, 3, 5]);
        assert!(dialogs[0].is_pinned());
        assert!(dialogs[1].is_pinned());
        assert!(!dialogs[2].is_pinned());
        assert!(!dialogs[3].is_pinned());
    }

    #[test]
    fn test_sort_and_truncate_edge_cases() {
        // Stable ordering for equal (pinned, date)
        let mut tied = vec![
            make_dialog(10, 200, false, "First"),
            make_dialog(20, 200, false, "Second"),
            make_dialog(30, 200, true, "Pinned First"),
            make_dialog(40, 200, true, "Pinned Second"),
        ];
        sort_and_truncate_dialogs(&mut tied, 10);
        let ids: Vec<i64> = tied.iter().map(|d| d.id).collect();
        assert_eq!(ids, vec![30, 40, 10, 20]);

        // Truncate to 0
        sort_and_truncate_dialogs(&mut tied, 0);
        assert!(tied.is_empty());

        // Empty input stays empty
        sort_and_truncate_dialogs(&mut tied, 5);
        assert!(tied.is_empty());
    }

    #[test]
    fn test_cold_start_pipeline_sort_serialize_deserialize() {
        let mut dialogs = vec![
            make_dialog(101, 1000, false, "News"),
            make_dialog(102, 200, true, "Saved Messages"),
            make_dialog(103, 5000, false, "Work"),
            make_dialog(104, 50, true, "Family"),
        ];

        sort_and_truncate_dialogs(&mut dialogs, 3);
        let cache_bytes = serialize_dialogs(&dialogs);
        let restored = deserialize_dialogs(&cache_bytes).expect("cold-start restore succeeds");

        assert_eq!(restored.len(), 3);
        assert_eq!(restored[0].id, 102); // Pinned, date 200
        assert_eq!(restored[1].id, 104); // Pinned, date 50
        assert_eq!(restored[2].id, 103); // Unpinned, date 5000
        assert_eq!(restored, dialogs);
    }
}

//! Crash-safe, zero-dependency, append-only binary Key-Value database store for morowGram.
//!
//! File format:
//! - Header: 9-byte magic `MOROW_KV1`
//! - Records (sequentially appended, little-endian):
//!   - `crc32: u32`   (CRC32 IEEE 802.3 checksum over `[op, key_len, val_len, key, val]`)
//!   - `op: u8`       (`1` = Set, `2` = Delete tombstone)
//!   - `key_len: u32` (byte length of UTF-8 key)
//!   - `val_len: u32` (byte length of value; always `0` for Delete)
//!   - `key: [u8; key_len]`
//!   - `val: [u8; val_len]`

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 9] = b"MOROW_KV1";
const HEADER_LEN: u64 = MAGIC.len() as u64;
const RECORD_HEADER_LEN: usize = 13; // 4 (crc32) + 1 (op) + 4 (key_len) + 4 (val_len)

const OP_SET: u8 = 1;
const OP_DELETE: u8 = 2;

/// Minimum file size before automatic compaction triggers when dead space >= 50%.
const AUTO_COMPACT_MIN_BYTES: u64 = 64 * 1024;

/// Compile-time generated IEEE 802.3 CRC32 lookup table (polynomial 0xEDB88320).
const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// Computes the standard IEEE 802.3 CRC32 checksum of `data`.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        let idx = ((crc ^ byte as u32) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    !crc
}

/// Encodes a single log record into a contiguous byte buffer with leading CRC32.
fn encode_record(op: u8, key: &[u8], val: &[u8]) -> Result<Vec<u8>, String> {
    let key_len = u32::try_from(key.len())
        .map_err(|_| format!("Key length {} exceeds u32::MAX", key.len()))?;
    let val_len = u32::try_from(val.len())
        .map_err(|_| format!("Value length {} exceeds u32::MAX", val.len()))?;

    let total_len = RECORD_HEADER_LEN
        .checked_add(key.len())
        .and_then(|n| n.checked_add(val.len()))
        .ok_or_else(|| "Record size overflow".to_string())?;

    let mut buf = Vec::with_capacity(total_len);
    buf.extend_from_slice(&[0u8; 4]); // placeholder for CRC32
    buf.push(op);
    buf.extend_from_slice(&key_len.to_le_bytes());
    buf.extend_from_slice(&val_len.to_le_bytes());
    buf.extend_from_slice(key);
    buf.extend_from_slice(val);

    let checksum = crc32(&buf[4..]);
    buf[0..4].copy_from_slice(&checksum.to_le_bytes());
    Ok(buf)
}

/// Returns the on-disk record byte length for an active entry.
fn record_byte_len(key_len: usize, val_len: usize) -> u64 {
    RECORD_HEADER_LEN as u64 + key_len as u64 + val_len as u64
}

/// Temporary compaction path adjacent to the database file.
fn compact_temp_path(db_path: &Path) -> PathBuf {
    let mut os = db_path.as_os_str().to_os_string();
    os.push(".compact.tmp");
    PathBuf::from(os)
}

/// Fast, crash-safe binary Key-Value store backed by an append-only log with compaction.
pub struct MorowDb {
    path: PathBuf,
    /// Open handle positioned at the end of valid log data (`None` only transiently during Windows rename).
    file: Option<File>,
    data: HashMap<String, Vec<u8>>,
    file_bytes: u64,
    dead_bytes: u64,
}

impl MorowDb {
    /// Opens an existing `MorowDb` at `path` or creates a new one if it does not exist.
    ///
    /// On startup, replays all valid CRC-verified records. Any truncated or corrupted tail
    /// left by an interrupted write is truncated cleanly so the store remains consistent.
    pub fn open(path: &str) -> Result<Self, String> {
        if path.trim().is_empty() {
            return Err("Database path cannot be empty".to_string());
        }

        let db_path = PathBuf::from(path);
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent).map_err(|e| {
                    format!(
                        "Failed to create parent directory '{}': {}",
                        parent.display(),
                        e
                    )
                })?;
            }
        }

        // Remove any orphaned temp file from an interrupted prior compaction.
        let tmp_path = compact_temp_path(&db_path);
        if tmp_path.exists() {
            let _ = fs::remove_file(&tmp_path);
        }

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&db_path)
            .map_err(|e| format!("Failed to open database '{}': {}", db_path.display(), e))?;

        let raw_len = file
            .metadata()
            .map_err(|e| format!("Failed to stat database '{}': {}", db_path.display(), e))?
            .len();

        let mut data: HashMap<String, Vec<u8>> = HashMap::new();
        let mut dead_bytes: u64 = 0;
        let valid_end_offset: u64;

        if raw_len == 0 {
            file.write_all(MAGIC)
                .and_then(|_| file.sync_all())
                .map_err(|e| format!("Failed to initialize database header: {}", e))?;
            valid_end_offset = HEADER_LEN;
        } else {
            if raw_len < HEADER_LEN {
                return Err(format!(
                    "Corrupt database header in '{}': file too short ({} bytes)",
                    db_path.display(),
                    raw_len
                ));
            }

            let mut magic_buf = [0u8; MAGIC.len()];
            file.seek(SeekFrom::Start(0))
                .and_then(|_| file.read_exact(&mut magic_buf))
                .map_err(|e| format!("Failed to read database header: {}", e))?;

            if &magic_buf != MAGIC {
                return Err(format!(
                    "Invalid magic header in '{}': expected MOROW_KV1",
                    db_path.display()
                ));
            }

            let (replayed_end, replayed_dead) =
                Self::replay_records(&file, raw_len, &mut data)?;
            valid_end_offset = replayed_end;
            dead_bytes = replayed_dead;

            if valid_end_offset < raw_len {
                file.set_len(valid_end_offset)
                    .and_then(|_| file.sync_all())
                    .map_err(|e| format!("Failed to truncate corrupt tail: {}", e))?;
            }
        }

        file.seek(SeekFrom::End(0))
            .map_err(|e| format!("Failed to seek to end of database: {}", e))?;

        Ok(Self {
            path: db_path,
            file: Some(file),
            data,
            file_bytes: valid_end_offset,
            dead_bytes,
        })
    }

    /// Replays records from offset `HEADER_LEN` up to `file_len`, stopping at the first
    /// truncated or checksum-mismatched record.
    fn replay_records(
        file: &File,
        file_len: u64,
        data: &mut HashMap<String, Vec<u8>>,
    ) -> Result<(u64, u64), String> {
        let mut reader = BufReader::new(file);
        reader
            .seek(SeekFrom::Start(HEADER_LEN))
            .map_err(|e| format!("Failed to seek past header: {}", e))?;

        let mut offset = HEADER_LEN;
        let mut dead_bytes: u64 = 0;

        while offset < file_len {
            let remaining = file_len - offset;
            if remaining < RECORD_HEADER_LEN as u64 {
                break;
            }

            let mut hdr = [0u8; RECORD_HEADER_LEN];
            if reader.read_exact(&mut hdr).is_err() {
                break;
            }

            let stored_crc = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
            let op = hdr[4];
            let key_len = u32::from_le_bytes([hdr[5], hdr[6], hdr[7], hdr[8]]) as usize;
            let val_len = u32::from_le_bytes([hdr[9], hdr[10], hdr[11], hdr[12]]) as usize;

            if op != OP_SET && op != OP_DELETE {
                break;
            }
            if op == OP_DELETE && val_len != 0 {
                break;
            }

            let payload_len = match (key_len as u64).checked_add(val_len as u64) {
                Some(len) => len,
                None => break,
            };
            let total_rec_len = match (RECORD_HEADER_LEN as u64).checked_add(payload_len) {
                Some(len) => len,
                None => break,
            };

            if total_rec_len > remaining {
                // Incomplete record left by crash before write finished.
                break;
            }

            // Allocate only after verifying payload fits within the actual file bounds.
            let payload_usize = match usize::try_from(payload_len) {
                Ok(n) => n,
                Err(_) => break,
            };
            let mut payload = vec![0u8; payload_usize];
            if reader.read_exact(&mut payload).is_err() {
                break;
            }

            // Verify CRC32 over `[op, key_len_le, val_len_le, key, val]`.
            let mut crc_input = Vec::with_capacity((RECORD_HEADER_LEN - 4) + payload_usize);
            crc_input.extend_from_slice(&hdr[4..]);
            crc_input.extend_from_slice(&payload);
            if crc32(&crc_input) != stored_crc {
                break;
            }

            let key_bytes = &payload[..key_len];
            let val_bytes = &payload[key_len..];

            let key = match std::str::from_utf8(key_bytes) {
                Ok(k) => k.to_owned(),
                Err(_) => break,
            };

            match op {
                OP_SET => {
                    if let Some(prev) = data.insert(key, val_bytes.to_vec()) {
                        dead_bytes += record_byte_len(key_len, prev.len());
                    }
                }
                OP_DELETE => {
                    if let Some(prev) = data.remove(&key) {
                        dead_bytes += record_byte_len(key_len, prev.len());
                    }
                    dead_bytes += total_rec_len;
                }
                _ => break,
            }

            offset += total_rec_len;
        }

        Ok((offset, dead_bytes))
    }

    /// Returns a cloned copy of the value associated with `key`, if present.
    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.data.get(key).cloned()
    }

    /// Returns the UTF-8 string value associated with `key`, if present and valid UTF-8.
    pub fn get_str(&self, key: &str) -> Option<String> {
        self.data
            .get(key)
            .and_then(|bytes| String::from_utf8(bytes.clone()).ok())
    }

    /// Inserts or updates `key` with binary value `val` and persists it to disk.
    pub fn set(&mut self, key: &str, val: &[u8]) -> Result<(), String> {
        let encoded = encode_record(OP_SET, key.as_bytes(), val)?;
        let rec_len = encoded.len() as u64;

        self.append_and_sync(&encoded)?;

        if let Some(prev) = self.data.insert(key.to_owned(), val.to_vec()) {
            self.dead_bytes += record_byte_len(key.len(), prev.len());
        }
        self.file_bytes += rec_len;

        self.maybe_compact()?;
        Ok(())
    }

    /// Inserts or updates `key` with UTF-8 string value `val` and persists it to disk.
    pub fn set_str(&mut self, key: &str, val: &str) -> Result<(), String> {
        self.set(key, val.as_bytes())
    }

    /// Deletes `key` if present by appending a CRC-protected tombstone record.
    pub fn delete(&mut self, key: &str) -> Result<(), String> {
        if !self.data.contains_key(key) {
            return Ok(());
        }

        let encoded = encode_record(OP_DELETE, key.as_bytes(), &[])?;
        let rec_len = encoded.len() as u64;

        self.append_and_sync(&encoded)?;

        if let Some(prev) = self.data.remove(key) {
            self.dead_bytes += record_byte_len(key.len(), prev.len());
        }
        self.dead_bytes += rec_len;
        self.file_bytes += rec_len;

        self.maybe_compact()?;
        Ok(())
    }

    /// Returns all active keys currently stored in the database (sorted lexicographically).
    pub fn keys(&self) -> Vec<String> {
        let mut out: Vec<String> = self.data.keys().cloned().collect();
        out.sort();
        out
    }

    /// Returns the number of active entries in the database.
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the database contains no active entries.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns `true` if `key` is currently present in the database.
    pub fn contains_key(&self, key: &str) -> bool {
        self.data.contains_key(key)
    }

    /// Returns the current on-disk log size in bytes.
    pub fn file_size(&self) -> u64 {
        self.file_bytes
    }

    /// Compacts the database file by rewriting only live key-value pairs into a temporary
    /// file, syncing it to disk, and atomically replacing the original file.
    pub fn compact(&mut self) -> Result<(), String> {
        let tmp_path = compact_temp_path(&self.path);
        let mut new_size = HEADER_LEN;

        {
            let mut tmp_file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp_path)
                .map_err(|e| {
                    format!(
                        "Failed to create compaction temp file '{}': {}",
                        tmp_path.display(),
                        e
                    )
                })?;

            tmp_file
                .write_all(MAGIC)
                .map_err(|e| format!("Failed to write compacted header: {}", e))?;

            let mut sorted_keys: Vec<&String> = self.data.keys().collect();
            sorted_keys.sort();

            for key in sorted_keys {
                let val = &self.data[key];
                let encoded = encode_record(OP_SET, key.as_bytes(), val)?;
                tmp_file
                    .write_all(&encoded)
                    .map_err(|e| format!("Failed to write compacted record: {}", e))?;
                new_size += encoded.len() as u64;
            }

            tmp_file
                .flush()
                .and_then(|_| tmp_file.sync_all())
                .map_err(|e| format!("Failed to sync compacted file: {}", e))?;
        }

        // Release the handle on `self.path` before renaming (required on Windows).
        self.file.take();

        if let Err(rename_err) = fs::rename(&tmp_path, &self.path) {
            let _ = fs::remove_file(&tmp_path);
            // Restore handle to original untouched file before returning error.
            if let Ok(mut restored) = Self::reopen_append(&self.path) {
                let _ = restored.seek(SeekFrom::End(0));
                self.file = Some(restored);
            }
            return Err(format!(
                "Failed to replace database during compaction: {}",
                rename_err
            ));
        }

        let mut reopened = Self::reopen_append(&self.path)?;
        reopened
            .seek(SeekFrom::End(0))
            .map_err(|e| format!("Failed to seek compacted database: {}", e))?;

        self.file = Some(reopened);
        self.file_bytes = new_size;
        self.dead_bytes = 0;
        Ok(())
    }

    fn append_and_sync(&mut self, bytes: &[u8]) -> Result<(), String> {
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| "Database file handle is closed".to_string())?;
        file.seek(SeekFrom::End(0))
            .and_then(|_| file.write_all(bytes))
            .and_then(|_| file.flush())
            .and_then(|_| file.sync_data())
            .map_err(|e| format!("Failed to write record to '{}': {}", self.path.display(), e))
    }

    fn maybe_compact(&mut self) -> Result<(), String> {
        if self.file_bytes >= AUTO_COMPACT_MIN_BYTES && self.dead_bytes * 2 >= self.file_bytes {
            self.compact()?;
        }
        Ok(())
    }

    fn reopen_append(path: &Path) -> Result<File, String> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| format!("Failed to reopen database '{}': {}", path.display(), e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDbPath {
        dir: PathBuf,
        db_path: PathBuf,
    }

    impl TempDbPath {
        fn new(label: &str) -> Self {
            let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let dir = std::env::temp_dir().join(format!("morow_db_test_{}_{}_{}", label, pid, id));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp dir");
            let db_path = dir.join("store.mdb");
            Self { dir, db_path }
        }

        fn path_str(&self) -> &str {
            self.db_path.to_str().expect("valid utf-8 temp path")
        }
    }

    impl Drop for TempDbPath {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn crc32_matches_standard_ieee_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0x0000_0000);
    }

    #[test]
    fn creates_magic_header_and_persists_binary_and_string_entries() {
        let tmp = TempDbPath::new("persistence");

        {
            let mut db = MorowDb::open(tmp.path_str()).expect("open new db");
            assert!(db.is_empty());
            db.set_str("plugin.theme", "amoled_dark").expect("set_str");
            db.set("cache.blob", &[0x00, 0xFF, 0x42, 0x99])
                .expect("set bytes");
            db.set_str("flag.fast_net", "true").expect("set flag");
            db.set("", b"empty_key_val").expect("empty key");

            assert_eq!(db.len(), 4);
            assert_eq!(db.get_str("plugin.theme").as_deref(), Some("amoled_dark"));
            assert_eq!(db.get("cache.blob").as_deref(), Some(&[0x00, 0xFF, 0x42, 0x99][..]));
            assert_eq!(db.get_str("cache.blob"), None); // invalid UTF-8 returns None
            assert_eq!(
                db.keys(),
                vec![
                    "".to_string(),
                    "cache.blob".to_string(),
                    "flag.fast_net".to_string(),
                    "plugin.theme".to_string(),
                ]
            );
        }

        // Verify exact magic header on disk.
        let raw = fs::read(&tmp.db_path).expect("read db file");
        assert!(raw.starts_with(b"MOROW_KV1"));

        // Reopen and verify all entries persisted.
        let db2 = MorowDb::open(tmp.path_str()).expect("reopen db");
        assert_eq!(db2.len(), 4);
        assert_eq!(db2.get_str("plugin.theme").as_deref(), Some("amoled_dark"));
        assert_eq!(
            db2.get("cache.blob").as_deref(),
            Some(&[0x00, 0xFF, 0x42, 0x99][..])
        );
        assert_eq!(db2.get_str("flag.fast_net").as_deref(), Some("true"));
        assert_eq!(db2.get("").as_deref(), Some(&b"empty_key_val"[..]));
    }

    #[test]
    fn overwrites_persist_latest_value_across_reopen() {
        let tmp = TempDbPath::new("overwrites");

        {
            let mut db = MorowDb::open(tmp.path_str()).expect("open");
            db.set_str("version", "v1").expect("v1");
            db.set_str("version", "v2").expect("v2");
            db.set_str("version", "v3_final").expect("v3");
            db.set("counter", &[1]).expect("c1");
            db.set("counter", &[1, 2, 3, 4]).expect("c2");

            assert_eq!(db.len(), 2);
            assert_eq!(db.get_str("version").as_deref(), Some("v3_final"));
            assert_eq!(db.get("counter").as_deref(), Some(&[1, 2, 3, 4][..]));
        }

        let db2 = MorowDb::open(tmp.path_str()).expect("reopen");
        assert_eq!(db2.len(), 2);
        assert_eq!(db2.get_str("version").as_deref(), Some("v3_final"));
        assert_eq!(db2.get("counter").as_deref(), Some(&[1, 2, 3, 4][..]));
    }

    #[test]
    fn deletes_remove_keys_and_persist_tombstones() {
        let tmp = TempDbPath::new("deletes");

        {
            let mut db = MorowDb::open(tmp.path_str()).expect("open");
            db.set_str("k1", "alpha").expect("k1");
            db.set_str("k2", "beta").expect("k2");
            db.set_str("k3", "gamma").expect("k3");

            let size_before_noop = db.file_size();
            db.delete("nonexistent").expect("delete nonexistent is ok");
            assert_eq!(db.file_size(), size_before_noop);

            db.delete("k2").expect("delete k2");
            assert_eq!(db.get("k2"), None);
            assert_eq!(db.get_str("k2"), None);
            assert!(!db.contains_key("k2"));
            assert_eq!(db.keys(), vec!["k1".to_string(), "k3".to_string()]);
        }

        // Reopen and verify k2 remains deleted, then re-insert k2.
        {
            let mut db2 = MorowDb::open(tmp.path_str()).expect("reopen");
            assert_eq!(db2.get("k2"), None);
            assert_eq!(db2.get_str("k1").as_deref(), Some("alpha"));
            assert_eq!(db2.get_str("k3").as_deref(), Some("gamma"));

            db2.set_str("k2", "reborn").expect("re-insert k2");
        }

        let db3 = MorowDb::open(tmp.path_str()).expect("reopen after re-insert");
        assert_eq!(db3.get_str("k2").as_deref(), Some("reborn"));
        assert_eq!(
            db3.keys(),
            vec!["k1".to_string(), "k2".to_string(), "k3".to_string()]
        );
    }

    #[test]
    fn recovers_from_truncated_tail_and_corrupted_crc() {
        let tmp = TempDbPath::new("corruption_tail");

        {
            let mut db = MorowDb::open(tmp.path_str()).expect("open");
            db.set_str("good1", "value1").expect("good1");
            db.set_str("good2", "value2").expect("good2");
            db.set_str("bad_tail", "will_be_corrupted").expect("bad_tail");
        }

        // Case 1: Flip a byte in the last record's payload (CRC mismatch).
        let mut bytes = fs::read(&tmp.db_path).expect("read");
        let last_idx = bytes.len() - 1;
        bytes[last_idx] ^= 0xFF;
        fs::write(&tmp.db_path, &bytes).expect("write corrupted crc");

        {
            let mut db = MorowDb::open(tmp.path_str()).expect("recover from crc mismatch");
            assert_eq!(db.get_str("good1").as_deref(), Some("value1"));
            assert_eq!(db.get_str("good2").as_deref(), Some("value2"));
            assert_eq!(db.get("bad_tail"), None);

            // Writing after recovery must append cleanly and persist.
            db.set_str("after_recovery", "ok").expect("write post-recovery");
        }

        // Case 2: Simulate crash mid-write with truncated record + bogus huge length header.
        {
            let mut f = OpenOptions::new()
                .append(true)
                .open(&tmp.db_path)
                .expect("open raw");
            // Fake record header claiming 1 GiB key_len (tests OOM guard + truncation recovery).
            let mut bogus = Vec::new();
            bogus.extend_from_slice(&0x1234_5678u32.to_le_bytes()); // crc
            bogus.push(OP_SET);
            bogus.extend_from_slice(&(1024u32 * 1024 * 1024).to_le_bytes()); // huge key_len
            bogus.extend_from_slice(&4u32.to_le_bytes());
            bogus.extend_from_slice(b"partial");
            f.write_all(&bogus).expect("append bogus tail");
            f.sync_all().expect("sync");
        }

        let db_final = MorowDb::open(tmp.path_str()).expect("recover from truncated tail");
        assert_eq!(db_final.get_str("good1").as_deref(), Some("value1"));
        assert_eq!(db_final.get_str("good2").as_deref(), Some("value2"));
        assert_eq!(db_final.get_str("after_recovery").as_deref(), Some("ok"));
        assert_eq!(db_final.len(), 3);
    }

    #[test]
    fn rejects_invalid_magic_header() {
        let tmp = TempDbPath::new("bad_magic");
        fs::write(&tmp.db_path, b"NOT_MOROW_12345").expect("write bad magic");

        let err = MorowDb::open(tmp.path_str()).err().expect("should fail");
        assert!(err.contains("MOROW_KV1"));

        // Too-short non-empty file is also rejected.
        fs::write(&tmp.db_path, b"MORO").expect("write short header");
        let err_short = MorowDb::open(tmp.path_str()).err().expect("should fail");
        assert!(err_short.contains("too short"));
    }

    #[test]
    fn recovers_zero_byte_file_created_before_crash() {
        let tmp = TempDbPath::new("empty_file");
        File::create(&tmp.db_path).expect("create 0-byte file");

        let mut db = MorowDb::open(tmp.path_str()).expect("open 0-byte file");
        assert!(db.is_empty());
        db.set_str("init", "yes").expect("set");

        let db2 = MorowDb::open(tmp.path_str()).expect("reopen");
        assert_eq!(db2.get_str("init").as_deref(), Some("yes"));
    }

    #[test]
    fn compaction_reclaims_dead_space_and_preserves_live_state() {
        let tmp = TempDbPath::new("compact");

        let size_before_compact;
        let size_after_compact;

        {
            let mut db = MorowDb::open(tmp.path_str()).expect("open");
            for i in 0..50 {
                db.set_str("hot_key", &format!("iteration_{:04}", i))
                    .expect("overwrite");
            }
            for i in 0..20 {
                let k = format!("ephemeral_{}", i);
                db.set_str(&k, "temporary_payload_data").expect("set temp");
                db.delete(&k).expect("delete temp");
            }
            db.set_str("keep", "stable_value").expect("keep");

            size_before_compact = db.file_size();
            db.compact().expect("compact");
            size_after_compact = db.file_size();

            assert!(size_after_compact < size_before_compact);
            assert_eq!(db.len(), 2);
            assert_eq!(db.get_str("hot_key").as_deref(), Some("iteration_0049"));
            assert_eq!(db.get_str("keep").as_deref(), Some("stable_value"));
        }

        // Verify compacted file on disk matches reported size and reloads cleanly.
        let disk_len = fs::metadata(&tmp.db_path).expect("stat").len();
        assert_eq!(disk_len, size_after_compact);

        let mut db2 = MorowDb::open(tmp.path_str()).expect("reopen compacted");
        assert_eq!(db2.len(), 2);
        assert_eq!(db2.get_str("hot_key").as_deref(), Some("iteration_0049"));
        assert_eq!(db2.get_str("keep").as_deref(), Some("stable_value"));

        // Further writes after compaction work normally.
        db2.set_str("post_compact", "works").expect("set post compact");
        let db3 = MorowDb::open(tmp.path_str()).expect("reopen post compact");
        assert_eq!(db3.get_str("post_compact").as_deref(), Some("works"));
    }

    #[test]
    fn auto_compaction_triggers_when_dead_space_exceeds_threshold() {
        let tmp = TempDbPath::new("auto_compact");
        let mut db = MorowDb::open(tmp.path_str()).expect("open");

        let payload = vec![b'A'; 4096];
        let mut prev_size = db.file_size();
        let mut saw_compaction = false;

        // Write > 64 KiB of overwrites on a single key so dead space >= 50% triggers compaction.
        for _ in 0..25 {
            db.set("big_key", &payload).expect("overwrite big_key");
            let cur_size = db.file_size();
            if cur_size < prev_size {
                saw_compaction = true;
            }
            prev_size = cur_size;
        }

        assert!(saw_compaction, "expected auto-compaction to shrink file");
        assert!(
            db.file_size() < AUTO_COMPACT_MIN_BYTES,
            "expected file size below threshold, got {}",
            db.file_size()
        );
        assert_eq!(db.get("big_key").as_deref(), Some(&payload[..]));
    }
}

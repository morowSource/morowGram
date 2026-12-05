//! tile_cache: integrity verification (SHA-256) and a bounded LRU cache for map tiles / plugins.

use crate::crypto::{ct_eq, sha256, to_hex};
use std::collections::HashMap;

/// Lowercase hex SHA-256 of bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    to_hex(&sha256(bytes))
}

/// Constant-time verification of a payload against an expected lowercase/uppercase hex digest.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let actual = sha256_hex(bytes);
    ct_eq(actual.as_bytes(), expected_hex.trim().to_ascii_lowercase().as_bytes())
}

/// Build a canonical tile cache key, e.g. `osm/12/2048/1361`.
pub fn tile_key(source: &str, z: u8, x: u32, y: u32) -> String {
    format!("{source}/{z}/{x}/{y}")
}

/// Bounded least-recently-used byte cache.
#[derive(Debug)]
pub struct TileCache {
    capacity: usize,
    tick: u64,
    entries: HashMap<String, (Vec<u8>, u64)>,
    total_bytes: usize,
}

impl TileCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            tick: 0,
            entries: HashMap::new(),
            total_bytes: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn get(&mut self, key: &str) -> Option<&[u8]> {
        self.tick += 1;
        let tick = self.tick;
        if let Some((data, last)) = self.entries.get_mut(key) {
            *last = tick;
            Some(data.as_slice())
        } else {
            None
        }
    }

    pub fn put(&mut self, key: impl Into<String>, bytes: Vec<u8>) {
        let key = key.into();
        self.tick += 1;
        let tick = self.tick;
        if let Some((old, _)) = self.entries.remove(&key) {
            self.total_bytes -= old.len();
        }
        self.total_bytes += bytes.len();
        self.entries.insert(key, (bytes, tick));
        self.evict_to_capacity();
    }

    fn evict_to_capacity(&mut self) {
        while self.entries.len() > self.capacity && !self.entries.is_empty() {
            // Find least-recently-used key.
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, (_, t))| *t)
                .map(|(k, _)| k.clone());
            if let Some(k) = victim {
                if let Some((data, _)) = self.entries.remove(&k) {
                    self.total_bytes -= data.len();
                }
            } else {
                break;
            }
        }
    }

    pub fn remove(&mut self, key: &str) -> bool {
        if let Some((data, _)) = self.entries.remove(key) {
            self.total_bytes -= data.len();
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_matches_known() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn verify_case_insensitive() {
        let hex = sha256_hex(b"payload");
        assert!(verify_sha256(b"payload", &hex));
        assert!(verify_sha256(b"payload", &hex.to_ascii_uppercase()));
        assert!(verify_sha256(b"payload", &format!("  {hex}  ")));
        assert!(!verify_sha256(b"payload", &sha256_hex(b"other")));
    }

    #[test]
    fn lru_eviction() {
        let mut c = TileCache::new(2);
        c.put("a", vec![1]);
        c.put("b", vec![2]);
        // Touch a so b becomes least-recently-used.
        let _ = c.get("a");
        c.put("c", vec![3]);
        assert!(c.contains("a"));
        assert!(!c.contains("b"), "b should have been evicted");
        assert!(c.contains("c"));
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn total_bytes_tracks() {
        let mut c = TileCache::new(10);
        c.put("x", vec![0; 100]);
        c.put("y", vec![0; 50]);
        assert_eq!(c.total_bytes(), 150);
        c.remove("x");
        assert_eq!(c.total_bytes(), 50);
        c.clear();
        assert_eq!(c.total_bytes(), 0);
    }

    #[test]
    fn replace_same_key_updates_bytes() {
        let mut c = TileCache::new(4);
        c.put("k", vec![0; 100]);
        c.put("k", vec![0; 10]);
        assert_eq!(c.len(), 1);
        assert_eq!(c.total_bytes(), 10);
    }
}

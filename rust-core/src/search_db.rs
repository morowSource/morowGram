use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Nonce,
};
use std::collections::{HashMap, HashSet};

/// Encrypt payload using ChaCha20-Poly1305. Output format: [12-byte nonce][ciphertext + 16-byte tag].
pub fn encrypt_chacha20(key_32: &[u8], nonce_12: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    if key_32.len() != 32 {
        return Err("Key must be 32 bytes".to_string());
    }
    if nonce_12.len() != 12 {
        return Err("Nonce must be 12 bytes".to_string());
    }
    let cipher = ChaCha20Poly1305::new_from_slice(key_32).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(nonce_12);
    let ct = cipher.encrypt(nonce, plaintext).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(nonce_12);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt payload produced by `encrypt_chacha20`.
pub fn decrypt_chacha20(key_32: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    if key_32.len() != 32 {
        return Err("Key must be 32 bytes".to_string());
    }
    if data.len() < 12 + 16 {
        return Err("Ciphertext too short".to_string());
    }
    let (nonce_bytes, ct) = data.split_at(12);
    let cipher = ChaCha20Poly1305::new_from_slice(key_32).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher.decrypt(nonce, ct).map_err(|e| e.to_string())
}

/// Pack `.morowbackup` magic header ("MRWB" + version 1) + ChaCha20-Poly1305 encrypted JSON.
pub fn pack_morowbackup(key_32: &[u8], nonce_12: &[u8], json_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let enc = encrypt_chacha20(key_32, nonce_12, json_bytes)?;
    let mut out = Vec::with_capacity(5 + enc.len());
    out.extend_from_slice(b"MRWB\x01");
    out.extend_from_slice(&enc);
    Ok(out)
}

pub fn unpack_morowbackup(key_32: &[u8], backup_bytes: &[u8]) -> Result<Vec<u8>, String> {
    if backup_bytes.len() < 5 || &backup_bytes[..5] != b"MRWB\x01" {
        return Err("Invalid .morowbackup header".to_string());
    }
    decrypt_chacha20(key_32, &backup_bytes[5..])
}

/// Lightweight FTS inverted index for anti-delete, edit history, and hidden chats.
#[derive(Default)]
pub struct FtsIndex {
    docs: HashMap<i64, String>,
    terms: HashMap<String, HashSet<i64>>,
}

impl FtsIndex {
    pub fn insert(&mut self, doc_id: i64, text: &str) {
        self.docs.insert(doc_id, text.to_string());
        for token in text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
        {
            self.terms
                .entry(token.to_lowercase())
                .or_default()
                .insert(doc_id);
        }
    }

    pub fn search(&self, query: &str) -> Vec<i64> {
        let tokens: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(|t| t.to_lowercase())
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }
        let mut acc: Option<HashSet<i64>> = None;
        for tok in tokens {
            let matched = self.terms.get(&tok).cloned().unwrap_or_default();
            acc = Some(match acc {
                None => matched,
                Some(prev) => prev.intersection(&matched).copied().collect(),
            });
        }
        let mut res: Vec<i64> = acc.unwrap_or_default().into_iter().collect();
        res.sort_unstable_by(|a, b| b.cmp(a));
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chacha20_backup_roundtrip() {
        let key = [0x42u8; 32];
        let nonce = [0x24u8; 12];
        let payload = br#"{"app":"morowGram","version":1}"#;
        let packed = pack_morowbackup(&key, &nonce, payload).unwrap();
        let unpacked = unpack_morowbackup(&key, &packed).unwrap();
        assert_eq!(unpacked, payload);
    }

    #[test]
    fn test_fts_index() {
        let mut fts = FtsIndex::default();
        fts.insert(1, "Hello morowGram world");
        fts.insert(2, "Another message");
        assert_eq!(fts.search("morowgram hello"), vec![1]);
    }
}

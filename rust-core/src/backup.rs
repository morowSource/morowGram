//! backup: `.morowbackup` envelope — a magic header plus a password-encrypted JSON payload.
//!
//! Layout: `MOROWBK1` (8 bytes) || seal_with_password(json). The seal already stores a random
//! salt, PBKDF2 iteration count, nonce and ChaCha20-Poly1305 tag, so the whole file is
//! self-contained and portable. Importing an exteraGram backup JSON is done by passing its
//! contents through [`import`] after the caller wraps it in a `.morowbackup`.

use crate::crypto::{self, CryptoError};

pub const MAGIC: &[u8; 8] = b"MOROWBK1";
pub const DEFAULT_ITERS: u32 = 200_000;

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("not a morowGram backup (bad magic)")]
    BadMagic,
    #[error("backup too short")]
    Short,
    #[error("decryption/crypto: {0}")]
    Crypto(#[from] CryptoError),
    #[error("payload is not valid JSON")]
    NotJson,
}

/// Seal a JSON payload into a `.morowbackup` byte blob.
pub fn export(password: &[u8], json: &[u8]) -> Vec<u8> {
    export_with_iters(password, json, DEFAULT_ITERS)
}

pub fn export_with_iters(password: &[u8], json: &[u8], iters: u32) -> Vec<u8> {
    let sealed = crypto::seal_with_password(password, json, iters);
    let mut out = Vec::with_capacity(MAGIC.len() + sealed.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&sealed);
    out
}

/// Open a `.morowbackup` blob, returning the decrypted JSON payload bytes.
pub fn import(password: &[u8], blob: &[u8]) -> Result<Vec<u8>, BackupError> {
    if blob.len() < MAGIC.len() {
        return Err(BackupError::Short);
    }
    if &blob[..MAGIC.len()] != MAGIC {
        return Err(BackupError::BadMagic);
    }
    let json = crypto::open_with_password(password, &blob[MAGIC.len()..])?;
    if serde_json::from_slice::<serde_json::Value>(&json).is_err() {
        return Err(BackupError::NotJson);
    }
    Ok(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let json = br#"{"settings":{"morow_clean_links":true},"proxies":[]}"#;
        let blob = export_with_iters(b"pw", json, 1000);
        assert_eq!(&blob[..8], MAGIC);
        assert_eq!(import(b"pw", &blob).unwrap(), json);
    }

    #[test]
    fn wrong_password() {
        let blob = export_with_iters(b"right", b"{}", 1000);
        assert!(matches!(import(b"wrong", &blob), Err(BackupError::Crypto(_))));
    }

    #[test]
    fn bad_magic() {
        let mut blob = export_with_iters(b"pw", b"{}", 1000);
        blob[0] = b'X';
        assert!(matches!(import(b"pw", &blob), Err(BackupError::BadMagic)));
    }

    #[test]
    fn short_blob() {
        assert!(matches!(import(b"pw", b"abc"), Err(BackupError::Short)));
    }

    #[test]
    fn rejects_non_json_payload() {
        // Correct password but the plaintext is not JSON.
        let sealed = crypto::seal_with_password(b"pw", b"not json", 1000);
        let mut blob = Vec::from(*MAGIC);
        blob.extend_from_slice(&sealed);
        assert!(matches!(import(b"pw", &blob), Err(BackupError::NotJson)));
    }
}

//! crypto: PBKDF2-HMAC-SHA256 key derivation + ChaCha20-Poly1305 AEAD sealing.
//!
//! Used by search_db for encrypting the local extension database at rest.
//! The master key itself is held by Android Keystore; this module never stores it.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
const SEAL_VERSION: u8 = 1;

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("ciphertext too short")]
    Short,
    #[error("unsupported version {0}")]
    Version(u8),
    #[error("authentication failed")]
    Auth,
}

/// PBKDF2-HMAC-SHA256 with a 32-byte output. Implemented locally so the Android
/// build does not depend on a C-backed TLS stack for key derivation.
pub fn derive_key(password: &[u8], salt: &[u8], iterations: u32) -> [u8; KEY_LEN] {
    let iterations = iterations.max(1);
    let mut mac = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC accepts any key length");
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u = mac.finalize().into_bytes();
    let mut t = u;
    for _ in 1..iterations {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(password).expect("HMAC accepts any key length");
        mac.update(&u);
        u = mac.finalize().into_bytes();
        for (a, b) in t.iter_mut().zip(u.iter()) {
            *a ^= *b;
        }
    }
    let mut out = [0u8; KEY_LEN];
    out.copy_from_slice(&t[..KEY_LEN]);
    out
}

/// SHA-256 digest.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(bytes);
    let d = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&d);
    out
}

/// Hex-encode a byte slice (lowercase).
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Constant-time byte comparison (avoids leaking match length via timing).
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Encrypt with an explicit 32-byte key. Output layout: `version(1) || nonce(12) || ciphertext+tag`.
pub fn seal(key: &[u8; KEY_LEN], plaintext: &[u8]) -> Vec<u8> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ct = cipher.encrypt(nonce, plaintext).expect("chacha20poly1305 encrypt");
    let mut out = Vec::with_capacity(1 + NONCE_LEN + ct.len());
    out.push(SEAL_VERSION);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    out
}

/// Decrypt a blob produced by [`seal`].
pub fn open(key: &[u8; KEY_LEN], blob: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if blob.len() < 1 + NONCE_LEN {
        return Err(CryptoError::Short);
    }
    if blob[0] != SEAL_VERSION {
        return Err(CryptoError::Version(blob[0]));
    }
    let nonce_bytes = &blob[1..1 + NONCE_LEN];
    let ct = &blob[1 + NONCE_LEN..];
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher.decrypt(nonce, ct).map_err(|_| CryptoError::Auth)
}

/// Password-protected seal: stores a random salt and PBKDF2 parameters alongside the ciphertext.
/// Layout: `salt(16) || iterations(4, BE) || seal(key, plaintext)`. The derived key is not stored.
pub fn seal_with_password(password: &[u8], plaintext: &[u8], iterations: u32) -> Vec<u8> {
    let mut salt = [0u8; SALT_LEN];
    rand::thread_rng().fill_bytes(&mut salt);
    let key = derive_key(password, &salt, iterations);
    let sealed = seal(&key, plaintext);
    let mut out = Vec::with_capacity(SALT_LEN + 4 + sealed.len());
    out.extend_from_slice(&salt);
    out.extend_from_slice(&iterations.to_be_bytes());
    out.extend_from_slice(&sealed);
    out
}

/// Inverse of [`seal_with_password`].
pub fn open_with_password(password: &[u8], blob: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if blob.len() < SALT_LEN + 4 {
        return Err(CryptoError::Short);
    }
    let salt = &blob[..SALT_LEN];
    let iterations = u32::from_be_bytes(blob[SALT_LEN..SALT_LEN + 4].try_into().unwrap());
    let key = derive_key(password, salt, iterations);
    open(&key, &blob[SALT_LEN + 4..])
}

#[cfg(test)]
mod tests {
    use super::*;

    // PBKDF2-HMAC-SHA256 known vectors.
    #[test]
    fn pbkdf2_vectors() {
        let k1 = derive_key(b"password", b"salt", 1);
        assert_eq!(
            to_hex(&k1),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        let k2 = derive_key(b"password", b"salt", 2);
        assert_eq!(
            to_hex(&k2),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
    }

    #[test]
    fn seal_roundtrip() {
        let key = [7u8; KEY_LEN];
        let msg = b"the quick brown fox";
        let blob = seal(&key, msg);
        assert_ne!(&blob[1..], msg.as_slice());
        assert_eq!(open(&key, &blob).unwrap(), msg);
    }

    #[test]
    fn wrong_key_fails() {
        let blob = seal(&[1u8; KEY_LEN], b"secret");
        assert!(matches!(open(&[2u8; KEY_LEN], &blob), Err(CryptoError::Auth)));
    }

    #[test]
    fn tamper_detected() {
        let key = [9u8; KEY_LEN];
        let mut blob = seal(&key, b"important");
        let last = blob.len() - 1;
        blob[last] ^= 0xff;
        assert!(matches!(open(&key, &blob), Err(CryptoError::Auth)));
    }

    #[test]
    fn password_roundtrip() {
        let blob = seal_with_password(b"hunter2", b"backup payload", 1000);
        assert_eq!(open_with_password(b"hunter2", &blob).unwrap(), b"backup payload");
        assert!(open_with_password(b"wrong", &blob).is_err());
    }

    #[test]
    fn ct_eq_works() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"ab"));
    }

    #[test]
    fn sha256_known() {
        assert_eq!(
            to_hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

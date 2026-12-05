//! search_db: encrypted local full-text index backing anti-delete history, edit history,
//! hidden chats and `.morowbackup`. Encrypted at rest with ChaCha20-Poly1305 (see [`crypto`]).

use crate::crypto::{self, KEY_LEN};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Doc {
    pub id: u64,
    /// Logical bucket: "deleted", "edit", "hidden", "backup", ...
    pub kind: String,
    pub text: String,
    pub tags: Vec<String>,
    pub ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: u64,
    pub kind: String,
    pub text: String,
    pub score: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("crypto: {0}")]
    Crypto(#[from] crypto::CryptoError),
    #[error("decode: {0}")]
    Decode(String),
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Persist {
    next_id: u64,
    docs: Vec<Doc>,
}

/// In-memory authoritative store; persistence is explicit via [`SearchDb::save`] / [`SearchDb::load`].
#[derive(Debug, Default)]
pub struct SearchDb {
    docs: BTreeMap<u64, Doc>,
    index: HashMap<String, HashSet<u64>>,
    next_id: u64,
}

/// Split text into lowercase alphanumeric tokens.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            for lc in c.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            toks.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    toks
}

impl SearchDb {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.docs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    fn index_doc(&mut self, id: u64, doc: &Doc) {
        let mut seen: HashSet<String> = HashSet::new();
        for tok in tokenize(&doc.text)
            .into_iter()
            .chain(doc.kind_tokens())
        {
            if seen.insert(tok.clone()) {
                self.index.entry(tok).or_default().insert(id);
            }
        }
    }

    fn unindex_doc(&mut self, id: u64, doc: &Doc) {
        for tok in tokenize(&doc.text)
            .into_iter()
            .chain(doc.kind_tokens())
            .collect::<HashSet<_>>()
        {
            if let Some(set) = self.index.get_mut(&tok) {
                set.remove(&id);
                if set.is_empty() {
                    self.index.remove(&tok);
                }
            }
        }
    }

    /// Insert a document and return its auto-assigned id.
    pub fn insert(&mut self, kind: impl Into<String>, text: impl Into<String>, tags: Vec<String>, ts: i64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let doc = Doc {
            id,
            kind: kind.into(),
            text: text.into(),
            tags,
            ts,
        };
        self.index_doc(id, &doc);
        self.docs.insert(id, doc);
        id
    }

    pub fn get(&self, id: u64) -> Option<&Doc> {
        self.docs.get(&id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        if let Some(doc) = self.docs.remove(&id) {
            self.unindex_doc(id, &doc);
            true
        } else {
            false
        }
    }

    /// Remove all documents of a given kind. Returns count removed.
    pub fn remove_kind(&mut self, kind: &str) -> usize {
        let ids: Vec<u64> = self
            .docs
            .values()
            .filter(|d| d.kind == kind)
            .map(|d| d.id)
            .collect();
        for id in &ids {
            self.remove(*id);
        }
        ids.len()
    }

    /// Search with AND semantics across query tokens, ranked by term frequency then recency.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let terms = tokenize(query);
        if terms.is_empty() {
            return Vec::new();
        }
        // Intersect posting lists.
        let mut candidates: Option<HashSet<u64>> = None;
        for term in &terms {
            let set = match self.index.get(term) {
                Some(s) => s.clone(),
                None => return Vec::new(),
            };
            candidates = Some(match candidates {
                None => set,
                Some(acc) => acc.intersection(&set).copied().collect(),
            });
        }
        let candidates = candidates.unwrap_or_default();
        let mut hits: Vec<SearchHit> = candidates
            .into_iter()
            .filter_map(|id| self.docs.get(&id))
            .map(|doc| {
                let lower = doc.text.to_lowercase();
                let score: u32 = terms
                    .iter()
                    .map(|t| lower.matches(t.as_str()).count() as u32)
                    .sum();
                SearchHit {
                    id: doc.id,
                    kind: doc.kind.clone(),
                    text: doc.text.clone(),
                    score,
                }
            })
            .collect();
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
        hits.truncate(limit);
        hits
    }

    /// Serialize + encrypt the entire database under `key`.
    pub fn save(&self, key: &[u8; KEY_LEN]) -> Vec<u8> {
        let persist = Persist {
            next_id: self.next_id,
            docs: self.docs.values().cloned().collect(),
        };
        let json = serde_json::to_vec(&persist).expect("serialize search db");
        crypto::seal(key, &json)
    }

    /// Decrypt + deserialize a database blob, rebuilding the inverted index.
    pub fn load(key: &[u8; KEY_LEN], blob: &[u8]) -> Result<Self, DbError> {
        let json = crypto::open(key, blob)?;
        let persist: Persist =
            serde_json::from_slice(&json).map_err(|e| DbError::Decode(e.to_string()))?;
        let mut db = SearchDb {
            next_id: persist.next_id,
            ..Default::default()
        };
        for doc in persist.docs {
            db.index_doc(doc.id, &doc);
            db.docs.insert(doc.id, doc);
        }
        Ok(db)
    }
}

impl Doc {
    fn kind_tokens(&self) -> impl Iterator<Item = String> + '_ {
        let mut v = vec![self.kind.to_lowercase()];
        v.extend(self.tags.iter().map(|t| t.to_lowercase()));
        v.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SearchDb {
        let mut db = SearchDb::new();
        db.insert("deleted", "Hello World from Alice", vec!["chat:1".into()], 1);
        db.insert("deleted", "Another world message", vec!["chat:2".into()], 2);
        db.insert("edit", "unrelated text", vec![], 3);
        db
    }

    #[test]
    fn tokenize_basic() {
        assert_eq!(tokenize("Hello, WORLD! 42"), vec!["hello", "world", "42"]);
        assert_eq!(tokenize("Привет Мир"), vec!["привет", "мир"]);
    }

    #[test]
    fn and_search() {
        let db = sample();
        let hits = db.search("hello world", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, 0);
    }

    #[test]
    fn search_by_kind() {
        let db = sample();
        let hits = db.search("edit", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, "edit");
    }

    #[test]
    fn delete_updates_index() {
        let mut db = sample();
        assert!(db.remove(0));
        assert!(db.search("hello", 10).is_empty());
        assert_eq!(db.len(), 2);
    }

    #[test]
    fn remove_kind() {
        let mut db = sample();
        assert_eq!(db.remove_kind("deleted"), 2);
        assert_eq!(db.len(), 1);
    }

    #[test]
    fn persistence_roundtrip_and_encrypted_at_rest() {
        let key = [3u8; KEY_LEN];
        let mut db = sample();
        db.insert("hidden", "top secret chat title", vec![], 9);
        let blob = db.save(&key);
        // Plaintext must not be recoverable from the ciphertext.
        assert!(!blob.windows(b"top secret".len()).any(|w| w == b"top secret"));
        let restored = SearchDb::load(&key, &blob).unwrap();
        assert_eq!(restored.len(), db.len());
        let hits = restored.search("secret", 10);
        assert_eq!(hits.len(), 1);
        // next_id continues after reload.
        let mut restored = restored;
        assert_eq!(restored.insert("x", "y", vec![], 0), db.next_id);
    }

    #[test]
    fn load_wrong_key_fails() {
        let blob = sample().save(&[1u8; KEY_LEN]);
        assert!(SearchDb::load(&[2u8; KEY_LEN], &blob).is_err());
    }
}

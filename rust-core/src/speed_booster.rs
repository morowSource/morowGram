//! speed_booster: parallel chunked transfer engine used by the download/upload booster.
//!
//! The engine partitions a byte range into chunks and transfers them concurrently via rayon.
//! Transport is abstracted through closures so the same scheduler drives HTTP ranges, uploads
//! and in-memory streams.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoostLevel {
    Standard,
    Fast,
    Extreme,
}

impl BoostLevel {
    /// Suggested concurrency for each profile.
    pub fn threads(self) -> usize {
        match self {
            BoostLevel::Standard => 2,
            BoostLevel::Fast => 4,
            BoostLevel::Extreme => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pub index: usize,
    pub offset: u64,
    pub len: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum TransferError {
    #[error("read failed at {offset} (+{len}): {msg}")]
    Read { offset: u64, len: u64, msg: String },
    #[error("write failed at {offset}: {msg}")]
    Write { offset: u64, msg: String },
    #[error("size mismatch: expected {expected} bytes, got {got}")]
    SizeMismatch { expected: u64, got: u64 },
}

/// Split `total` bytes into at most `threads` contiguous, non-overlapping chunks covering [0,total).
pub fn plan_chunks(total: u64, threads: usize) -> Vec<Chunk> {
    if total == 0 {
        return Vec::new();
    }
    let threads = threads.max(1) as u64;
    let n = threads.min(total);
    let base = total / n;
    let rem = total % n;
    let mut chunks = Vec::with_capacity(n as usize);
    let mut offset = 0u64;
    for i in 0..n {
        // Distribute the remainder across the first `rem` chunks.
        let len = base + if (i as u64) < rem { 1 } else { 0 };
        chunks.push(Chunk {
            index: i as usize,
            offset,
            len,
        });
        offset += len;
    }
    chunks
}

/// Run a chunked transfer. `read(offset, len)` produces bytes for a chunk, `write(offset, data)`
/// stores them. Chunks are processed in parallel; the first error aborts the operation.
pub fn transfer<R, W>(
    total: u64,
    threads: usize,
    read: R,
    write: W,
) -> Result<u64, TransferError>
where
    R: Fn(u64, u64) -> Result<Vec<u8>, String> + Sync,
    W: Fn(u64, &[u8]) -> Result<(), String> + Sync,
{
    let chunks = plan_chunks(total, threads);
    let results: Vec<Result<u64, TransferError>> = chunks
        .par_iter()
        .map(|chunk| {
            let data = read(chunk.offset, chunk.len).map_err(|msg| TransferError::Read {
                offset: chunk.offset,
                len: chunk.len,
                msg,
            })?;
            if data.len() as u64 != chunk.len {
                return Err(TransferError::SizeMismatch {
                    expected: chunk.len,
                    got: data.len() as u64,
                });
            }
            write(chunk.offset, &data).map_err(|msg| TransferError::Write {
                offset: chunk.offset,
                msg,
            })?;
            Ok(chunk.len)
        })
        .collect();

    let mut transferred = 0u64;
    for r in results {
        transferred += r?;
    }
    Ok(transferred)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn plan_covers_range() {
        let chunks = plan_chunks(1000, 4);
        assert_eq!(chunks.len(), 4);
        let mut expected = 0;
        for c in &chunks {
            assert_eq!(c.offset, expected);
            expected += c.len;
        }
        assert_eq!(expected, 1000);
    }

    #[test]
    fn plan_handles_small_total() {
        let chunks = plan_chunks(3, 8);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.len == 1));
    }

    #[test]
    fn plan_empty() {
        assert!(plan_chunks(0, 4).is_empty());
    }

    #[test]
    fn transfer_roundtrip() {
        let src: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        let sink = Mutex::new(vec![0u8; src.len()]);
        let n = transfer(
            src.len() as u64,
            8,
            |off, len| Ok(src[off as usize..(off + len) as usize].to_vec()),
            |off, data| {
                let mut s = sink.lock().unwrap();
                s[off as usize..off as usize + data.len()].copy_from_slice(data);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(n, 10_000);
        assert_eq!(&*sink.lock().unwrap(), &src);
    }

    #[test]
    fn transfer_propagates_read_error() {
        let res = transfer(
            100,
            2,
            |_off, _len| Err("boom".to_string()),
            |_o, _d| Ok(()),
        );
        assert!(matches!(res, Err(TransferError::Read { .. })));
    }

    #[test]
    fn boost_levels_ordered() {
        assert!(BoostLevel::Standard.threads() < BoostLevel::Fast.threads());
        assert!(BoostLevel::Fast.threads() < BoostLevel::Extreme.threads());
    }
}

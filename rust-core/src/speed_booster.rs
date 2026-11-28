use rayon::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedBoostMode {
    Standard = 0,
    Fast = 1,
    Extreme = 2,
}

impl SpeedBoostMode {
    pub fn from_int(v: i32) -> Self {
        match v {
            1 => Self::Fast,
            2 => Self::Extreme,
            _ => Self::Standard,
        }
    }

    pub fn parallel_streams(self) -> usize {
        match self {
            Self::Standard => 2,
            Self::Fast => 4,
            Self::Extreme => 8,
        }
    }

    pub fn chunk_size_bytes(self) -> usize {
        match self {
            Self::Standard => 256 * 1024,
            Self::Fast => 512 * 1024,
            Self::Extreme => 1024 * 1024,
        }
    }

    pub fn preload_window_mb(self) -> usize {
        match self {
            Self::Standard => 4,
            Self::Fast => 12,
            Self::Extreme => 32,
        }
    }
}

/// Compute BLAKE3 hashes for chunks in parallel using Rayon.
pub fn parallel_chunk_hashes(data: &[u8], chunk_size: usize) -> Vec<[u8; 32]> {
    let size = chunk_size.max(1024);
    data.par_chunks(size)
        .map(|chunk| *blake3::hash(chunk).as_bytes())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_speed_boost_modes() {
        assert_eq!(SpeedBoostMode::from_int(0).parallel_streams(), 2);
        assert_eq!(SpeedBoostMode::from_int(1).parallel_streams(), 4);
        assert_eq!(SpeedBoostMode::from_int(2).parallel_streams(), 8);
        assert_eq!(SpeedBoostMode::Extreme.preload_window_mb(), 32);
    }

    #[test]
    fn test_parallel_chunk_hashes() {
        let buf = vec![0xABu8; 4096];
        let hashes = parallel_chunk_hashes(&buf, 2048);
        assert_eq!(hashes.len(), 2);
        assert_eq!(hashes[0], hashes[1]);
    }
}

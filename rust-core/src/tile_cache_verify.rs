use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Compute lowercase hex SHA-256 of a file (used for plugin/store verification).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16384];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn tile_cache_path(base_dir: &Path, provider: &str, z: u32, x: u32, y: u32) -> PathBuf {
    let safe_provider: String = provider
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    base_dir
        .join(if safe_provider.is_empty() { "osm" } else { &safe_provider })
        .join(z.to_string())
        .join(x.to_string())
        .join(format!("{}.png", y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_cache_path_sanitizes() {
        let p = tile_cache_path(Path::new("/cache"), "osm/../../etc", 12, 100, 200);
        assert!(p.to_string_lossy().contains("osmetc"));
    }
}

//! Adaptive network chunking, retry backoff, and HTTP status classification policy.

/// Network connection quality tier reported by the platform connectivity monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionKind {
    Wifi,
    Cellular4G,
    Cellular3G,
    Slow,
}

/// Deterministic 64-bit mixing function (SplitMix64 finalizer) for jitter derivation.
#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Computes the optimal transfer chunk size in bytes for the given connection kind
/// and measured round-trip time (`rtt_ms`).
///
/// Chunk sizes are powers of two ranging from 16 KiB on slow/high-latency links
/// up to 1 MiB on low-latency Wi-Fi links, monotonically decreasing as RTT rises.
pub fn optimal_chunk_size_bytes(kind: ConnectionKind, rtt_ms: u32) -> usize {
    const KIB: usize = 1024;
    match kind {
        ConnectionKind::Wifi => match rtt_ms {
            0..=30 => 1024 * KIB,
            31..=80 => 512 * KIB,
            81..=200 => 256 * KIB,
            _ => 128 * KIB,
        },
        ConnectionKind::Cellular4G => match rtt_ms {
            0..=50 => 512 * KIB,
            51..=120 => 256 * KIB,
            121..=300 => 128 * KIB,
            _ => 64 * KIB,
        },
        ConnectionKind::Cellular3G => match rtt_ms {
            0..=100 => 128 * KIB,
            101..=250 => 64 * KIB,
            _ => 32 * KIB,
        },
        ConnectionKind::Slow => match rtt_ms {
            0..=200 => 32 * KIB,
            _ => 16 * KIB,
        },
    }
}

/// Computes capped exponential backoff in milliseconds with deterministic jitter.
///
/// For `attempt`, the nominal delay is `min(base_ms * 2^attempt, max_ms)` using
/// saturating arithmetic. Deterministic jitter in `[0.75 * capped, capped]` is then
/// applied so retries never exceed `max_ms` and cannot overflow for any inputs.
pub fn retry_backoff_ms(attempt: u32, base_ms: u64, max_ms: u64) -> u64 {
    if base_ms == 0 || max_ms == 0 {
        return 0;
    }

    let capped = match 1u64.checked_shl(attempt) {
        Some(factor) => base_ms.saturating_mul(factor).min(max_ms),
        None => max_ms,
    };

    let jitter_span = capped / 4;
    if jitter_span == 0 {
        return capped;
    }

    let floor = capped - jitter_span;
    let seed = splitmix64(
        (attempt as u64)
            ^ base_ms.rotate_left(17)
            ^ max_ms.rotate_left(41),
    );
    let offset = seed % (jitter_span + 1);
    floor + offset
}

/// Classifies whether an HTTP response status code represents a transient failure
/// that should be retried.
///
/// Retries `408` (Request Timeout), `425` (Too Early), `429` (Too Many Requests),
/// and transient `5xx` server errors (`500..=599` excluding permanent `501` and `505`).
pub fn classify_http_retryable(status_code: u16) -> bool {
    match status_code {
        408 | 425 | 429 => true,
        501 | 505 => false,
        500..=599 => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_optimal_chunk_size_tiers_and_bounds() {
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Wifi, 10), 1024 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Wifi, 50), 512 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Wifi, 150), 256 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Wifi, 500), 128 * 1024);

        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular4G, 25), 512 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular4G, 100), 256 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular4G, 250), 128 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular4G, 600), 64 * 1024);

        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular3G, 80), 128 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular3G, 200), 64 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Cellular3G, 400), 32 * 1024);

        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Slow, 100), 32 * 1024);
        assert_eq!(optimal_chunk_size_bytes(ConnectionKind::Slow, 1000), 16 * 1024);
    }

    #[test]
    fn test_optimal_chunk_size_monotonicity() {
        let kinds = [
            ConnectionKind::Wifi,
            ConnectionKind::Cellular4G,
            ConnectionKind::Cellular3G,
            ConnectionKind::Slow,
        ];
        let rtts = [0, 15, 30, 31, 50, 80, 100, 120, 200, 250, 300, 500, u32::MAX];

        for &kind in &kinds {
            for pair in rtts.windows(2) {
                let c_fast = optimal_chunk_size_bytes(kind, pair[0]);
                let c_slow = optimal_chunk_size_bytes(kind, pair[1]);
                assert!(
                    c_fast >= c_slow,
                    "chunk size must not increase with RTT for {:?}: {} -> {} vs {} -> {}",
                    kind,
                    pair[0],
                    c_fast,
                    pair[1],
                    c_slow
                );
                assert!(c_slow.is_power_of_two());
                assert!(c_slow >= 16 * 1024);
            }
        }

        for &rtt in &rtts {
            let wifi = optimal_chunk_size_bytes(ConnectionKind::Wifi, rtt);
            let lte = optimal_chunk_size_bytes(ConnectionKind::Cellular4G, rtt);
            let g3 = optimal_chunk_size_bytes(ConnectionKind::Cellular3G, rtt);
            let slow = optimal_chunk_size_bytes(ConnectionKind::Slow, rtt);
            assert!(wifi >= lte && lte >= g3 && g3 >= slow);
        }
    }

    #[test]
    fn test_retry_backoff_exponential_growth_and_cap() {
        let base = 100;
        let max = 2_000;

        let d0 = retry_backoff_ms(0, base, max);
        let d1 = retry_backoff_ms(1, base, max);
        let d2 = retry_backoff_ms(2, base, max);
        let d3 = retry_backoff_ms(3, base, max);

        assert!((75..=100).contains(&d0), "d0={}", d0);
        assert!((150..=200).contains(&d1), "d1={}", d1);
        assert!((300..=400).contains(&d2), "d2={}", d2);
        assert!((600..=800).contains(&d3), "d3={}", d3);

        for attempt in 4..20 {
            let d = retry_backoff_ms(attempt, base, max);
            assert!((1500..=2000).contains(&d), "attempt {}: d={}", attempt, d);
        }
    }

    #[test]
    fn test_retry_backoff_determinism_and_jitter_spread() {
        for attempt in 0..15 {
            assert_eq!(
                retry_backoff_ms(attempt, 200, 5_000),
                retry_backoff_ms(attempt, 200, 5_000)
            );
        }

        // At saturation, different attempts produce varied deterministic jitter values.
        let saturated: Vec<u64> = (10..20)
            .map(|a| retry_backoff_ms(a, 200, 10_000))
            .collect();
        let first = saturated[0];
        assert!(saturated.iter().any(|&v| v != first));
    }

    #[test]
    fn test_retry_backoff_edge_cases() {
        assert_eq!(retry_backoff_ms(0, 0, 1000), 0);
        assert_eq!(retry_backoff_ms(3, 100, 0), 0);
        assert_eq!(retry_backoff_ms(0, 0, 0), 0);

        // base_ms > max_ms must still respect max_ms cap.
        let d = retry_backoff_ms(0, 5_000, 1_000);
        assert!((750..=1_000).contains(&d), "d={}", d);

        // Small values where jitter_span == 0.
        assert_eq!(retry_backoff_ms(0, 1, 10), 1);
        assert_eq!(retry_backoff_ms(1, 1, 10), 2);
        assert_eq!(retry_backoff_ms(0, 3, 10), 3);

        // Extreme shift & u64::MAX must not overflow or panic.
        let huge = retry_backoff_ms(64, 1_000, 60_000);
        assert!((45_000..=60_000).contains(&huge));

        let max_attempt = retry_backoff_ms(u32::MAX, u64::MAX, u64::MAX);
        assert!(max_attempt >= u64::MAX - (u64::MAX / 4));
    }

    #[test]
    fn test_classify_http_retryable() {
        // Retryable statuses
        for code in [408, 425, 429, 500, 502, 503, 504, 507, 520, 524, 599] {
            assert!(classify_http_retryable(code), "expected {} retryable", code);
        }

        // Non-retryable statuses
        for code in [
            0, 100, 200, 201, 204, 206, 301, 302, 304, 400, 401, 403, 404, 405, 409, 410, 413,
            415, 422, 451, 501, 505, 600,
        ] {
            assert!(
                !classify_http_retryable(code),
                "expected {} non-retryable",
                code
            );
        }
    }
}

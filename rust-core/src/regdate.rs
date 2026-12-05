//! regdate: approximate Telegram account registration date from a numeric user ID.
//!
//! User IDs were issued roughly sequentially for years, so the numeric magnitude maps
//! monotonically to a registration period. This is an estimate (the TZ calls it "approximate"),
//! interpolated in log10(id) space between published milestone anchors.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RegDate {
    /// Approximate registration time, Unix seconds.
    pub unix: i64,
    pub confidence: Confidence,
}

// (id, unix_seconds) milestone anchors, roughly corresponding to public registration history.
const ANCHORS: &[(f64, i64)] = &[
    (1_000.0, 1_375_315_200),         // 2013-08-01
    (100_000.0, 1_385_856_000),       // 2013-12-01
    (1_000_000.0, 1_401_580_800),     // 2014-06-01
    (10_000_000.0, 1_443_657_600),    // 2015-10-01
    (50_000_000.0, 1_496_275_200),    // 2017-06-01
    (100_000_000.0, 1_527_811_200),   // 2018-06-01
    (300_000_000.0, 1_590_969_600),   // 2020-06-01
    (500_000_000.0, 1_622_505_600),   // 2021-06-01
    (1_000_000_000.0, 1_654_041_600), // 2022-06-01
    (2_000_000_000.0, 1_685_577_600), // 2023-06-01
    (5_000_000_000.0, 1_717_200_000), // 2024-06-01
    (8_000_000_000.0, 1_748_736_000), // 2025-06-01
];

/// Estimate the registration time for a numeric user ID. Returns `None` for non-positive IDs.
pub fn estimate(id: i64) -> Option<RegDate> {
    if id <= 0 {
        return None;
    }
    let x = (id as f64).log10();
    let first = ANCHORS[0];
    let last = ANCHORS[ANCHORS.len() - 1];
    let x_first = first.0.log10();
    let x_last = last.0.log10();

    let unix = if x <= x_first {
        first.1
    } else if x >= x_last {
        // Extrapolate linearly beyond the last anchor (about 1 year per 0.1 in log10 here).
        let slope = (last.1 - ANCHORS[ANCHORS.len() - 2].1)
            as f64
            / (x_last - ANCHORS[ANCHORS.len() - 2].0.log10());
        last.1 + ((x - x_last) * slope) as i64
    } else {
        let mut result = first.1;
        for w in ANCHORS.windows(2) {
            let (id0, t0) = w[0];
            let (id1, t1) = (w[1].0, w[1].1);
            let l0 = id0.log10();
            let l1 = id1.log10();
            if x >= l0 && x <= l1 {
                let frac = if (l1 - l0).abs() < f64::EPSILON {
                    0.0
                } else {
                    (x - l0) / (l1 - l0)
                };
                result = t0 + ((t1 - t0) as f64 * frac) as i64;
                break;
            }
        }
        result
    };

    let confidence = if id < 100_000_000 {
        Confidence::High
    } else if id < 1_000_000_000 {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    Some(RegDate { unix, confidence })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_ids() {
        assert!(estimate(0).is_none());
        assert!(estimate(-5).is_none());
    }

    #[test]
    fn monotonic() {
        let mut prev = 0;
        for id in [1_000i64, 1_000_000, 50_000_000, 300_000_000, 1_000_000_000, 5_000_000_000] {
            let d = estimate(id).unwrap();
            assert!(d.unix >= prev, "not monotonic at {id}");
            prev = d.unix;
        }
    }

    #[test]
    fn known_milestone() {
        // 1e9 sits at the 2022-06-01 anchor.
        let d = estimate(1_000_000_000).unwrap();
        assert_eq!(d.unix, 1_654_041_600);
        assert_eq!(d.confidence, Confidence::Low);
    }

    #[test]
    fn early_ids_high_confidence() {
        let d = estimate(1_234_567).unwrap();
        assert_eq!(d.confidence, Confidence::High);
        // Around mid-2014.
        assert!(d.unix > 1_401_580_800 && d.unix < 1_443_657_600);
    }
}

use std::collections::HashSet;

/// Budgeting configuration for sticker and media cache eviction policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheBudget {
    /// Maximum allowed total cache size in bytes when eviction is active.
    pub max_bytes: u64,
    /// Optional cap on recent sticker count when `unlimited_recent_stickers` is false.
    pub max_recent_stickers: Option<usize>,
    /// Mirrors morowGram's `unlimitedRecentStickers` setting; when true, recent
    /// stickers are neither count-capped nor evicted by byte budget.
    pub unlimited_recent_stickers: bool,
}

impl CacheBudget {
    /// Creates a standard bounded cache budget.
    pub const fn new(max_bytes: u64, max_recent_stickers: Option<usize>) -> Self {
        Self {
            max_bytes,
            max_recent_stickers,
            unlimited_recent_stickers: false,
        }
    }

    /// Creates a budget with `unlimitedRecentStickers` enabled.
    pub const fn unlimited(max_bytes: u64) -> Self {
        Self {
            max_bytes,
            max_recent_stickers: None,
            unlimited_recent_stickers: true,
        }
    }
}

/// Metadata for a single cached sticker or media item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaCacheEntry {
    pub id: i64,
    pub size_bytes: u64,
    pub last_used_ts: u64,
    pub pinned: bool,
}

/// Resulting eviction plan produced by [`plan_cache_eviction`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionPlan {
    /// IDs selected for removal in least-recently-used order.
    pub evict_ids: Vec<i64>,
    /// IDs retained in the cache (pinned entries first-class preserved, unpinned kept).
    pub kept_ids: Vec<i64>,
    /// Total bytes reclaimed by removing `evict_ids`.
    pub reclaimed_bytes: u128,
    /// Total bytes remaining in the cache after eviction.
    pub remaining_bytes: u128,
}

/// Computes the ordered list of entry IDs to evict (least-recently-used first)
/// so the remaining cache entries fit within `max_bytes`.
///
/// Each entry tuple is `(id, size_bytes, last_used_ts)`.
/// When `unlimited_pinned` is `true` (e.g. `unlimitedRecentStickers` enabled),
/// eviction is bypassed and an empty vector is returned.
///
/// Ties in `last_used_ts` are broken deterministically by ascending `id`.
pub fn compute_eviction_ids(
    entries: &[(i64, u64, u64)],
    max_bytes: u64,
    unlimited_pinned: bool,
) -> Vec<i64> {
    if unlimited_pinned || entries.is_empty() {
        return Vec::new();
    }

    let max_budget = u128::from(max_bytes);
    let mut total_bytes: u128 = entries
        .iter()
        .map(|&(_, size_bytes, _)| u128::from(size_bytes))
        .sum();

    if total_bytes <= max_budget {
        return Vec::new();
    }

    let mut sorted: Vec<(i64, u64, u64)> = entries.to_vec();
    sorted.sort_unstable_by_key(|&(id, _, last_used_ts)| (last_used_ts, id));

    let mut evicted = Vec::new();
    for (id, size_bytes, _) in sorted {
        if total_bytes <= max_budget {
            break;
        }
        evicted.push(id);
        total_bytes -= u128::from(size_bytes);
    }

    evicted
}

/// Deduplicates `ids` while preserving first-seen order, optionally capping
/// the result to at most `limit` unique IDs.
pub fn dedup_recent_ids(ids: &[i64], limit: Option<usize>) -> Vec<i64> {
    if matches!(limit, Some(0)) || ids.is_empty() {
        return Vec::new();
    }

    let max_len = limit.unwrap_or(ids.len());
    let reserve = max_len.min(ids.len());
    let mut seen = HashSet::with_capacity(reserve);
    let mut result = Vec::with_capacity(reserve);

    for &id in ids {
        if seen.insert(id) {
            result.push(id);
            if result.len() == max_len {
                break;
            }
        }
    }

    result
}

/// Plans cache eviction for mixed pinned and unpinned media/sticker entries.
///
/// Pinned entries are never evicted. If `budget.unlimited_recent_stickers` is `true`,
/// no entries are evicted regardless of `budget.max_bytes`. Otherwise, unpinned
/// entries are evicted in `(last_used_ts, id)` ascending order until
/// `remaining_bytes <= budget.max_bytes` or no unpinned entries remain.
pub fn plan_cache_eviction(entries: &[MediaCacheEntry], budget: CacheBudget) -> EvictionPlan {
    let total_bytes: u128 = entries.iter().map(|e| u128::from(e.size_bytes)).sum();
    let max_budget = u128::from(budget.max_bytes);

    if budget.unlimited_recent_stickers || total_bytes <= max_budget || entries.is_empty() {
        return EvictionPlan {
            evict_ids: Vec::new(),
            kept_ids: entries.iter().map(|e| e.id).collect(),
            reclaimed_bytes: 0,
            remaining_bytes: total_bytes,
        };
    }

    let mut unpinned: Vec<&MediaCacheEntry> = entries.iter().filter(|e| !e.pinned).collect();
    unpinned.sort_unstable_by_key(|e| (e.last_used_ts, e.id));

    let mut remaining_bytes = total_bytes;
    let mut reclaimed_bytes: u128 = 0;
    let mut evict_ids = Vec::new();
    let mut evicted_set = HashSet::new();

    for entry in unpinned {
        if remaining_bytes <= max_budget {
            break;
        }
        evict_ids.push(entry.id);
        evicted_set.insert(entry.id);
        let sz = u128::from(entry.size_bytes);
        remaining_bytes -= sz;
        reclaimed_bytes += sz;
    }

    // Preserve original ordering for kept entries; if duplicate IDs exist across
    // pinned/unpinned, pinned entries are always retained.
    let mut kept_ids = Vec::with_capacity(entries.len().saturating_sub(evict_ids.len()));
    for entry in entries {
        if entry.pinned || !evicted_set.contains(&entry.id) {
            kept_ids.push(entry.id);
        }
    }

    EvictionPlan {
        evict_ids,
        kept_ids,
        reclaimed_bytes,
        remaining_bytes,
    }
}

/// Updates a most-recently-used sticker list by optionally promoting `new_id`
/// to the front, deduplicating in first-seen order, and applying the budget's
/// recent-sticker count limit unless `budget.unlimited_recent_stickers` is `true`.
pub fn apply_recent_sticker_policy(
    recent_ids: &[i64],
    new_id: Option<i64>,
    budget: CacheBudget,
) -> Vec<i64> {
    let limit = if budget.unlimited_recent_stickers {
        None
    } else {
        budget.max_recent_stickers
    };

    if matches!(limit, Some(0)) {
        return Vec::new();
    }

    match new_id {
        Some(id) => {
            let mut combined = Vec::with_capacity(recent_ids.len() + 1);
            combined.push(id);
            combined.extend_from_slice(recent_ids);
            dedup_recent_ids(&combined, limit)
        }
        None => dedup_recent_ids(recent_ids, limit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_eviction_ids_empty_and_within_budget() {
        assert_eq!(compute_eviction_ids(&[], 1024, false), Vec::<i64>::new());
        let entries = [(1, 200, 10), (2, 300, 20), (3, 500, 30)];
        assert_eq!(compute_eviction_ids(&entries, 1000, false), Vec::<i64>::new());
        assert_eq!(compute_eviction_ids(&entries, 2000, false), Vec::<i64>::new());
    }

    #[test]
    fn test_compute_eviction_ids_unlimited_pinned_bypass() {
        let entries = [(1, 500, 10), (2, 600, 20), (3, 700, 30)];
        assert_eq!(compute_eviction_ids(&entries, 0, true), Vec::<i64>::new());
        assert_eq!(compute_eviction_ids(&entries, 100, true), Vec::<i64>::new());
    }

    #[test]
    fn test_compute_eviction_ids_lru_order_and_exact_fit() {
        // Unsorted input timestamps
        let entries = [
            (103, 400, 300),
            (101, 300, 100),
            (104, 250, 400),
            (102, 350, 200),
        ];
        // Total = 1300, max = 650 -> must evict 101 (300) and 102 (350) -> remaining 650.
        let evicted = compute_eviction_ids(&entries, 650, false);
        assert_eq!(evicted, vec![101, 102]);
    }

    #[test]
    fn test_compute_eviction_ids_deterministic_tie_breaking() {
        let entries = [(30, 300, 50), (10, 300, 50), (20, 300, 50), (40, 200, 60)];
        // Total = 1100, max = 500 -> need to reclaim at least 600.
        // All three at ts=50 tie; sorted by id ascending -> 10, 20 evicted (600 reclaimed).
        let evicted = compute_eviction_ids(&entries, 500, false);
        assert_eq!(evicted, vec![10, 20]);
    }

    #[test]
    fn test_compute_eviction_ids_zero_budget_and_large_u64_sum() {
        let entries = [
            (1, u64::MAX / 2, 1),
            (2, u64::MAX / 2, 2),
            (3, u64::MAX / 2, 3),
        ];
        // Total exceeds u64::MAX, handled safely via u128.
        let evicted = compute_eviction_ids(&entries, u64::MAX / 2, false);
        assert_eq!(evicted, vec![1, 2]);

        let zero_budget = [(1, 10, 5), (2, 0, 10)];
        assert_eq!(compute_eviction_ids(&zero_budget, 0, false), vec![1]);

        let all_zero_bytes = [(1, 0, 5), (2, 0, 10)];
        assert_eq!(compute_eviction_ids(&all_zero_bytes, 0, false), Vec::<i64>::new());
    }

    #[test]
    fn test_dedup_recent_ids_preserves_first_seen_order() {
        let ids = [10, 20, 10, 30, 20, 40, 30, 50];
        assert_eq!(dedup_recent_ids(&ids, None), vec![10, 20, 30, 40, 50]);
    }

    #[test]
    fn test_dedup_recent_ids_respects_limits_and_edge_cases() {
        assert_eq!(dedup_recent_ids(&[], None), Vec::<i64>::new());
        assert_eq!(dedup_recent_ids(&[], Some(5)), Vec::<i64>::new());
        assert_eq!(dedup_recent_ids(&[1, 2, 3], Some(0)), Vec::<i64>::new());

        // Duplicates before unique items must not cause premature truncation.
        assert_eq!(dedup_recent_ids(&[1, 1, 1, 2, 3, 2], Some(2)), vec![1, 2]);
        assert_eq!(dedup_recent_ids(&[7, 7, 7], Some(10)), vec![7]);

        // Supports negative and boundary i64 IDs.
        assert_eq!(
            dedup_recent_ids(&[-100, 0, -100, i64::MIN, i64::MAX, 0], None),
            vec![-100, 0, i64::MIN, i64::MAX]
        );
    }

    #[test]
    fn test_plan_cache_eviction_respects_pinned_and_unlimited() {
        let entries = [
            MediaCacheEntry {
                id: 1,
                size_bytes: 500,
                last_used_ts: 10,
                pinned: true,
            },
            MediaCacheEntry {
                id: 2,
                size_bytes: 400,
                last_used_ts: 20,
                pinned: false,
            },
            MediaCacheEntry {
                id: 3,
                size_bytes: 300,
                last_used_ts: 30,
                pinned: false,
            },
        ];

        // Budget 800: entry 1 is pinned (oldest), so entry 2 (unpinned, oldest unpinned) is evicted.
        let plan = plan_cache_eviction(&entries, CacheBudget::new(800, Some(20)));
        assert_eq!(plan.evict_ids, vec![2]);
        assert_eq!(plan.kept_ids, vec![1, 3]);
        assert_eq!(plan.reclaimed_bytes, 400);
        assert_eq!(plan.remaining_bytes, 800);

        // Budget too small even after evicting all unpinned: pinned entry still kept.
        let tight = plan_cache_eviction(&entries, CacheBudget::new(200, Some(20)));
        assert_eq!(tight.evict_ids, vec![2, 3]);
        assert_eq!(tight.kept_ids, vec![1]);
        assert_eq!(tight.reclaimed_bytes, 700);
        assert_eq!(tight.remaining_bytes, 500);

        // unlimitedRecentStickers disables eviction completely.
        let unlimited = plan_cache_eviction(&entries, CacheBudget::unlimited(100));
        assert!(unlimited.evict_ids.is_empty());
        assert_eq!(unlimited.kept_ids, vec![1, 2, 3]);
        assert_eq!(unlimited.reclaimed_bytes, 0);
        assert_eq!(unlimited.remaining_bytes, 1200);
    }

    #[test]
    fn test_apply_recent_sticker_policy_bounded_and_unlimited() {
        let initial = [10, 20, 30, 40];

        // Bounded: promotes 30 to front, deduplicates, caps at 3.
        let bounded = CacheBudget::new(1024, Some(3));
        assert_eq!(
            apply_recent_sticker_policy(&initial, Some(30), bounded),
            vec![30, 10, 20]
        );

        // Zero cap clears recent stickers.
        let zero_cap = CacheBudget::new(1024, Some(0));
        assert_eq!(
            apply_recent_sticker_policy(&initial, Some(99), zero_cap),
            Vec::<i64>::new()
        );

        // Unlimited: keeps all unique stickers even if max_recent_stickers would have been smaller.
        let unlimited = CacheBudget::unlimited(1024);
        assert_eq!(
            apply_recent_sticker_policy(&initial, Some(50), unlimited),
            vec![50, 10, 20, 30, 40]
        );
        assert_eq!(
            apply_recent_sticker_policy(&[1, 2, 1, 3], None, unlimited),
            vec![1, 2, 3]
        );
    }
}

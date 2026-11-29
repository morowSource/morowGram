//! Fast fuzzy settings search and ranking engine for `FGSettingsSearch`.
//!
//! Provides Unicode-safe, case-insensitive scoring and ranking across setting
//! titles and subtitles with strict tier ordering:
//! exact match > exact prefix > word boundary > substring > multi-token split > ordered subsequence.

/// A searchable settings item borrowed from the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchEntry<'a> {
    pub id: i32,
    pub title: &'a str,
    pub subtitle: &'a str,
}

const SCORE_EXACT_MATCH: i32 = 10_000;
const SCORE_PREFIX_BASE: i32 = 8_000;
const SCORE_WORD_BOUNDARY_BASE: i32 = 6_000;
const SCORE_SUBSTRING_BASE: i32 = 4_000;
const SCORE_SUBSEQ_MIN: i32 = 200;
const SCORE_SUBSEQ_MAX: i32 = 2_200;

struct PreparedQuery {
    full: Vec<char>,
    tokens: Vec<Vec<char>>,
}

impl PreparedQuery {
    fn new(query: &str) -> Self {
        let mut full = Vec::with_capacity(query.len());
        let mut tokens: Vec<Vec<char>> = Vec::new();
        let mut current_token: Vec<char> = Vec::new();

        for ch in query.chars() {
            if ch.is_whitespace() {
                if !current_token.is_empty() {
                    if !full.is_empty() {
                        full.push(' ');
                    }
                    full.extend_from_slice(&current_token);
                    tokens.push(std::mem::take(&mut current_token));
                }
            } else {
                for lower in ch.to_lowercase() {
                    current_token.push(lower);
                }
            }
        }

        if !current_token.is_empty() {
            if !full.is_empty() {
                full.push(' ');
            }
            full.extend_from_slice(&current_token);
            tokens.push(current_token);
        }

        Self { full, tokens }
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.full.is_empty()
    }
}

#[inline]
fn normalize_into(text: &str, buf: &mut Vec<char>) {
    buf.clear();
    buf.reserve(text.len());
    for ch in text.chars() {
        for lower in ch.to_lowercase() {
            buf.push(lower);
        }
    }
}

#[inline]
fn is_word_start(text: &[char], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    text[idx].is_alphanumeric() && !text[idx - 1].is_alphanumeric()
}

fn is_subsequence(q: &[char], text: &[char]) -> bool {
    if q.is_empty() {
        return false;
    }
    if q.len() > text.len() {
        return false;
    }
    let mut qi = 0;
    for &tc in text {
        if tc == q[qi] {
            qi += 1;
            if qi == q.len() {
                return true;
            }
        }
    }
    false
}

fn score_subsequence_alignment(text: &[char], indices: &[usize]) -> i32 {
    let m = indices.len() as i64;
    let first = indices[0];
    let last = indices[indices.len() - 1];
    let span = (last - first + 1) as i64;

    let mut consec = 0i64;
    let mut boundaries = 0i64;

    for (i, &idx) in indices.iter().enumerate() {
        if is_word_start(text, idx) {
            boundaries += 1;
        }
        if i > 0 && idx == indices[i - 1] + 1 {
            consec += 1;
        }
    }

    let consec_ratio = if m > 1 { (consec * 1000) / (m - 1) } else { 0 };
    let boundary_ratio = (boundaries * 1000) / m;
    let density_ratio = (m * 1000) / span;
    let early_bonus = 200 - (first.min(200) as i64);

    let raw = 200 + (consec_ratio * 700 + boundary_ratio * 650 + density_ratio * 450) / 1000 + early_bonus;
    raw.clamp(SCORE_SUBSEQ_MIN as i64, SCORE_SUBSEQ_MAX as i64) as i32
}

fn score_subsequence(q: &[char], text: &[char]) -> i32 {
    if q.len() < 2 || !is_subsequence(q, text) {
        return 0;
    }

    let max_starts = 32usize;
    let mut starts_checked = 0usize;
    let mut best = 0i32;
    let mut indices = Vec::with_capacity(q.len());
    let use_smart_step = q.len() <= 32 && text.len() <= 256;

    for start in 0..=text.len() - q.len() {
        if text[start] != q[0] {
            continue;
        }
        starts_checked += 1;
        if starts_checked > max_starts {
            break;
        }

        indices.clear();
        indices.push(start);
        let mut pos = start + 1;
        let mut ok = true;

        for qi in 1..q.len() {
            let target = q[qi];
            let rem = q.len() - 1 - qi;
            let search_end = text.len() - rem;

            if pos >= search_end {
                ok = false;
                break;
            }

            if text[pos] == target {
                indices.push(pos);
                pos += 1;
                continue;
            }

            let mut first_hit: Option<usize> = None;
            let mut wb_hit: Option<usize> = None;

            for idx in pos..search_end {
                if text[idx] == target {
                    if first_hit.is_none() {
                        first_hit = Some(idx);
                        if !use_smart_step {
                            break;
                        }
                    }
                    if is_word_start(text, idx) {
                        wb_hit = Some(idx);
                        break;
                    }
                }
            }

            let chosen = match (wb_hit, first_hit) {
                (Some(wb), Some(fh)) if wb != fh => {
                    if is_subsequence(&q[qi + 1..], &text[wb + 1..]) {
                        wb
                    } else {
                        fh
                    }
                }
                (_, Some(fh)) => fh,
                _ => {
                    ok = false;
                    break;
                }
            };

            indices.push(chosen);
            pos = chosen + 1;
        }

        if ok && indices.len() == q.len() {
            let candidate = score_subsequence_alignment(text, &indices);
            if candidate > best {
                best = candidate;
            }
        }
    }

    best
}

/// Scores a single normalized query slice against a single normalized field.
fn score_field(q: &[char], text: &[char]) -> i32 {
    let m = q.len();
    let n = text.len();
    if m == 0 || m > n {
        return 0;
    }

    if text == q {
        return SCORE_EXACT_MATCH;
    }

    let extra_len_penalty = (n - m).min(500) as i32;
    if &text[..m] == q {
        return SCORE_PREFIX_BASE - extra_len_penalty;
    }

    let mut first_substring: Option<usize> = None;
    for i in 1..=(n - m) {
        if &text[i..i + m] == q {
            if is_word_start(text, i) {
                let penalty = (i.min(300) + (n - m).min(200)) as i32;
                return SCORE_WORD_BOUNDARY_BASE - penalty;
            }
            if first_substring.is_none() {
                first_substring = Some(i);
            }
        }
    }

    if let Some(i) = first_substring {
        let penalty = (i.min(300) + (n - m).min(200)) as i32;
        return SCORE_SUBSTRING_BASE - penalty;
    }

    score_subsequence(q, text)
}

fn score_prepared(
    pq: &PreparedQuery,
    title: &str,
    subtitle: &str,
    title_buf: &mut Vec<char>,
    sub_buf: &mut Vec<char>,
) -> i32 {
    if pq.is_empty() {
        return 0;
    }

    normalize_into(title, title_buf);
    normalize_into(subtitle, sub_buf);

    let title_full = score_field(&pq.full, title_buf);
    let sub_full = if sub_buf.is_empty() {
        0
    } else {
        score_field(&pq.full, sub_buf)
    };

    let mut best = combine_title_subtitle(title_full, sub_full);

    // For multi-word queries, allow matching all tokens across title and subtitle.
    // Scaled below single-field contiguous substring matches so contiguous matches always win.
    if pq.tokens.len() > 1 && best < SCORE_SUBSTRING_BASE - 500 {
        let mut token_sum: i64 = 0;
        let mut all_matched = true;

        for tok in &pq.tokens {
            let ts = score_field(tok, title_buf);
            let ss = if sub_buf.is_empty() {
                0
            } else {
                score_field(tok, sub_buf)
            };
            let tok_best = combine_title_subtitle(ts, ss);
            if tok_best == 0 {
                all_matched = false;
                break;
            }
            token_sum += tok_best as i64;
        }

        if all_matched {
            let avg = token_sum / (pq.tokens.len() as i64);
            let multi_score = ((avg * 45) / 100).clamp(1, 3_400) as i32;
            if multi_score > best {
                best = multi_score;
            }
        }
    }

    best
}

#[inline]
fn combine_title_subtitle(title_score: i32, sub_score: i32) -> i32 {
    let weighted_sub = sub_score / 3;
    if title_score > 0 && weighted_sub > 0 {
        title_score + (weighted_sub / 10)
    } else {
        title_score.max(weighted_sub)
    }
}

/// Computes a case-insensitive Unicode-safe relevance score for `query` against `title` and `subtitle`.
///
/// Returns `0` when the query is empty or does not match. Higher scores indicate better matches,
/// ordered strictly as: exact prefix > word boundary > substring > ordered subsequence,
/// with title matches weighted above subtitle matches.
pub fn score_match(query: &str, title: &str, subtitle: &str) -> i32 {
    let pq = PreparedQuery::new(query);
    if pq.is_empty() {
        return 0;
    }
    let mut title_buf = Vec::new();
    let mut sub_buf = Vec::new();
    score_prepared(&pq, title, subtitle, &mut title_buf, &mut sub_buf)
}

/// Ranks `entries` matching `query` and returns up to `limit` `(id, score)` pairs sorted descending.
///
/// Entries with a score of `0` are excluded. Ties in score are broken deterministically by `id` ascending.
pub fn rank_entries<'a>(query: &str, entries: &[SearchEntry<'a>], limit: usize) -> Vec<(i32, i32)> {
    if limit == 0 || entries.is_empty() {
        return Vec::new();
    }

    let pq = PreparedQuery::new(query);
    if pq.is_empty() {
        return Vec::new();
    }

    let mut title_buf = Vec::new();
    let mut sub_buf = Vec::new();
    let mut scored = Vec::with_capacity(entries.len().min(64));

    for entry in entries {
        let s = score_prepared(&pq, entry.title, entry.subtitle, &mut title_buf, &mut sub_buf);
        if s > 0 {
            scored.push((entry.id, s));
        }
    }

    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.truncate(limit);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_ordering_latin() {
        let exact = score_match("ghost", "Ghost", "");
        let prefix = score_match("ghost", "Ghost Mode", "");
        let word_boundary = score_match("ghost", "Enable Ghost Mode", "");
        let substring = score_match("ghost", "Myghosty Mode", "");
        let subsequence = score_match("ghost", "Go Home Or Stay Today", "");

        assert!(exact > prefix, "exact ({exact}) > prefix ({prefix})");
        assert!(prefix > word_boundary, "prefix ({prefix}) > word_boundary ({word_boundary})");
        assert!(word_boundary > substring, "word_boundary ({word_boundary}) > substring ({substring})");
        assert!(substring > subsequence, "substring ({substring}) > subsequence ({subsequence})");
        assert!(subsequence > 0, "subsequence ({subsequence}) > 0");
    }

    #[test]
    fn tier_ordering_cyrillic() {
        let exact = score_match("приватность", "Приватность", "");
        let prefix = score_match("приват", "Приватность и безопасность", "");
        let word_boundary = score_match("приват", "Настройки приватности", "");
        let substring = score_match("приват", "Суперприватность", "");
        let subsequence = score_match("прт", "Приватность", "");

        assert!(exact > prefix, "exact ({exact}) > prefix ({prefix})");
        assert!(prefix > word_boundary, "prefix ({prefix}) > word_boundary ({word_boundary})");
        assert!(word_boundary > substring, "word_boundary ({word_boundary}) > substring ({substring})");
        assert!(substring > subsequence, "substring ({substring}) > subsequence ({subsequence})");
        assert!(subsequence > 0, "subsequence ({subsequence}) > 0");
    }

    #[test]
    fn case_insensitive_cyrillic_and_yo() {
        let s1 = score_match("ТЁМНАЯ", "Тёмная тема", "Оформление интерфейса");
        let s2 = score_match("тёмная", "ТЁМНАЯ ТЕМА", "");
        assert!(s1 > 7_000);
        assert!(s2 > 7_000);

        let mixed = score_match("наст", "НАСТРОЙКИ ЧАТОВ", "");
        assert!(mixed > 7_000);
    }

    #[test]
    fn title_weighted_above_subtitle() {
        let in_title = score_match("proxy", "Proxy Settings", "Configure network");
        let in_subtitle = score_match("proxy", "Network Settings", "Proxy and MTProto");
        assert!(in_title > in_subtitle, "title ({in_title}) > subtitle ({in_subtitle})");
        assert!(in_subtitle > 0);
    }

    #[test]
    fn prefers_word_boundary_occurrence_over_earlier_substring() {
        let wb_later = score_match("app", "Snap App", "");
        let sub_only = score_match("app", "Snappy", "");
        assert!(
            wb_later > sub_only,
            "later word boundary ({wb_later}) > substring only ({sub_only})"
        );
    }

    #[test]
    fn prefers_tighter_word_start_subsequence() {
        let good = score_match("gm", "Ghost Mode", "");
        let loose = score_match("gm", "Background Theme", "");
        assert!(good > loose, "tight word-start ({good}) > loose mid-word ({loose})");
    }

    #[test]
    fn multi_word_query_matches_across_title_and_subtitle() {
        let entries = [
            SearchEntry {
                id: 1,
                title: "Ghost Mode",
                subtitle: "Hide online and read status",
            },
            SearchEntry {
                id: 2,
                title: "Hide Status",
                subtitle: "Online visibility options",
            },
            SearchEntry {
                id: 3,
                title: "Chat Folders",
                subtitle: "Organize dialogs",
            },
        ];

        let res = rank_entries("hide online", &entries, 10);
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].0, 1);
        assert_eq!(res[1].0, 2);
    }

    #[test]
    fn empty_and_whitespace_queries_return_zero_and_empty() {
        assert_eq!(score_match("", "Privacy", "Subtitle"), 0);
        assert_eq!(score_match("   \t\n ", "Privacy", "Subtitle"), 0);
        assert_eq!(score_match("abc", "", ""), 0);

        let entries = [SearchEntry {
            id: 1,
            title: "Privacy",
            subtitle: "Settings",
        }];
        assert!(rank_entries("", &entries, 5).is_empty());
        assert!(rank_entries("   ", &entries, 5).is_empty());
        assert!(rank_entries("priv", &entries, 0).is_empty());
    }

    #[test]
    fn unicode_emoji_and_punctuation_word_boundaries() {
        let s_emoji_prefix = score_match("👻", "👻 Ghost Mode", "");
        let s_word_after_punct = score_match("delete", "Anti-Delete Messages", "");
        let s_word_after_emoji = score_match("ghost", "👻Ghost Mode", "");
        assert!(s_emoji_prefix > 7_000);
        assert!(s_word_after_punct > 5_000);
        assert!(s_word_after_emoji > 5_000);
    }

    #[test]
    fn unicode_multi_char_lowercase_safety() {
        // Turkish capital I with dot above ('İ') expands to 2 chars on to_lowercase().
        let score = score_match("i\u{307}let", "İletişim", "Ayarlar");
        assert!(score > 7_000);
    }

    #[test]
    fn rank_entries_sorts_descending_and_respects_limit() {
        let entries = [
            SearchEntry {
                id: 10,
                title: "Скрытый режим",
                subtitle: "Невидимка и приватность",
            },
            SearchEntry {
                id: 20,
                title: "Невидимка",
                subtitle: "Скрытие онлайна",
            },
            SearchEntry {
                id: 30,
                title: "Оформление",
                subtitle: "Темы и цвета",
            },
            SearchEntry {
                id: 40,
                title: "Суперневидимка",
                subtitle: "",
            },
            SearchEntry {
                id: 50,
                title: "Privacy",
                subtitle: "Невидимка для групп",
            },
        ];

        let ranked_all = rank_entries("невидим", &entries, 10);
        assert_eq!(ranked_all.len(), 4);
        assert_eq!(ranked_all[0].0, 20); // exact prefix in title
        assert_eq!(ranked_all[1].0, 40); // substring in title
        assert_eq!(ranked_all[2].0, 50); // prefix in shorter subtitle
        assert_eq!(ranked_all[3].0, 10); // prefix in longer subtitle

        for w in ranked_all.windows(2) {
            assert!(w[0].1 >= w[1].1);
        }

        let top2 = rank_entries("невидим", &entries, 2);
        assert_eq!(top2.len(), 2);
        assert_eq!(top2[0].0, 20);
        assert_eq!(top2[1].0, 40);
    }

    #[test]
    fn deterministic_tie_breaking_by_id() {
        let entries = [
            SearchEntry {
                id: 42,
                title: "Notifications",
                subtitle: "",
            },
            SearchEntry {
                id: 7,
                title: "Notifications",
                subtitle: "",
            },
        ];
        let ranked = rank_entries("notifications", &entries, 10);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0], (7, SCORE_EXACT_MATCH));
        assert_eq!(ranked[1], (42, SCORE_EXACT_MATCH));
    }

    #[test]
    fn mixed_cyrillic_and_latin_search() {
        let entries = [
            SearchEntry {
                id: 1,
                title: "Proxy / Прокси",
                subtitle: "MTProto и SOCKS5",
            },
            SearchEntry {
                id: 2,
                title: "morowGram Ghost Mode",
                subtitle: "Режим призрака",
            },
            SearchEntry {
                id: 3,
                title: "Резервная копия .morowbackup",
                subtitle: "Шифрование ChaCha20",
            },
        ];

        let r_latin = rank_entries("mtproto", &entries, 5);
        assert_eq!(r_latin.len(), 1);
        assert_eq!(r_latin[0].0, 1);

        let r_cyrillic = rank_entries("призрака", &entries, 5);
        assert_eq!(r_cyrillic.len(), 1);
        assert_eq!(r_cyrillic[0].0, 2);

        let r_mixed = rank_entries("копия morowbackup", &entries, 5);
        assert_eq!(r_mixed.len(), 1);
        assert_eq!(r_mixed[0].0, 3);
    }
}

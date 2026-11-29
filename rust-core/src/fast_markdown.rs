/// Entity kind constants matching Telegram formatting entity types.
pub const ENTITY_BOLD: u8 = 0;
pub const ENTITY_ITALIC: u8 = 1;
pub const ENTITY_CODE: u8 = 2;
pub const ENTITY_SPOILER: u8 = 3;
pub const ENTITY_STRIKE: u8 = 4;
pub const ENTITY_LINK: u8 = 5;

/// Maximum nesting depth tracked on the stack without heap allocation.
const MAX_OPEN_STACK: usize = 64;

/// Byte-range span for a parsed Telegram formatting entity.
///
/// `start` and `end` are UTF-8 byte offsets `[start..end)` of the entity's text content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntitySpan {
    pub kind: u8,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy)]
struct OpenFrame {
    kind: u8,
    inner_start: usize,
}

#[derive(Clone, Copy)]
struct ActiveClose {
    idx: usize,
    close_start: usize,
    close_end: usize,
}

#[inline]
fn paired_marker_kind(byte: u8) -> Option<u8> {
    match byte {
        b'*' => Some(ENTITY_BOLD),
        b'_' => Some(ENTITY_ITALIC),
        b'|' => Some(ENTITY_SPOILER),
        b'~' => Some(ENTITY_STRIKE),
        _ => None,
    }
}

#[inline]
fn open_marker_len(kind: u8) -> usize {
    match kind {
        ENTITY_CODE | ENTITY_LINK => 1,
        _ => 2,
    }
}

/// Find the end byte offset (past the closing `')'`) of a `(url)` segment starting right after `'('`.
///
/// Supports balanced parentheses inside URLs (e.g. Wikipedia links) and rejects empty URLs
/// or URLs containing ASCII whitespace (`' '`, `'\t'`, `'\n'`, `'\r'`).
#[inline]
fn find_link_url_end(bytes: &[u8], url_start: usize) -> Option<usize> {
    let mut depth: usize = 1;
    let mut i = url_start;
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\n' | b'\r' => return None,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return if i > url_start { Some(i + 1) } else { None };
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[inline]
fn close_marker_end(bytes: &[u8], span: &EntitySpan) -> usize {
    let end = span.end as usize;
    match span.kind {
        ENTITY_CODE => end + 1,
        ENTITY_LINK => find_link_url_end(bytes, end + 2).unwrap_or(end + 2),
        _ => end + 2,
    }
}

/// Remove `idx` and all frames above it, plus any unclosed outer `ENTITY_LINK` frames below `idx`
/// so links never nest inside links.
#[inline]
fn pop_link_and_invalidate_outer(stack: &mut [OpenFrame; MAX_OPEN_STACK], idx: usize) -> usize {
    let mut write = 0;
    let mut read = 0;
    while read < idx {
        if stack[read].kind != ENTITY_LINK {
            stack[write] = stack[read];
            write += 1;
        }
        read += 1;
    }
    write
}

#[inline]
fn handle_paired_marker(
    stack: &mut [OpenFrame; MAX_OPEN_STACK],
    stack_len: &mut usize,
    kind: u8,
    pos: usize,
    spans: &mut Vec<EntitySpan>,
) -> usize {
    let mut search = *stack_len;
    while search > 0 {
        search -= 1;
        if stack[search].kind == kind {
            let inner_start = stack[search].inner_start;
            *stack_len = search;
            if pos > inner_start {
                spans.push(EntitySpan {
                    kind,
                    start: inner_start as u32,
                    end: pos as u32,
                });
            }
            return pos + 2;
        }
    }

    if *stack_len < MAX_OPEN_STACK {
        stack[*stack_len] = OpenFrame {
            kind,
            inner_start: pos + 2,
        };
        *stack_len += 1;
    }
    pos + 2
}

/// Scan `input` at the byte level and return all valid Telegram markdown entity spans.
///
/// Returned `start` and `end` offsets are UTF-8 byte indices into `input` covering the inner
/// formatted text (or link display text for `[text](url)`), ordered by `(start, Reverse(end))`.
/// Unclosed markers are ignored and never produce entities.
pub fn parse_markdown_spans(input: &str) -> Vec<EntitySpan> {
    let len = input.len().min(u32::MAX as usize);
    let bytes = &input.as_bytes()[..len];

    let mut spans = Vec::new();
    let mut stack = [OpenFrame {
        kind: 0,
        inner_start: 0,
    }; MAX_OPEN_STACK];
    let mut stack_len: usize = 0;

    let mut pos: usize = 0;
    while pos < len {
        let b = bytes[pos];
        if let Some(kind) = paired_marker_kind(b) {
            if pos + 1 < len && bytes[pos + 1] == b {
                pos = handle_paired_marker(&mut stack, &mut stack_len, kind, pos, &mut spans);
                continue;
            }
            pos += 1;
            continue;
        }

        match b {
            b'`' => {
                let mut close = pos + 1;
                while close < len && bytes[close] != b'`' {
                    close += 1;
                }
                if close < len {
                    if close > pos + 1 {
                        spans.push(EntitySpan {
                            kind: ENTITY_CODE,
                            start: (pos + 1) as u32,
                            end: close as u32,
                        });
                    }
                    pos = close + 1;
                } else {
                    pos += 1;
                }
            }
            b'[' => {
                if stack_len < MAX_OPEN_STACK {
                    stack[stack_len] = OpenFrame {
                        kind: ENTITY_LINK,
                        inner_start: pos + 1,
                    };
                    stack_len += 1;
                }
                pos += 1;
            }
            b']' => {
                if pos + 1 < len && bytes[pos + 1] == b'(' {
                    if let Some(url_end) = find_link_url_end(bytes, pos + 2) {
                        let mut search = stack_len;
                        let mut matched_idx = None;
                        while search > 0 {
                            search -= 1;
                            if stack[search].kind == ENTITY_LINK {
                                matched_idx = Some(search);
                                break;
                            }
                        }

                        if let Some(idx) = matched_idx {
                            let inner_start = stack[idx].inner_start;
                            if pos > inner_start {
                                spans.push(EntitySpan {
                                    kind: ENTITY_LINK,
                                    start: inner_start as u32,
                                    end: pos as u32,
                                });
                                stack_len = pop_link_and_invalidate_outer(&mut stack, idx);
                                pos = url_end;
                                continue;
                            } else {
                                stack_len = idx;
                                pos += 1;
                                continue;
                            }
                        }
                    }
                }

                if stack_len > 0 && stack[stack_len - 1].kind == ENTITY_LINK {
                    stack_len -= 1;
                }
                pos += 1;
            }
            _ => pos += 1,
        }
    }

    spans.sort_unstable_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| b.end.cmp(&a.end))
            .then_with(|| a.kind.cmp(&b.kind))
    });
    spans
}

/// Strip matched markdown formatting markers from `input` and return `(plain_text, entities)`
/// with entity `start`/`end` byte offsets adjusted to `plain_text`.
///
/// Unclosed or malformed markers are preserved literally in `plain_text`.
pub fn strip_markdown_markers(input: &str) -> (String, Vec<EntitySpan>) {
    let mut spans = parse_markdown_spans(input);
    if spans.is_empty() {
        return (input.to_owned(), spans);
    }

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut open_stack = [ActiveClose {
        idx: 0,
        close_start: 0,
        close_end: 0,
    }; MAX_OPEN_STACK];
    let mut stack_len: usize = 0;
    let mut next_idx: usize = 0;
    let mut cursor: usize = 0;

    while next_idx < spans.len() || stack_len > 0 {
        let should_close = if stack_len > 0 {
            if next_idx == spans.len() {
                true
            } else {
                let next_span = &spans[next_idx];
                let next_open = next_span.start as usize - open_marker_len(next_span.kind);
                open_stack[stack_len - 1].close_start <= next_open
            }
        } else {
            false
        };

        if should_close {
            stack_len -= 1;
            let top = open_stack[stack_len];
            if top.close_start > cursor {
                out.push_str(&input[cursor..top.close_start]);
            }
            spans[top.idx].end = out.len() as u32;
            cursor = top.close_end;
        } else {
            let span = &spans[next_idx];
            let inner_start = span.start as usize;
            let open_start = inner_start - open_marker_len(span.kind);
            let close_start = span.end as usize;
            let close_end = close_marker_end(bytes, span);

            if open_start > cursor {
                out.push_str(&input[cursor..open_start]);
            }
            spans[next_idx].start = out.len() as u32;

            open_stack[stack_len] = ActiveClose {
                idx: next_idx,
                close_start,
                close_end,
            };
            stack_len += 1;
            cursor = inner_start;
            next_idx += 1;
        }
    }

    if cursor < input.len() {
        out.push_str(&input[cursor..]);
    }

    (out, spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slice_input<'a>(s: &'a str, span: &EntitySpan) -> &'a str {
        &s[span.start as usize..span.end as usize]
    }

    #[test]
    fn test_plain_text_and_single_chars_untouched() {
        let input = "Plain text with *single*, _snake_case_, |pipe|, ~approx, arr[0] and no entities.";
        assert!(parse_markdown_spans(input).is_empty());
        let (stripped, spans) = strip_markdown_markers(input);
        assert_eq!(stripped, input);
        assert!(spans.is_empty());
    }

    #[test]
    fn test_all_six_entity_kinds_latin() {
        let input = "**bold** __italic__ `code` ||spoiler|| ~~strike~~ [link](https://t.me/test)";
        let raw = parse_markdown_spans(input);
        assert_eq!(raw.len(), 6);
        assert_eq!((raw[0].kind, slice_input(input, &raw[0])), (ENTITY_BOLD, "bold"));
        assert_eq!((raw[1].kind, slice_input(input, &raw[1])), (ENTITY_ITALIC, "italic"));
        assert_eq!((raw[2].kind, slice_input(input, &raw[2])), (ENTITY_CODE, "code"));
        assert_eq!((raw[3].kind, slice_input(input, &raw[3])), (ENTITY_SPOILER, "spoiler"));
        assert_eq!((raw[4].kind, slice_input(input, &raw[4])), (ENTITY_STRIKE, "strike"));
        assert_eq!((raw[5].kind, slice_input(input, &raw[5])), (ENTITY_LINK, "link"));

        let (plain, spans) = strip_markdown_markers(input);
        assert_eq!(plain, "bold italic code spoiler strike link");
        assert_eq!(spans.len(), 6);
        assert_eq!((spans[0].kind, slice_input(&plain, &spans[0])), (0, "bold"));
        assert_eq!((spans[1].kind, slice_input(&plain, &spans[1])), (1, "italic"));
        assert_eq!((spans[2].kind, slice_input(&plain, &spans[2])), (2, "code"));
        assert_eq!((spans[3].kind, slice_input(&plain, &spans[3])), (3, "spoiler"));
        assert_eq!((spans[4].kind, slice_input(&plain, &spans[4])), (4, "strike"));
        assert_eq!((spans[5].kind, slice_input(&plain, &spans[5])), (5, "link"));
    }

    #[test]
    fn test_utf8_cyrillic_latin_and_emoji_offsets() {
        let input = "Привет **мир 🚀**! Это __тест 🦀__ и ||секрет 🔐||, а [ссылка 👉](https://example.org/путь) и `код_ёж`";
        let raw = parse_markdown_spans(input);
        assert_eq!(raw.len(), 5);
        assert_eq!(slice_input(input, &raw[0]), "мир 🚀");
        assert_eq!(slice_input(input, &raw[1]), "тест 🦀");
        assert_eq!(slice_input(input, &raw[2]), "секрет 🔐");
        assert_eq!(slice_input(input, &raw[3]), "ссылка 👉");
        assert_eq!(slice_input(input, &raw[4]), "код_ёж");

        let (plain, spans) = strip_markdown_markers(input);
        assert_eq!(
            plain,
            "Привет мир 🚀! Это тест 🦀 и секрет 🔐, а ссылка 👉 и код_ёж"
        );
        assert_eq!(spans.len(), 5);
        assert_eq!(slice_input(&plain, &spans[0]), "мир 🚀");
        assert_eq!(slice_input(&plain, &spans[1]), "тест 🦀");
        assert_eq!(slice_input(&plain, &spans[2]), "секрет 🔐");
        assert_eq!(slice_input(&plain, &spans[3]), "ссылка 👉");
        assert_eq!(slice_input(&plain, &spans[4]), "код_ёж");

        // Verify exact byte lengths in UTF-8
        assert_eq!(spans[0].end - spans[0].start, "мир 🚀".len() as u32);
        assert_eq!(spans[1].end - spans[1].start, "тест 🦀".len() as u32);
        assert_eq!(spans[3].end - spans[3].start, "ссылка 👉".len() as u32);
    }

    #[test]
    fn test_nested_and_identical_boundary_formatting() {
        let input = "**__~~тройной~~__** и ||**жирный спойлер**||";
        let (plain, spans) = strip_markdown_markers(input);
        assert_eq!(plain, "тройной и жирный спойлер");
        assert_eq!(spans.len(), 5);

        assert_eq!((spans[0].kind, slice_input(&plain, &spans[0])), (ENTITY_BOLD, "тройной"));
        assert_eq!((spans[1].kind, slice_input(&plain, &spans[1])), (ENTITY_ITALIC, "тройной"));
        assert_eq!((spans[2].kind, slice_input(&plain, &spans[2])), (ENTITY_STRIKE, "тройной"));
        assert_eq!(
            (spans[3].kind, slice_input(&plain, &spans[3])),
            (ENTITY_SPOILER, "жирный спойлер")
        );
        assert_eq!(
            (spans[4].kind, slice_input(&plain, &spans[4])),
            (ENTITY_BOLD, "жирный спойлер")
        );
    }

    #[test]
    fn test_links_with_formatting_and_url_special_chars() {
        let input = "[**Важный** __сайт__](https://en.wikipedia.org/wiki/Rust_(programming_language)#__meta__)";
        let (plain, spans) = strip_markdown_markers(input);
        assert_eq!(plain, "Важный сайт");
        assert_eq!(spans.len(), 3);
        assert_eq!((spans[0].kind, slice_input(&plain, &spans[0])), (ENTITY_LINK, "Важный сайт"));
        assert_eq!((spans[1].kind, slice_input(&plain, &spans[1])), (ENTITY_BOLD, "Важный"));
        assert_eq!((spans[2].kind, slice_input(&plain, &spans[2])), (ENTITY_ITALIC, "сайт"));

        let bold_link = "**[click](https://example.com/~user/__x__)**";
        let (plain2, spans2) = strip_markdown_markers(bold_link);
        assert_eq!(plain2, "click");
        assert_eq!(
            spans2,
            vec![
                EntitySpan {
                    kind: ENTITY_BOLD,
                    start: 0,
                    end: 5
                },
                EntitySpan {
                    kind: ENTITY_LINK,
                    start: 0,
                    end: 5
                },
            ]
        );
    }

    #[test]
    fn test_code_suppresses_inner_markdown() {
        let input = "`**не жирный** __не курсив__ ||не спойлер|| [не ссылка](https://t.me)` и **ок**";
        let (plain, spans) = strip_markdown_markers(input);
        assert_eq!(
            plain,
            "**не жирный** __не курсив__ ||не спойлер|| [не ссылка](https://t.me) и ок"
        );
        assert_eq!(spans.len(), 2);
        assert_eq!(
            (spans[0].kind, slice_input(&plain, &spans[0])),
            (
                ENTITY_CODE,
                "**не жирный** __не курсив__ ||не спойлер|| [не ссылка](https://t.me)"
            )
        );
        assert_eq!((spans[1].kind, slice_input(&plain, &spans[1])), (ENTITY_BOLD, "ок"));
    }

    #[test]
    fn test_unclosed_and_malformed_tags() {
        let cases = [
            "**unclosed bold",
            "__unclosed italic",
            "`unclosed code",
            "||unclosed spoiler",
            "~~unclosed strike",
            "[unclosed link",
            "[text](unclosed_url",
            "[](https://empty-text.org)",
            "[empty-url]()",
            "[space in](https://example.com/a b)",
            "[newline in](https://example.com/\npath)",
            "****",
            "____",
            "``",
            "||||",
            "~~~~",
        ];

        for case in cases {
            assert!(
                parse_markdown_spans(case).is_empty(),
                "expected no spans for: {case:?}"
            );
            let (plain, spans) = strip_markdown_markers(case);
            assert_eq!(plain, case);
            assert!(spans.is_empty());
        }
    }

    #[test]
    fn test_mixed_unclosed_outer_with_valid_inner() {
        let input = "**unclosed __valid__ and [link](https://t.me)";
        let (plain, spans) = strip_markdown_markers(input);
        assert_eq!(plain, "**unclosed valid and link");
        assert_eq!(spans.len(), 2);
        assert_eq!((spans[0].kind, slice_input(&plain, &spans[0])), (ENTITY_ITALIC, "valid"));
        assert_eq!((spans[1].kind, slice_input(&plain, &spans[1])), (ENTITY_LINK, "link"));

        // Crossed unclosed inner inside closed outer
        let crossed = "**bold __unclosed** trailing__";
        let (plain2, spans2) = strip_markdown_markers(crossed);
        assert_eq!(plain2, "bold __unclosed trailing__");
        assert_eq!(spans2.len(), 1);
        assert_eq!(
            (spans2[0].kind, slice_input(&plain2, &spans2[0])),
            (ENTITY_BOLD, "bold __unclosed")
        );

        // Unclosed `[` before a real `[text](url)`
        let bracket_prefix = "arr[0 and [реальный](https://t.me)";
        let (plain3, spans3) = strip_markdown_markers(bracket_prefix);
        assert_eq!(plain3, "arr[0 and реальный");
        assert_eq!(spans3.len(), 1);
        assert_eq!((spans3[0].kind, slice_input(&plain3, &spans3[0])), (ENTITY_LINK, "реальный"));
    }

    #[test]
    fn test_adjacent_and_deeply_nested_stress() {
        let adj = "**a****b**`c`||d||~~e~~[f](u)";
        let (plain, spans) = strip_markdown_markers(adj);
        assert_eq!(plain, "abcdef");
        assert_eq!(
            spans,
            vec![
                EntitySpan { kind: ENTITY_BOLD, start: 0, end: 1 },
                EntitySpan { kind: ENTITY_BOLD, start: 1, end: 2 },
                EntitySpan { kind: ENTITY_CODE, start: 2, end: 3 },
                EntitySpan { kind: ENTITY_SPOILER, start: 3, end: 4 },
                EntitySpan { kind: ENTITY_STRIKE, start: 4, end: 5 },
                EntitySpan { kind: ENTITY_LINK, start: 5, end: 6 },
            ]
        );

        // Deep nesting up to MAX_OPEN_STACK and beyond must not panic or corrupt UTF-8
        let nested_34 = format!("{}**__||~~ок~~||__**", "[".repeat(30));
        let (n_plain, n_spans) = strip_markdown_markers(&nested_34);
        assert_eq!(n_plain, format!("{}ок", "[".repeat(30)));
        assert_eq!(n_spans.len(), 4);

        let over_limit = format!("{}**ok**", "[".repeat(80));
        let (deep_plain, _deep_spans) = strip_markdown_markers(&over_limit);
        assert!(deep_plain.contains("ok"));
    }
}

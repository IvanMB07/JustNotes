//! Find and Replace rules (Phase 3, Find & Replace).
//!
//! Every position is an index into the EDIT control's UTF-16 text, so the results can be passed
//! straight to EM_SETSEL. Matching compares Unicode scalar values, so a character outside the
//! Basic Multilingual Plane counts as one character and never matches half of a surrogate pair.
//! Nothing here touches Win32.

/// A range of UTF-16 code units: `start` inclusive, `end` exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Search options chosen in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// Compare letters case-sensitively.
    pub match_case: bool,
    /// Continue from the other end of the document when no match is left in the search direction.
    pub wrap_around: bool,
}

/// Direction of a single search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

/// The result of a Replace All: the span to replace and the text that takes its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceAll {
    pub span: Span,
    pub text: Vec<u16>,
    pub count: usize,
}

/// Find the next match in `direction` from the current selection `anchor`. Forward searches start
/// at the end of the selection; backward searches end at its start. With `wrap_around`, a search
/// that runs out of matches starts again from the other end of the document.
pub fn find(
    text: &[u16],
    query: &[u16],
    anchor: Span,
    direction: Direction,
    options: Options,
) -> Option<Span> {
    let query = query_chars(query)?;
    let spans = match_spans(&decode(text), &query, options.match_case);
    match direction {
        Direction::Forward => spans
            .iter()
            .copied()
            .find(|span| span.start >= anchor.end)
            .or_else(|| {
                options
                    .wrap_around
                    .then(|| spans.first().copied())
                    .flatten()
            }),
        Direction::Backward => spans
            .iter()
            .rev()
            .copied()
            .find(|span| span.end <= anchor.start)
            .or_else(|| options.wrap_around.then(|| spans.last().copied()).flatten()),
    }
}

/// Whether the selection `selection` is exactly one match of `query`.
pub fn selection_matches(text: &[u16], query: &[u16], selection: Span, options: Options) -> bool {
    if selection.start >= selection.end {
        return false;
    }
    let Some(query) = query_chars(query) else {
        return false;
    };
    match_spans(&decode(text), &query, options.match_case).contains(&selection)
}

/// Replace every match of `query` in one pass, left to right and without overlaps. The result
/// covers the first match to the last one, so the caller can replace it with one edit. Returns
/// `None` when there is nothing to replace.
pub fn replace_all(
    text: &[u16],
    query: &[u16],
    replacement: &[u16],
    options: Options,
) -> Option<ReplaceAll> {
    let query = query_chars(query)?;
    let units = decode(text);
    let mut matches = Vec::new();
    let mut at = 0;
    while at + query.len() <= units.len() {
        if matches_at(&units, &query, at, options.match_case) {
            matches.push(span_at(&units, at, query.len()));
            at += query.len();
        } else {
            at += 1;
        }
    }
    let first = *matches.first()?;
    let last = *matches.last()?;
    let mut replaced = Vec::new();
    let mut cursor = first.start;
    for found in &matches {
        replaced.extend_from_slice(&text[cursor..found.start]);
        replaced.extend_from_slice(replacement);
        cursor = found.end;
    }
    Some(ReplaceAll {
        span: Span {
            start: first.start,
            end: last.end,
        },
        text: replaced,
        count: matches.len(),
    })
}

/// One character of the text with its position in UTF-16 units.
#[derive(Debug, Clone, Copy)]
struct Unit {
    ch: char,
    start: usize,
    end: usize,
}

/// Decode UTF-16 into characters with their unit positions. A lone surrogate is one replacement
/// character occupying one unit.
fn decode(text: &[u16]) -> Vec<Unit> {
    let mut units = Vec::with_capacity(text.len());
    let mut position = 0;
    for decoded in char::decode_utf16(text.iter().copied()) {
        let (ch, width) = match decoded {
            Ok(ch) => (ch, ch.len_utf16()),
            Err(_) => (char::REPLACEMENT_CHARACTER, 1),
        };
        units.push(Unit {
            ch,
            start: position,
            end: position + width,
        });
        position += width;
    }
    units
}

/// The characters of a non-empty query.
fn query_chars(query: &[u16]) -> Option<Vec<char>> {
    let chars: Vec<char> = decode(query).iter().map(|unit| unit.ch).collect();
    (!chars.is_empty()).then_some(chars)
}

fn same_char(text: char, query: char, match_case: bool) -> bool {
    text == query || (!match_case && text.to_lowercase().eq(query.to_lowercase()))
}

fn matches_at(units: &[Unit], query: &[char], at: usize, match_case: bool) -> bool {
    at + query.len() <= units.len()
        && query
            .iter()
            .enumerate()
            .all(|(offset, &ch)| same_char(units[at + offset].ch, ch, match_case))
}

fn span_at(units: &[Unit], at: usize, length: usize) -> Span {
    Span {
        start: units[at].start,
        end: units[at + length - 1].end,
    }
}

/// Every match, including overlapping ones, in document order.
fn match_spans(units: &[Unit], query: &[char], match_case: bool) -> Vec<Span> {
    (0..units.len())
        .filter(|&at| matches_at(units, query, at, match_case))
        .map(|at| span_at(units, at, query.len()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{find, replace_all, selection_matches, Direction, Options, ReplaceAll, Span};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn caret(position: usize) -> Span {
        Span {
            start: position,
            end: position,
        }
    }

    fn span(start: usize, end: usize) -> Span {
        Span { start, end }
    }

    const PLAIN: Options = Options {
        match_case: true,
        wrap_around: false,
    };
    const WRAP: Options = Options {
        match_case: true,
        wrap_around: true,
    };
    const IGNORE_CASE: Options = Options {
        match_case: false,
        wrap_around: false,
    };

    #[test]
    fn forward_finds_the_first_match_after_the_anchor() {
        let text = wide("one two one");
        assert_eq!(
            find(&text, &wide("one"), caret(0), Direction::Forward, PLAIN),
            Some(span(0, 3))
        );
        assert_eq!(
            find(&text, &wide("one"), caret(1), Direction::Forward, PLAIN),
            Some(span(8, 11))
        );
    }

    #[test]
    fn forward_skips_the_selected_match_it_started_from() {
        let text = wide("one two one");
        assert_eq!(
            find(&text, &wide("one"), span(0, 3), Direction::Forward, PLAIN),
            Some(span(8, 11))
        );
    }

    #[test]
    fn backward_finds_the_last_match_that_ends_before_the_anchor() {
        let text = wide("one two one");
        assert_eq!(
            find(&text, &wide("one"), caret(11), Direction::Backward, PLAIN),
            Some(span(8, 11))
        );
        assert_eq!(
            find(&text, &wide("one"), span(8, 11), Direction::Backward, PLAIN),
            Some(span(0, 3))
        );
    }

    #[test]
    fn no_match_gives_none_without_wrap() {
        let text = wide("abc");
        assert_eq!(
            find(&text, &wide("z"), caret(0), Direction::Forward, PLAIN),
            None
        );
        assert_eq!(
            find(&text, &wide("z"), caret(3), Direction::Backward, PLAIN),
            None
        );
    }

    #[test]
    fn forward_wraps_to_the_first_match_when_none_follows() {
        let text = wide("one two");
        assert_eq!(
            find(&text, &wide("one"), caret(4), Direction::Forward, WRAP),
            Some(span(0, 3))
        );
        assert_eq!(
            find(&text, &wide("one"), caret(4), Direction::Forward, PLAIN),
            None
        );
    }

    #[test]
    fn backward_wraps_to_the_last_match_when_none_precedes() {
        let text = wide("one two");
        assert_eq!(
            find(&text, &wide("two"), caret(0), Direction::Backward, WRAP),
            Some(span(4, 7))
        );
        assert_eq!(
            find(&text, &wide("two"), caret(0), Direction::Backward, PLAIN),
            None
        );
    }

    #[test]
    fn case_is_ignored_only_when_match_case_is_off() {
        let text = wide("Alpha alpha");
        assert_eq!(
            find(&text, &wide("alpha"), caret(0), Direction::Forward, PLAIN),
            Some(span(6, 11))
        );
        assert_eq!(
            find(
                &text,
                &wide("alpha"),
                caret(0),
                Direction::Forward,
                IGNORE_CASE
            ),
            Some(span(0, 5))
        );
    }

    #[test]
    fn empty_query_matches_nothing() {
        let text = wide("abc");
        assert_eq!(find(&text, &[], caret(0), Direction::Forward, WRAP), None);
        assert_eq!(replace_all(&text, &[], &wide("x"), WRAP), None);
    }

    #[test]
    fn consecutive_matches_are_each_found() {
        let text = wide("aaaa");
        assert_eq!(
            find(&text, &wide("aa"), caret(0), Direction::Forward, PLAIN),
            Some(span(0, 2))
        );
        assert_eq!(
            find(&text, &wide("aa"), span(0, 2), Direction::Forward, PLAIN),
            Some(span(2, 4)),
            "the next search starts at the end of the selected match"
        );
    }

    #[test]
    fn positions_count_utf16_units_for_characters_outside_the_bmp() {
        let text = wide("x\u{1F600}y");
        assert_eq!(text.len(), 4);
        assert_eq!(
            find(&text, &wide("y"), caret(0), Direction::Forward, PLAIN),
            Some(span(3, 4))
        );
        assert_eq!(
            find(
                &text,
                &wide("\u{1F600}"),
                caret(0),
                Direction::Forward,
                PLAIN
            ),
            Some(span(1, 3))
        );
    }

    #[test]
    fn selection_matches_only_an_exact_match() {
        let text = wide("one two");
        assert!(selection_matches(&text, &wide("one"), span(0, 3), PLAIN));
        assert!(!selection_matches(&text, &wide("one"), span(0, 2), PLAIN));
        assert!(!selection_matches(&text, &wide("one"), caret(0), PLAIN));
        assert!(selection_matches(
            &text,
            &wide("ONE"),
            span(0, 3),
            IGNORE_CASE
        ));
        assert!(!selection_matches(&text, &wide("ONE"), span(0, 3), PLAIN));
    }

    #[test]
    fn replace_all_replaces_non_overlapping_matches_left_to_right() {
        let text = wide("aaaa");
        assert_eq!(
            replace_all(&text, &wide("aa"), &wide("b"), PLAIN),
            Some(ReplaceAll {
                span: span(0, 4),
                text: wide("bb"),
                count: 2,
            })
        );
    }

    #[test]
    fn replace_all_handles_consecutive_matches_between_text() {
        let text = wide("abab-ab");
        let result = replace_all(&text, &wide("ab"), &wide("x"), PLAIN).expect("matches");
        assert_eq!(result.count, 3);
        assert_eq!(result.span, span(0, 7));
        assert_eq!(result.text, wide("xx-x"));
    }

    #[test]
    fn replace_all_with_empty_replacement_deletes_the_matches() {
        let text = wide("a-b-c");
        let result = replace_all(&text, &wide("-"), &[], PLAIN).expect("matches");
        assert_eq!(result.span, span(1, 4));
        assert_eq!(result.text, wide("b"));
        assert_eq!(result.count, 2);
    }

    #[test]
    fn replace_all_keeps_special_characters_in_the_replacement() {
        let text = wide("tag");
        let replacement = wide("%s & \"q\"\r\n\u{1F600}");
        let result = replace_all(&text, &wide("tag"), &replacement, PLAIN).expect("matches");
        assert_eq!(result.text, replacement);
    }

    #[test]
    fn replace_all_span_leaves_text_outside_the_matches_alone() {
        let text = wide("keep one end");
        let result = replace_all(&text, &wide("one"), &wide("1"), PLAIN).expect("matches");
        assert_eq!(result.span, span(5, 8));
        assert_eq!(result.text, wide("1"));
    }

    #[test]
    fn replace_all_without_matches_gives_none() {
        let text = wide("abc");
        assert_eq!(replace_all(&text, &wide("z"), &wide("x"), PLAIN), None);
    }
}

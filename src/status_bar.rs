//! Cursor-position calculations for the native status bar.

/// Return the 1-based line and Unicode-scalar column at a UTF-16 caret offset.
///
/// The EDIT control reports offsets in UTF-16 code units. Surrogate pairs are counted as one
/// displayed character, and CRLF is treated as one line break.
pub fn line_column(text: &[u16], caret: usize) -> (usize, usize) {
    let end = caret.min(text.len());
    let mut index = 0;
    let mut line = 1;
    let mut column = 1;

    while index < end {
        match text[index] {
            0x000D => {
                line += 1;
                column = 1;
                index += 1;
                if index < end && text[index] == 0x000A {
                    index += 1;
                }
            }
            0x000A => {
                line += 1;
                column = 1;
                index += 1;
            }
            unit if (0xD800..=0xDBFF).contains(&unit)
                && index + 1 < end
                && (0xDC00..=0xDFFF).contains(&text[index + 1]) =>
            {
                column += 1;
                index += 2;
            }
            _ => {
                column += 1;
                index += 1;
            }
        }
    }

    (line, column)
}

#[cfg(test)]
mod tests {
    use super::line_column;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn empty_text_starts_at_line_one_column_one() {
        assert_eq!(line_column(&[], 0), (1, 1));
    }

    #[test]
    fn counts_columns_and_lines_with_crlf() {
        let text = units("first\r\nsecond");
        assert_eq!(line_column(&text, 0), (1, 1));
        assert_eq!(line_column(&text, 5), (1, 6));
        assert_eq!(line_column(&text, 7), (2, 1));
        assert_eq!(line_column(&text, text.len()), (2, 7));
    }

    #[test]
    fn counts_lf_and_cr_as_line_breaks() {
        let text = units("a\nb\rc");
        assert_eq!(line_column(&text, 2), (2, 1));
        assert_eq!(line_column(&text, 4), (3, 1));
        assert_eq!(line_column(&text, 5), (3, 2));
    }

    #[test]
    fn counts_surrogate_pairs_as_one_column() {
        let text = units("A😀B");
        assert_eq!(line_column(&text, text.len()), (1, 4));
    }

    #[test]
    fn clamps_caret_offsets_beyond_the_text() {
        let text = units("abc");
        assert_eq!(line_column(&text, usize::MAX), (1, 4));
    }
}

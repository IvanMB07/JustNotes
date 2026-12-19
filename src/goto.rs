//! Pure Go to Line rules (Phase 3 B2). No Win32 types.
//!
//! Line numbers are 1-based. Positions are UTF-16 code-unit indices into the text the EDIT
//! control holds. The EDIT control stores documents with CRLF breaks (ADR-0007), and it does not
//! wrap lines (`ES_AUTOHSCROLL`), so a hard line break is exactly CRLF.

use std::fmt;

/// Reasons the user's input is not a line number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineInputError {
    /// The input is empty or only whitespace.
    Empty,
    /// The input contains something other than ASCII digits.
    NotANumber,
    /// The number is zero, or negative.
    NotPositive,
}

/// Reasons a Go to Line request cannot be executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoToLineError {
    Input(LineInputError),
    OutOfRange { requested: usize, total: usize },
}

impl fmt::Display for GoToLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(LineInputError::Empty) => {
                write!(f, "Enter a line number.")
            }
            Self::Input(LineInputError::NotANumber) => {
                write!(f, "Enter a whole number, such as 12.")
            }
            Self::Input(LineInputError::NotPositive) => {
                write!(f, "The line number must be 1 or greater.")
            }
            Self::OutOfRange { requested, total } => write!(
                f,
                "Line {requested} does not exist. The document has {total} lines."
            ),
        }
    }
}

/// Parse user input as a 1-based line number.
///
/// Surrounding whitespace is ignored. Digits too large for `usize` saturate to `usize::MAX`,
/// which is then reported as out of range by [`resolve_line`].
pub fn parse_line_number(input: &str) -> Result<usize, LineInputError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(LineInputError::Empty);
    }
    if trimmed.starts_with('-') {
        return Err(LineInputError::NotPositive);
    }
    if !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(LineInputError::NotANumber);
    }
    let number = match trimmed.parse::<usize>() {
        Ok(number) => number,
        // Only overflow is possible for all-digit input; it is out of range for any document.
        Err(_) => usize::MAX,
    };
    if number == 0 {
        return Err(LineInputError::NotPositive);
    }
    Ok(number)
}

/// Number of lines the EDIT control reports for `units`. An empty text has one line.
pub fn line_count(units: &[u16]) -> usize {
    1 + units.windows(2).filter(|pair| is_crlf(pair)).count()
}

fn is_crlf(pair: &[u16]) -> bool {
    pair[0] == u16::from(b'\r') && pair[1] == u16::from(b'\n')
}

/// UTF-16 index where the 1-based `line` starts, or `None` when the line does not exist.
pub fn line_start(units: &[u16], line: usize) -> Option<usize> {
    if line == 0 {
        return None;
    }
    if line == 1 {
        return Some(0);
    }
    let mut current = 1;
    let mut index = 0;
    while index + 1 < units.len() {
        if is_crlf(&units[index..index + 2]) {
            current += 1;
            if current == line {
                return Some(index + 2);
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    None
}

/// Parse `input` and return the UTF-16 index of the start of that line.
pub fn resolve_line(input: &str, units: &[u16]) -> Result<usize, GoToLineError> {
    let requested = parse_line_number(input).map_err(GoToLineError::Input)?;
    line_start(units, requested).ok_or(GoToLineError::OutOfRange {
        requested,
        total: line_count(units),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    // --- parse_line_number ---

    #[test]
    fn parses_plain_positive_numbers() {
        assert_eq!(parse_line_number("1"), Ok(1));
        assert_eq!(parse_line_number("42"), Ok(42));
    }

    #[test]
    fn ignores_surrounding_whitespace_and_leading_zeros() {
        assert_eq!(parse_line_number("  42  "), Ok(42));
        assert_eq!(parse_line_number("007"), Ok(7));
    }

    #[test]
    fn empty_or_blank_input_is_empty() {
        assert_eq!(parse_line_number(""), Err(LineInputError::Empty));
        assert_eq!(parse_line_number("   "), Err(LineInputError::Empty));
    }

    #[test]
    fn zero_and_negative_numbers_are_not_positive() {
        assert_eq!(parse_line_number("0"), Err(LineInputError::NotPositive));
        assert_eq!(parse_line_number("-0"), Err(LineInputError::NotPositive));
        assert_eq!(parse_line_number("-1"), Err(LineInputError::NotPositive));
    }

    #[test]
    fn non_numeric_input_is_not_a_number() {
        for input in ["abc", "1.5", "1 2", "+3", "1a", "٣"] {
            assert_eq!(
                parse_line_number(input),
                Err(LineInputError::NotANumber),
                "input {input:?}"
            );
        }
    }

    #[test]
    fn digits_beyond_usize_saturate_instead_of_failing() {
        assert_eq!(
            parse_line_number("99999999999999999999999999"),
            Ok(usize::MAX)
        );
    }

    // --- line_count ---

    #[test]
    fn empty_text_has_one_line() {
        assert_eq!(line_count(&[]), 1);
    }

    #[test]
    fn crlf_breaks_start_new_lines() {
        assert_eq!(line_count(&units("a")), 1);
        assert_eq!(line_count(&units("a\r\nb")), 2);
        assert_eq!(line_count(&units("a\r\n")), 2);
        assert_eq!(line_count(&units("\r\n\r\n")), 3);
    }

    #[test]
    fn bare_lf_and_cr_are_not_line_breaks_in_edit() {
        // EDIT text is CRLF-normalized by Document::text_for_edit (ADR-0007), so these never
        // reach this function in practice. They are documented here so the rule is explicit.
        assert_eq!(line_count(&units("a\nb")), 1);
        assert_eq!(line_count(&units("a\rb")), 1);
    }

    #[test]
    fn non_bmp_text_counts_lines_by_code_units() {
        assert_eq!(line_count(&units("😀\r\n😀")), 2);
    }

    // --- line_start ---

    #[test]
    fn first_line_starts_at_zero_even_when_empty() {
        assert_eq!(line_start(&[], 1), Some(0));
        assert_eq!(line_start(&[], 2), None);
    }

    #[test]
    fn line_zero_does_not_exist() {
        assert_eq!(line_start(&units("abc"), 0), None);
    }

    #[test]
    fn starts_are_utf16_indices_after_each_crlf() {
        let text = units("ab\r\ncd\r\nef");
        assert_eq!(line_start(&text, 1), Some(0));
        assert_eq!(line_start(&text, 2), Some(4));
        assert_eq!(line_start(&text, 3), Some(8));
        assert_eq!(line_start(&text, 4), None);
    }

    #[test]
    fn trailing_crlf_creates_an_empty_last_line() {
        let text = units("a\r\n");
        assert_eq!(line_start(&text, 2), Some(3));
        assert_eq!(line_start(&text, 3), None);
    }

    #[test]
    fn consecutive_breaks_each_start_a_line() {
        let text = units("\r\n\r\n");
        assert_eq!(line_start(&text, 2), Some(2));
        assert_eq!(line_start(&text, 3), Some(4));
    }

    #[test]
    fn non_bmp_characters_count_as_two_code_units() {
        // "😀" is two code units, so line 2 starts after 2 + 2 units.
        let text = units("😀\r\nb");
        assert_eq!(line_start(&text, 2), Some(4));
    }

    #[test]
    fn every_existing_line_has_a_start_and_the_next_does_not() {
        let text = units("one\r\ntwo\r\n\r\nfour");
        let total = line_count(&text);
        assert_eq!(total, 4);
        for line in 1..=total {
            assert!(line_start(&text, line).is_some(), "line {line}");
        }
        assert_eq!(line_start(&text, total + 1), None);
    }

    // --- resolve_line ---

    #[test]
    fn resolves_middle_line_to_its_start() {
        assert_eq!(resolve_line("2", &units("a\r\nb\r\nc")), Ok(3));
    }

    #[test]
    fn resolves_last_line_to_its_start() {
        assert_eq!(resolve_line("3", &units("a\r\nb\r\nc")), Ok(6));
    }

    #[test]
    fn resolves_first_line_of_empty_document() {
        assert_eq!(resolve_line("1", &[]), Ok(0));
    }

    #[test]
    fn line_beyond_total_is_out_of_range() {
        assert_eq!(
            resolve_line("4", &units("a\r\nb\r\nc")),
            Err(GoToLineError::OutOfRange {
                requested: 4,
                total: 3
            })
        );
    }

    #[test]
    fn invalid_input_is_reported_before_range() {
        let text = units("a");
        assert_eq!(
            resolve_line("", &text),
            Err(GoToLineError::Input(LineInputError::Empty))
        );
        assert_eq!(
            resolve_line("0", &text),
            Err(GoToLineError::Input(LineInputError::NotPositive))
        );
        assert_eq!(
            resolve_line("x", &text),
            Err(GoToLineError::Input(LineInputError::NotANumber))
        );
    }

    #[test]
    fn huge_number_is_out_of_range_with_saturated_value() {
        assert_eq!(
            resolve_line("99999999999999999999999999", &units("a")),
            Err(GoToLineError::OutOfRange {
                requested: usize::MAX,
                total: 1
            })
        );
    }

    #[test]
    fn messages_are_user_readable() {
        assert_eq!(
            GoToLineError::OutOfRange {
                requested: 9,
                total: 3
            }
            .to_string(),
            "Line 9 does not exist. The document has 3 lines."
        );
        assert_eq!(
            GoToLineError::Input(LineInputError::NotPositive).to_string(),
            "The line number must be 1 or greater."
        );
    }
}

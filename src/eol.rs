//! Line-ending detection and conversion. Pure logic: no Win32 types.
//!
//! The EDIT control normalizes every line break to CRLF in the text it returns.
//! Files keep their own convention on disk, so saves convert back to the document's
//! detected EOL instead of writing the control's representation.

use crate::document::EolFormat;

/// Result of scanning a text for line breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EolProfile {
    /// Most frequent break; ties prefer CRLF, then LF, then CR.
    pub dominant: EolFormat,
    /// `true` when more than one break style appears.
    pub mixed: bool,
}

/// Detect the line-break profile of `text`. Returns `None` when there are no line breaks.
pub fn detect(text: &str) -> Option<EolProfile> {
    let (mut crlf, mut lf, mut cr) = (0usize, 0usize, 0usize);
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' if chars.peek() == Some(&'\n') => {
                chars.next();
                crlf += 1;
            }
            '\r' => cr += 1,
            '\n' => lf += 1,
            _ => {}
        }
    }
    let total = crlf + lf + cr;
    if total == 0 {
        return None;
    }
    // Ties resolve in the order CRLF, LF, CR, so `max_by_key` keeps the first maximum.
    let dominant = [
        (crlf, EolFormat::Crlf),
        (lf, EolFormat::Lf),
        (cr, EolFormat::Cr),
    ]
    .into_iter()
    .fold((0, EolFormat::Crlf), |best, candidate| {
        if candidate.0 > best.0 {
            candidate
        } else {
            best
        }
    })
    .1;
    let kinds_used = [crlf, lf, cr].iter().filter(|&&n| n > 0).count();
    Some(EolProfile {
        dominant,
        mixed: kinds_used > 1,
    })
}

/// Human-readable name of a line-break style, for user-facing messages.
pub fn label(format: EolFormat) -> &'static str {
    match format {
        EolFormat::Crlf => "CRLF",
        EolFormat::Lf => "LF",
        EolFormat::Cr => "CR",
    }
}

/// Text in the form the EDIT control needs: every line break as CRLF.
pub fn to_edit_form(text: &str) -> String {
    convert(text, EolFormat::Crlf)
}

/// Convert every line break in `text` (CRLF, LF or CR) to `target`.
pub fn convert(text: &str, target: EolFormat) -> String {
    // Normalize to LF first. CRLF must be replaced before lone CR, or it would become two breaks.
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    match target {
        EolFormat::Lf => normalized,
        EolFormat::Crlf => normalized.replace('\n', "\r\n"),
        EolFormat::Cr => normalized.replace('\n', "\r"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_without_breaks_has_no_profile() {
        assert_eq!(detect(""), None);
        assert_eq!(detect("single line"), None);
    }

    #[test]
    fn detects_uniform_lf_crlf_and_cr() {
        assert_eq!(
            detect("a\nb\n"),
            Some(EolProfile {
                dominant: EolFormat::Lf,
                mixed: false
            })
        );
        assert_eq!(
            detect("a\r\nb\r\n"),
            Some(EolProfile {
                dominant: EolFormat::Crlf,
                mixed: false
            })
        );
        assert_eq!(
            detect("a\rb\r"),
            Some(EolProfile {
                dominant: EolFormat::Cr,
                mixed: false
            })
        );
    }

    #[test]
    fn crlf_is_one_break_not_two() {
        // A CRLF pair must not be counted as a CR plus an LF.
        assert_eq!(
            detect("one\r\ntwo\r\nthree"),
            Some(EolProfile {
                dominant: EolFormat::Crlf,
                mixed: false
            })
        );
    }

    #[test]
    fn detects_mixed_breaks_and_their_dominant_style() {
        assert_eq!(
            detect("a\r\nb\r\nc\nd"),
            Some(EolProfile {
                dominant: EolFormat::Crlf,
                mixed: true
            })
        );
    }

    #[test]
    fn tie_prefers_crlf_then_lf() {
        assert_eq!(
            detect("a\r\nb\nc"),
            Some(EolProfile {
                dominant: EolFormat::Crlf,
                mixed: true
            })
        );
        assert_eq!(
            detect("a\nb\rc"),
            Some(EolProfile {
                dominant: EolFormat::Lf,
                mixed: true
            })
        );
    }

    #[test]
    fn convert_replaces_every_break_with_target() {
        assert_eq!(convert("a\r\nb\nc\rd", EolFormat::Lf), "a\nb\nc\nd");
        assert_eq!(convert("a\r\nb\nc\rd", EolFormat::Crlf), "a\r\nb\r\nc\r\nd");
        assert_eq!(convert("a\r\nb\nc\rd", EolFormat::Cr), "a\rb\rc\rd");
    }

    #[test]
    fn uniform_files_round_trip_through_edit_representation() {
        // The EDIT control returns CRLF. Converting back to the detected EOL must reproduce the file.
        for original in ["", "x", "a\n", "a\nb\n\nc", "a\r\nb\r\n", "a\rb\r", "a\rb"] {
            let profile = detect(original);
            let edit_form = convert(original, EolFormat::Crlf);
            let target = profile.map_or(EolFormat::Crlf, |p| p.dominant);
            assert_eq!(
                convert(&edit_form, target),
                original,
                "round-trip of {original:?}"
            );
        }
    }

    #[test]
    fn labels_name_each_style() {
        assert_eq!(label(EolFormat::Crlf), "CRLF");
        assert_eq!(label(EolFormat::Lf), "LF");
        assert_eq!(label(EolFormat::Cr), "CR");
    }

    #[test]
    fn edit_form_uses_crlf_for_every_break() {
        assert_eq!(to_edit_form("a\nb\nc"), "a\r\nb\r\nc");
        assert_eq!(to_edit_form("a\rb\rc"), "a\r\nb\r\nc");
        assert_eq!(to_edit_form("a\r\nb\nc\rd"), "a\r\nb\r\nc\r\nd");
        assert_eq!(to_edit_form("a\r\nb"), "a\r\nb");
        assert_eq!(to_edit_form("no breaks"), "no breaks");
        assert_eq!(to_edit_form(""), "");
    }
}

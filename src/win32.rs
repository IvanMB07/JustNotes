//! Small shared Win32 string helpers.

/// Convert a Rust string to a null-terminated UTF-16 buffer for Win32 APIs.
pub(crate) fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::to_wide_null;

    #[test]
    fn to_wide_null_encodes_ascii_with_terminator() {
        assert_eq!(
            to_wide_null("JustNotes"),
            vec![0x4A, 0x75, 0x73, 0x74, 0x4E, 0x6F, 0x74, 0x65, 0x73, 0]
        );
    }

    #[test]
    fn to_wide_null_encodes_bmp_and_supplementary_characters() {
        assert_eq!(to_wide_null("ñ😀"), vec![0x00F1, 0xD83D, 0xDE00, 0]);
    }

    #[test]
    fn to_wide_null_encodes_empty_string_as_single_terminator() {
        assert_eq!(to_wide_null(""), vec![0]);
    }
}

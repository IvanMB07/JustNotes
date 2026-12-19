//! Composition of the text inserted by F5 (Insert Date and Time).
//!
//! The date and time strings come from Windows with the user's regional short formats (see
//! `clock`). This module only joins them, so it stays free of Win32 and is testable on any host.

/// Join the short date and short time reported by Windows into one stamp, separated by a space.
/// An empty part is skipped; if both parts are empty the result is empty.
pub fn compose(date: &str, time: &str) -> String {
    [date, time]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Text written by a Win32 format call. `written` counts the terminating NUL, and zero or a
/// negative count means the call failed.
pub fn formatted_text(buffer: &[u16], written: i32) -> Option<String> {
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    buffer.get(..length).map(String::from_utf16_lossy)
}

#[cfg(test)]
mod tests {
    use super::{compose, formatted_text};

    #[test]
    fn formatted_text_drops_the_terminating_nul() {
        let buffer = [0x31u16, 0x37, 0x3A, 0x32, 0x34, 0];
        assert_eq!(formatted_text(&buffer, 6).as_deref(), Some("17:24"));
    }

    #[test]
    fn formatted_text_is_none_when_windows_wrote_nothing() {
        assert_eq!(formatted_text(&[0u16; 8], 0), None);
        assert_eq!(formatted_text(&[0u16; 8], -1), None);
    }

    #[test]
    fn compose_joins_date_and_time_with_a_single_space() {
        assert_eq!(compose("19/12/2026", "17:24"), "19/12/2026 17:24");
    }

    #[test]
    fn compose_keeps_the_date_when_the_time_is_empty() {
        assert_eq!(compose("19/12/2026", ""), "19/12/2026");
    }

    #[test]
    fn compose_keeps_the_time_when_the_date_is_empty() {
        assert_eq!(compose("", "5:04 PM"), "5:04 PM");
    }

    #[test]
    fn compose_is_empty_when_both_parts_are_empty() {
        assert_eq!(compose("", ""), "");
    }

    #[test]
    fn compose_preserves_non_ascii_regional_text() {
        assert_eq!(compose("2026年12月19日", "17:24"), "2026年12月19日 17:24");
    }
}

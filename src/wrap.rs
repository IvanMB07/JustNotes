//! Word wrap for the editor (View → Word Wrap, Phase 3 B5).
//!
//! The classic EDIT control wraps lines only when `ES_AUTOHSCROLL` and `WS_HSCROLL` are absent,
//! and these styles are read when the control is created. Turning wrap on or off therefore
//! means creating the control again with the matching style. This module holds only the style
//! rule, so it can be tested without Win32.

/// `ES_AUTOHSCROLL`: lines scroll horizontally instead of wrapping.
pub const ES_AUTOHSCROLL: u32 = 0x0080;
/// `WS_HSCROLL`: the horizontal scroll bar.
pub const WS_HSCROLL: u32 = 0x0010_0000;

/// The style for an EDIT control. With wrap on, horizontal scrolling is removed; every other bit
/// of `base` is kept. Callers always pass the original base style, so switching back to wrap off
/// restores it exactly.
pub fn edit_style(base: u32, wrap: bool) -> u32 {
    if wrap {
        base & !(ES_AUTOHSCROLL | WS_HSCROLL)
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::{edit_style, ES_AUTOHSCROLL, WS_HSCROLL};

    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VSCROLL: u32 = 0x0020_0000;
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_WANTRETURN: u32 = 0x1000;
    const BASE: u32 = WS_CHILD
        | WS_VSCROLL
        | WS_HSCROLL
        | ES_MULTILINE
        | ES_AUTOVSCROLL
        | ES_AUTOHSCROLL
        | ES_WANTRETURN;

    #[test]
    fn wrap_off_keeps_the_base_style_with_horizontal_scrolling() {
        assert_eq!(edit_style(BASE, false), BASE);
    }

    #[test]
    fn wrap_on_removes_horizontal_scrolling_only() {
        let style = edit_style(BASE, true);
        assert_eq!(style & ES_AUTOHSCROLL, 0);
        assert_eq!(style & WS_HSCROLL, 0);
        assert_eq!(
            style,
            WS_CHILD | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN
        );
    }

    #[test]
    fn wrap_on_is_idempotent() {
        assert_eq!(
            edit_style(edit_style(BASE, true), true),
            edit_style(BASE, true)
        );
    }
}

//! Input rules for the find bar (ADR-0011), as pure data so they can be tested on any platform.
//! Control ids, key meanings and button meanings live here; the Win32 side only maps them.

/// Child control ids for the find bar. They must stay clear of the EDIT (100), tab (101), new-tab
/// button (102) and the recent-file menu ids (2000 to 2009).
pub const QUERY_FIELD_ID: usize = 3001;
pub const REPLACE_FIELD_ID: usize = 3002;
pub const NEXT_BUTTON_ID: usize = 3003;
pub const PREVIOUS_BUTTON_ID: usize = 3004;
pub const MATCH_CASE_ID: usize = 3005;
pub const WRAP_AROUND_ID: usize = 3006;
pub const EXPAND_BUTTON_ID: usize = 3007;
pub const REPLACE_BUTTON_ID: usize = 3008;
pub const REPLACE_ALL_BUTTON_ID: usize = 3009;
pub const CLOSE_BUTTON_ID: usize = 3010;

/// A push button of the find bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarButton {
    Next,
    Previous,
    Replace,
    ReplaceAll,
    Expand,
    Close,
}

/// The button for a control id, or `None` when the id is not a find-bar button.
pub fn button_for_id(id: usize) -> Option<BarButton> {
    match id {
        NEXT_BUTTON_ID => Some(BarButton::Next),
        PREVIOUS_BUTTON_ID => Some(BarButton::Previous),
        REPLACE_BUTTON_ID => Some(BarButton::Replace),
        REPLACE_ALL_BUTTON_ID => Some(BarButton::ReplaceAll),
        EXPAND_BUTTON_ID => Some(BarButton::Expand),
        CLOSE_BUTTON_ID => Some(BarButton::Close),
        _ => None,
    }
}

const VK_RETURN: u16 = 0x0D;
const VK_ESCAPE: u16 = 0x1B;
const VK_F3: u16 = 0x72;
const VK_F: u16 = 0x46;
const VK_H: u16 = 0x48;

/// What a key pressed in a find-bar text field does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKey {
    Next,
    Previous,
    Close,
    ShowFind,
    ShowReplace,
}

/// The action for a key pressed in a find-bar text field, or `None` when the field keeps the key.
/// Enter and F3 search forward, Shift with either searches backward, Esc closes the bar, and
/// Ctrl+F and Ctrl+H switch between the two modes.
pub fn field_key(key: u16, ctrl: bool, shift: bool) -> Option<FieldKey> {
    match key {
        VK_RETURN | VK_F3 if shift => Some(FieldKey::Previous),
        VK_RETURN | VK_F3 => Some(FieldKey::Next),
        VK_ESCAPE => Some(FieldKey::Close),
        VK_F if ctrl => Some(FieldKey::ShowFind),
        VK_H if ctrl => Some(FieldKey::ShowReplace),
        _ => None,
    }
}

/// Whether a WM_CHAR code is a control key that a single-line field must not turn into a beep:
/// Enter (13) and Esc (27), which the key rules above already handled.
pub fn swallowed_char(code: usize) -> bool {
    code == 13 || code == 27
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_and_f3_search_forward_and_shift_searches_backward() {
        assert_eq!(field_key(VK_RETURN, false, false), Some(FieldKey::Next));
        assert_eq!(field_key(VK_F3, false, false), Some(FieldKey::Next));
        assert_eq!(field_key(VK_RETURN, false, true), Some(FieldKey::Previous));
        assert_eq!(field_key(VK_F3, false, true), Some(FieldKey::Previous));
    }

    #[test]
    fn escape_closes_and_ctrl_f_and_h_switch_mode() {
        assert_eq!(field_key(VK_ESCAPE, false, false), Some(FieldKey::Close));
        assert_eq!(field_key(VK_F, true, false), Some(FieldKey::ShowFind));
        assert_eq!(field_key(VK_H, true, false), Some(FieldKey::ShowReplace));
    }

    #[test]
    fn ordinary_keys_and_plain_letters_are_left_to_the_field() {
        assert_eq!(field_key(0x41, false, false), None, "plain A is text");
        assert_eq!(
            field_key(VK_F, false, false),
            None,
            "F without Ctrl is text"
        );
        assert_eq!(
            field_key(0x41, true, false),
            None,
            "Ctrl+A is select-all in the field"
        );
    }

    #[test]
    fn enter_and_escape_characters_are_swallowed_so_there_is_no_beep() {
        assert!(swallowed_char(13));
        assert!(swallowed_char(27));
        assert!(!swallowed_char(b'a' as usize));
    }

    #[test]
    fn button_ids_map_to_their_buttons_and_others_do_not() {
        assert_eq!(button_for_id(NEXT_BUTTON_ID), Some(BarButton::Next));
        assert_eq!(
            button_for_id(REPLACE_ALL_BUTTON_ID),
            Some(BarButton::ReplaceAll)
        );
        assert_eq!(button_for_id(CLOSE_BUTTON_ID), Some(BarButton::Close));
        assert_eq!(
            button_for_id(QUERY_FIELD_ID),
            None,
            "fields are not buttons"
        );
        assert_eq!(
            button_for_id(2001),
            None,
            "recent-file ids are not bar buttons"
        );
    }

    #[test]
    fn bar_ids_are_unique_and_clear_of_existing_ids() {
        let ids = [
            QUERY_FIELD_ID,
            REPLACE_FIELD_ID,
            NEXT_BUTTON_ID,
            PREVIOUS_BUTTON_ID,
            MATCH_CASE_ID,
            WRAP_AROUND_ID,
            EXPAND_BUTTON_ID,
            REPLACE_BUTTON_ID,
            REPLACE_ALL_BUTTON_ID,
            CLOSE_BUTTON_ID,
        ];
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        for id in ids {
            assert!(id > 2009, "bar id {id} overlaps recent-file ids");
        }
    }
}

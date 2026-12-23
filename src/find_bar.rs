//! The find bar (ADR-0011): a strip above the editor with the search and replace fields.
//! Its controls are children of the main window, so the existing colour handling applies.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetDC, GetTextExtentPoint32W, ReleaseDC, SelectObject, HFONT, HGDIOBJ,
};
use windows::Win32::UI::Controls::{EM_SETMARGINS, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetParent, GetWindowTextW, MoveWindow, SendMessageW, SetWindowTextW,
    ShowWindow, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, ES_AUTOHSCROLL,
    ES_NOHIDESEL, HMENU, SW_HIDE, SW_SHOWNORMAL, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHAR,
    WM_KEYDOWN, WM_SETFONT, WS_BORDER, WS_CHILD, WS_TABSTOP,
};

use crate::find_bar_input::{
    field_key, swallowed_char, CLOSE_BUTTON_ID, EXPAND_BUTTON_ID, MATCH_CASE_ID, NEXT_BUTTON_ID,
    PREVIOUS_BUTTON_ID, QUERY_FIELD_ID, REPLACE_ALL_BUTTON_ID, REPLACE_BUTTON_ID, REPLACE_FIELD_ID,
    WRAP_AROUND_ID,
};
use crate::find_bar_layout::{self, ControlWidths, Slot};
use crate::i18n::{self, Text};
use crate::settings::Language;
use crate::theme;
use crate::win32::to_wide_null;

/// Vertical spacing around the two rows and the height of one row, at 96 DPI.
const MARGIN: i32 = 4;
const ROW: i32 = 30;
const CONTROL_HEIGHT: i32 = 26;
const CONTROL_TOP_OFFSET: i32 = 2;
/// Extra width beyond the text: a check box square, or the padding inside a push button.
const CHECK_EXTRA: i32 = 26;
const BUTTON_EXTRA: i32 = 24;
/// Inner left and right margin of the text fields, at 96 DPI.
const FIELD_INSET: i32 = 6;
const EC_LEFTRIGHT: usize = 0x0003;
/// Longest text read from one field, in UTF-16 units including the terminator.
const TEXT_CAPACITY: usize = 512;
const FIELD_SUBCLASS_ID: usize = 2;
/// The status label is not a button or field, so it has its own id after the bar's controls.
const STATUS_LABEL_ID: usize = 3011;
const EM_SETCUEBANNER: u32 = 0x1501;

const EDIT_STYLE: u32 =
    WS_CHILD.0 | WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_NOHIDESEL as u32;
const BUTTON_STYLE: u32 = WS_CHILD.0 | WS_TABSTOP.0 | BS_PUSHBUTTON as u32;
const CHECK_STYLE: u32 = WS_CHILD.0 | WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32;
const LABEL_STYLE: u32 = WS_CHILD.0;

/// The search values the user entered in the bar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchFields {
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    pub wrap_around: bool,
}

/// Handles of the find-bar controls and whether the bar and its replace row are shown.
#[derive(Debug, Clone, Copy)]
pub struct FindBar {
    query: HWND,
    replace: HWND,
    next: HWND,
    previous: HWND,
    match_case: HWND,
    wrap_around: HWND,
    expand: HWND,
    replace_button: HWND,
    replace_all: HWND,
    close: HWND,
    status: HWND,
    visible: bool,
    expanded: bool,
    dpi: u32,
}

/// Create the find bar's controls as hidden children of `parent`.
pub fn create(parent: HWND, hinstance: HINSTANCE, language: Language) -> Result<FindBar, String> {
    let query = control(parent, hinstance, w!("EDIT"), EDIT_STYLE, QUERY_FIELD_ID)?;
    let replace = control(parent, hinstance, w!("EDIT"), EDIT_STYLE, REPLACE_FIELD_ID)?;
    let next = control(
        parent,
        hinstance,
        w!("BUTTON"),
        BUTTON_STYLE,
        NEXT_BUTTON_ID,
    )?;
    let previous = control(
        parent,
        hinstance,
        w!("BUTTON"),
        BUTTON_STYLE,
        PREVIOUS_BUTTON_ID,
    )?;
    let match_case = control(parent, hinstance, w!("BUTTON"), CHECK_STYLE, MATCH_CASE_ID)?;
    let wrap_around = control(parent, hinstance, w!("BUTTON"), CHECK_STYLE, WRAP_AROUND_ID)?;
    let expand = control(
        parent,
        hinstance,
        w!("BUTTON"),
        BUTTON_STYLE,
        EXPAND_BUTTON_ID,
    )?;
    let replace_button = control(
        parent,
        hinstance,
        w!("BUTTON"),
        BUTTON_STYLE,
        REPLACE_BUTTON_ID,
    )?;
    let replace_all = control(
        parent,
        hinstance,
        w!("BUTTON"),
        BUTTON_STYLE,
        REPLACE_ALL_BUTTON_ID,
    )?;
    let close = control(
        parent,
        hinstance,
        w!("BUTTON"),
        BUTTON_STYLE,
        CLOSE_BUTTON_ID,
    )?;
    let status = control(
        parent,
        hinstance,
        w!("STATIC"),
        LABEL_STYLE,
        STATUS_LABEL_ID,
    )?;

    for control in [
        query,
        replace,
        next,
        previous,
        match_case,
        wrap_around,
        expand,
        replace_button,
        replace_all,
        close,
        status,
    ] {
        theme::apply_dark_control(control);
    }

    for field in [query, replace] {
        // SAFETY: `field` is a live child of the main window; `field_subclass_proc` has the
        // SUBCLASSPROC signature, and it takes no reference data.
        if !unsafe { SetWindowSubclass(field, Some(field_subclass_proc), FIELD_SUBCLASS_ID, 0) }
            .as_bool()
        {
            return Err("failed to install key handler on find field".to_string());
        }
    }

    set_text(expand, "▾");
    set_text(next, "▼");
    set_text(previous, "▲");
    set_text(close, "✕");
    set_check(wrap_around, true);
    let bar = FindBar {
        query,
        replace,
        next,
        previous,
        match_case,
        wrap_around,
        expand,
        replace_button,
        replace_all,
        close,
        status,
        visible: false,
        expanded: false,
        dpi: 96,
    };
    bar.set_language(language);
    Ok(bar)
}

fn control(
    parent: HWND,
    hinstance: HINSTANCE,
    class: PCWSTR,
    style: u32,
    id: usize,
) -> Result<HWND, String> {
    // SAFETY: `parent` is the live main window; `class` is a static null-terminated UTF-16
    // literal and the empty title is null; `hinstance` is the module instance; `id` is unique
    // among the children of `parent`.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR::null(),
            WINDOW_STYLE(style),
            0,
            0,
            0,
            0,
            parent,
            HMENU(std::ptr::without_provenance_mut(id)),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create find bar control: {error}"))
}

impl FindBar {
    /// Update user-facing search controls for the selected language.
    pub fn set_language(&self, language: Language) {
        set_text(self.match_case, i18n::text(language, Text::MatchCase));
        set_text(self.wrap_around, i18n::text(language, Text::WrapAround));
        set_text(
            self.replace_button,
            i18n::text(language, Text::ReplaceButton),
        );
        set_text(
            self.replace_all,
            i18n::text(language, Text::ReplaceAllButton),
        );
        set_cue_banner(self.query, i18n::text(language, Text::FindPlaceholder));
        set_cue_banner(self.replace, i18n::text(language, Text::ReplacePlaceholder));
    }

    /// Height the bar takes above the editor, in pixels. Zero while hidden.
    pub fn height(&self) -> i32 {
        let s = |value: i32| crate::top_bar::scale_for_dpi(value, self.dpi);
        match (self.visible, self.expanded) {
            (false, _) => 0,
            (true, false) => 2 * s(MARGIN) + s(ROW),
            (true, true) => 2 * s(MARGIN) + 2 * s(ROW),
        }
    }

    /// Remember the window's DPI so heights and widths scale with it.
    pub fn set_dpi(&mut self, dpi: u32) {
        self.dpi = dpi.max(96);
    }

    /// Whether the replace row is shown.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Show the bar. `expanded` also shows the replace row.
    pub fn show(&mut self, expanded: bool) {
        self.visible = true;
        self.expanded = expanded;
        self.refresh_expand_label();
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Show or hide the replace row.
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
        self.refresh_expand_label();
    }

    fn refresh_expand_label(&self) {
        set_text(self.expand, if self.expanded { "▴" } else { "▾" });
    }

    /// Place every control for a client `width`, with the bar's top at `top`, give them the
    /// interface `font`, and apply the visibility flags. Widths of the labelled controls are
    /// measured with that font, so translations are never clipped.
    pub fn layout(&self, width: i32, top: i32, font: HFONT) {
        let s = |value: i32| crate::top_bar::scale_for_dpi(value, self.dpi);
        for hwnd in self.all_controls() {
            // SAFETY: `hwnd` is a live child; WM_SETFONT takes the font handle (or null for the
            // system font) in wParam and does not take ownership. Redraw is requested by MoveWindow.
            let _ = unsafe { SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0)) };
        }
        for field in [self.query, self.replace] {
            // SAFETY: `field` is a live EDIT control; EM_SETMARGINS takes integers only.
            let inset = s(FIELD_INSET) as isize;
            let _ = unsafe {
                SendMessageW(
                    field,
                    EM_SETMARGINS,
                    WPARAM(EC_LEFTRIGHT),
                    LPARAM(inset | (inset << 16)),
                )
            };
        }
        let widths = ControlWidths {
            match_case: text_width(self.match_case, font) + s(CHECK_EXTRA),
            wrap_around: text_width(self.wrap_around, font) + s(CHECK_EXTRA),
            replace: text_width(self.replace_button, font) + s(BUTTON_EXTRA),
            replace_all: text_width(self.replace_all, font) + s(BUTTON_EXTRA),
        };
        let layout = find_bar_layout::compute(width, self.dpi, widths);
        let row1 = top + s(MARGIN) + s(CONTROL_TOP_OFFSET);
        let row2 = top + s(MARGIN) + s(ROW) + s(CONTROL_TOP_OFFSET);
        let height = s(CONTROL_HEIGHT);
        let put = |hwnd: HWND, slot: Slot, y: i32| place(hwnd, slot.x, y, slot.w, height);
        put(self.expand, layout.expand, row1);
        put(self.query, layout.query, row1);
        put(self.previous, layout.previous, row1);
        put(self.next, layout.next, row1);
        put(self.match_case, layout.match_case, row1);
        put(self.wrap_around, layout.wrap_around, row1);
        put(self.close, layout.close, row1);
        if let Some(status) = layout.status {
            put(self.status, status, row1);
        }
        put(self.replace, layout.replace, row2);
        put(self.replace_button, layout.replace_button, row2);
        put(self.replace_all, layout.replace_all, row2);

        for hwnd in [
            self.expand,
            self.query,
            self.previous,
            self.next,
            self.match_case,
            self.wrap_around,
            self.close,
        ] {
            set_shown(hwnd, self.visible);
        }
        set_shown(self.status, self.visible && layout.status.is_some());
        for hwnd in [self.replace, self.replace_button, self.replace_all] {
            set_shown(hwnd, self.visible && self.expanded);
        }
    }

    fn all_controls(&self) -> [HWND; 11] {
        [
            self.query,
            self.replace,
            self.next,
            self.previous,
            self.match_case,
            self.wrap_around,
            self.expand,
            self.replace_button,
            self.replace_all,
            self.close,
            self.status,
        ]
    }

    /// Put the caret in the search field and select its text, ready to type over.
    pub fn focus_query(&self) {
        // SAFETY: `query` is a live child window; EM_SETSEL with start 0 and end -1 selects all.
        let _ = unsafe { SendMessageW(self.query, EM_SETSEL, WPARAM(0), LPARAM(-1)) };
        // SAFETY: `query` is a live child window; SetFocus takes no pointers.
        let _ = unsafe { SetFocus(self.query) };
    }

    /// Whether `focus` is one of the two text fields, where keys belong to the bar.
    pub fn owns_focus(&self, focus: HWND) -> bool {
        focus == self.query || focus == self.replace
    }

    /// The current search values, read from the fields and checkboxes.
    pub fn fields(&self) -> SearchFields {
        SearchFields {
            find: read_text(self.query),
            replace: read_text(self.replace),
            match_case: is_checked(self.match_case),
            wrap_around: is_checked(self.wrap_around),
        }
    }

    /// Show a short message next to the buttons, such as "Not found". Empty clears it.
    pub fn set_status(&self, text: &str) {
        set_text(self.status, text);
    }
}

/// Width in pixels of the control's current text in `font`.
fn text_width(hwnd: HWND, font: HFONT) -> i32 {
    let mut buffer = [0u16; 128];
    // SAFETY: `buffer` is writable UTF-16 storage; GetWindowTextW writes at most its length.
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    let copied = usize::try_from(copied).unwrap_or(0).min(buffer.len());
    // SAFETY: `hwnd` is a live window; the DC is released below, and the font is selected only
    // for this query and restored first. A null font selects nothing and keeps the default.
    unsafe {
        let hdc = GetDC(hwnd);
        if hdc.is_invalid() {
            return 0;
        }
        let previous = if font.0.is_null() {
            HGDIOBJ::default()
        } else {
            SelectObject(hdc, HGDIOBJ(font.0))
        };
        let mut size = SIZE::default();
        let ok = GetTextExtentPoint32W(hdc, &buffer[..copied], &mut size).as_bool();
        if !previous.0.is_null() {
            SelectObject(hdc, previous);
        }
        ReleaseDC(hwnd, hdc);
        if ok {
            size.cx
        } else {
            0
        }
    }
}

/// Status shown after Replace All, such as "12 matches replaced".
pub fn replaced_status(count: usize, language: Language) -> String {
    let label = if count == 1 {
        Text::ReplacedOne
    } else {
        Text::ReplacedCount
    };
    format!("{count} {}", i18n::text(language, label))
}

fn place(hwnd: HWND, x: i32, y: i32, width: i32, height: i32) {
    // SAFETY: `hwnd` is a live child of the main window; MoveWindow repaints and takes no
    // pointers. A failure leaves the control at its previous bounds.
    let _ = unsafe { MoveWindow(hwnd, x, y, width, height, true) };
}

fn set_shown(hwnd: HWND, shown: bool) {
    // SAFETY: `hwnd` is a live child window; ShowWindow takes no pointers. The previous
    // visibility it returns is not needed.
    let _ = unsafe { ShowWindow(hwnd, if shown { SW_SHOWNORMAL } else { SW_HIDE }) };
}

fn set_text(hwnd: HWND, text: &str) {
    let wide = to_wide_null(text);
    // SAFETY: `hwnd` is a live child window; `wide` is a null-terminated UTF-16 buffer that
    // lives across this synchronous call.
    let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(wide.as_ptr())) };
}

fn set_cue_banner(hwnd: HWND, text: &str) {
    let wide = to_wide_null(text);
    // SAFETY: `hwnd` is a live EDIT control; EM_SETCUEBANNER copies the null-terminated text
    // during this synchronous call. wParam TRUE shows the hint even while the field has focus.
    let _ = unsafe {
        SendMessageW(
            hwnd,
            EM_SETCUEBANNER,
            WPARAM(1),
            LPARAM(wide.as_ptr() as isize),
        )
    };
}

fn read_text(hwnd: HWND) -> String {
    let mut buffer = [0u16; TEXT_CAPACITY];
    // SAFETY: `buffer` is live writable UTF-16 storage; GetWindowTextW writes at most its length
    // including the terminator and returns the number of characters copied.
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    let copied = usize::try_from(copied).unwrap_or(0).min(buffer.len());
    String::from_utf16_lossy(&buffer[..copied])
}

fn is_checked(hwnd: HWND) -> bool {
    // SAFETY: `hwnd` is a live check box; BM_GETCHECK takes no pointers. BST_CHECKED is 1.
    unsafe { SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)) }.0 == 1
}

fn set_check(hwnd: HWND, checked: bool) {
    // SAFETY: `hwnd` is a live check box; BM_SETCHECK takes no pointers.
    let _ = unsafe { SendMessageW(hwnd, BM_SETCHECK, WPARAM(usize::from(checked)), LPARAM(0)) };
}

fn key_down(vkey: u16) -> bool {
    // SAFETY: GetKeyState takes a virtual-key code and no pointers; a negative result means down.
    let state = unsafe { GetKeyState(i32::from(vkey)) };
    state < 0
}

/// Keys typed in a find field: Enter, F3, Esc and Ctrl+F/H go to the bar; everything else stays
/// with the field, so Ctrl+C and typing work normally.
unsafe extern "system" fn field_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_KEYDOWN => {
            let ctrl = key_down(VK_CONTROL.0);
            let shift = key_down(VK_SHIFT.0);
            if let Some(key) = field_key(wparam.0 as u16, ctrl, shift) {
                // SAFETY: a find field is a child of the main window, so GetParent returns the
                // live main window while the field exists.
                if let Ok(main) = unsafe { GetParent(hwnd) } {
                    crate::window::handle_field_key(main, key);
                }
                return LRESULT(0);
            }
        }
        WM_CHAR if swallowed_char(wparam.0) => return LRESULT(0),
        _ => {}
    }
    // SAFETY: DefSubclassProc forwards the unchanged parameters to the next procedure.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::replaced_status;
    use crate::settings::Language;

    #[test]
    fn replaced_status_is_localized_and_includes_the_count() {
        assert_eq!(
            replaced_status(12, Language::Spanish),
            "12 coincidencias reemplazadas"
        );
        assert_eq!(replaced_status(1, Language::English), "1 match replaced");
        assert_eq!(
            replaced_status(1, Language::Spanish),
            "1 coincidencia reemplazada"
        );
    }
}

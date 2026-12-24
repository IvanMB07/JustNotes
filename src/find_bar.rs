//! The custom dark find bar (ADR-0011): a panel above the editor with native borderless EDIT
//! fields, GDI-drawn chrome, buttons, check boxes and a session search-history dropdown.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CombineRgn, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateFontW, CreateRectRgn, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, GetDC,
    GetStockObject, GetTextExtentPoint32W, InvalidateRect, LineTo, MoveToEx, RedrawWindow,
    ReleaseDC, RoundRect, ScreenToClient, SelectObject, SetBkMode, SetDCBrushColor, SetDCPenColor,
    SetTextColor, SetWindowRgn, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DC_BRUSH, DC_PEN,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_NORMAL, HBRUSH, HDC, HFONT, HGDIOBJ, HRGN,
    NULL_BRUSH, NULL_PEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, RDW_ALLCHILDREN, RDW_INVALIDATE, RGN_OR,
    SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::Controls::{EM_SETMARGINS, EM_SETSEL, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent,
    TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetParent, GetWindowLongPtrW,
    GetWindowTextW, LoadCursorW, MoveWindow, RegisterClassExW, SendMessageW, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, UnregisterClassW, BN_CLICKED, CS_HREDRAW, CS_VREDRAW,
    EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL, ES_NOHIDESEL, GWLP_USERDATA, HMENU, HWND_TOP,
    IDC_ARROW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_SHOWNORMAL, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CAPTURECHANGED, WM_CHAR, WM_COMMAND, WM_CTLCOLOREDIT, WM_ERASEBKGND,
    WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT,
    WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW, WNDCLASS_STYLES, WS_CHILD, WS_CLIPCHILDREN, WS_TABSTOP,
};

use crate::find_bar_input::{
    field_key, history_key, shortcut_char, step_history, swallowed_char, HistoryKey,
    CLOSE_BUTTON_ID, EXPAND_BUTTON_ID, HISTORY_BUTTON_ID, MATCH_CASE_ID, NEXT_BUTTON_ID,
    PREVIOUS_BUTTON_ID, QUERY_FIELD_ID, REPLACE_ALL_BUTTON_ID, REPLACE_BUTTON_ID, REPLACE_FIELD_ID,
    WRAP_AROUND_ID,
};
use crate::find_bar_layout::{self, ControlWidths, Slot};
use crate::i18n::{self, Text};
use crate::settings::Language;
use crate::theme;
use crate::top_bar::scale_for_dpi;
use crate::win32::to_wide_null;

const PANEL_CLASS: PCWSTR = w!("JustNotesFindBar");
const FIELD_SUBCLASS_ID: usize = 2;
/// Longest text read from one field, in UTF-16 units including the terminator.
const TEXT_CAPACITY: usize = 512;
const EM_SETCUEBANNER: u32 = 0x1501;
const EC_LEFTRIGHT: usize = 0x0003;
/// Extra width beyond the label text: a check box square or button padding, at 96 DPI.
const CHECK_EXTRA: i32 = 26;
const BUTTON_EXTRA: i32 = 24;
const FIELD_RADIUS: i32 = 6;
const CONTROL_RADIUS: i32 = 5;
const POPUP_RADIUS: i32 = 6;
const CHECKBOX_SIZE: i32 = 14;
const CHECKBOX_LEFT_PAD: i32 = 4;
const CHECKBOX_TEXT_GAP: i32 = 6;
const POPUP_TEXT_PAD: i32 = 8;
const ICON_ARM: i32 = 4;
/// Pixel height at 96 DPI of the cached Fluent icon font.
const ICON_GLYPH_HEIGHT: i32 = 16;
const SEARCH_GLYPH: char = '\u{E721}';
const CHEVRON_UP_GLYPH: char = '\u{E70E}';
const CHEVRON_DOWN_GLYPH: char = '\u{E70D}';
const CLOSE_GLYPH: char = '\u{E8BB}';
const CHECK_GLYPH: char = '\u{E73E}';

const EDIT_STYLE: u32 = WS_CHILD.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32 | ES_NOHIDESEL as u32;

/// The search values the user entered in the bar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchFields {
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    pub wrap_around: bool,
}

/// Handles of the find bar and whether the bar and its replace row are shown.
#[derive(Debug, Clone, Copy)]
pub struct FindBar {
    panel: HWND,
    query: HWND,
    replace: HWND,
    visible: bool,
    expanded: bool,
    dpi: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Expand,
    History,
    Previous,
    Next,
    MatchCase,
    WrapAround,
    Close,
    ReplaceButton,
    ReplaceAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Expand,
    Query,
    History,
    Previous,
    Next,
    MatchCase,
    WrapAround,
    ReplaceField,
    ReplaceButton,
    ReplaceAll,
    Close,
}

impl Focus {
    fn control(self) -> Option<Control> {
        match self {
            Focus::Expand => Some(Control::Expand),
            Focus::History => Some(Control::History),
            Focus::Previous => Some(Control::Previous),
            Focus::Next => Some(Control::Next),
            Focus::MatchCase => Some(Control::MatchCase),
            Focus::WrapAround => Some(Control::WrapAround),
            Focus::ReplaceButton => Some(Control::ReplaceButton),
            Focus::ReplaceAll => Some(Control::ReplaceAll),
            Focus::Close => Some(Control::Close),
            Focus::Query | Focus::ReplaceField => None,
        }
    }
}

impl From<Control> for Focus {
    fn from(control: Control) -> Self {
        match control {
            Control::Expand => Focus::Expand,
            Control::History => Focus::History,
            Control::Previous => Focus::Previous,
            Control::Next => Focus::Next,
            Control::MatchCase => Focus::MatchCase,
            Control::WrapAround => Focus::WrapAround,
            Control::Close => Focus::Close,
            Control::ReplaceButton => Focus::ReplaceButton,
            Control::ReplaceAll => Focus::ReplaceAll,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Control(Control),
    HistoryItem(usize),
    PopupEmpty,
    Field(usize),
}

#[derive(Debug, Default, Clone)]
struct PanelLabels {
    match_case: String,
    wrap_around: String,
    replace: String,
    replace_all: String,
    no_history: String,
}

struct PanelState {
    main_hwnd: HWND,
    query: HWND,
    replace: HWND,
    expanded: bool,
    font: HFONT,
    icon_font: HFONT,
    icon_dpi: u32,
    labels: PanelLabels,
    status: String,
    match_case: bool,
    wrap_around: bool,
    history: Vec<String>,
    history_open: bool,
    history_selected: Option<usize>,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    focus: Option<Focus>,
    tracking_mouse: bool,
    pending_char: Option<usize>,
}

impl Drop for PanelState {
    fn drop(&mut self) {
        if !self.icon_font.0.is_null() {
            // SAFETY: `icon_font` was created by CreateFontW for this panel and is deleted once.
            let _ = unsafe { DeleteObject(HGDIOBJ(self.icon_font.0)) };
        }
    }
}

/// Register the custom find-bar panel class.
pub fn register_class(hinstance: HINSTANCE) -> Result<(), String> {
    // SAFETY: IDC_ARROW is a shared system cursor identifier.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }
        .map_err(|error| format!("failed to load arrow cursor: {error}"))?;
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: WNDCLASS_STYLES(CS_HREDRAW.0 | CS_VREDRAW.0),
        lpfnWndProc: Some(panel_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: cursor,
        hbrBackground: HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PANEL_CLASS,
        hIconSm: Default::default(),
    };
    // SAFETY: `class` is fully initialized and remains valid for the call.
    if unsafe { RegisterClassExW(&class) } == 0 {
        let error = windows::core::Error::from_win32();
        return Err(format!("failed to register find bar class: {error}"));
    }
    Ok(())
}

/// Unregister the find-bar panel class after the message loop ends.
pub fn unregister_class(hinstance: HINSTANCE) {
    // SAFETY: The class was registered by `register_class` with `hinstance` and all its
    // windows have been destroyed before this call.
    let _ = unsafe { UnregisterClassW(PANEL_CLASS, hinstance) };
}

/// Create the find bar's panel and hidden EDIT children under `parent`.
pub fn create(parent: HWND, hinstance: HINSTANCE, language: Language) -> Result<FindBar, String> {
    // SAFETY: `parent` is the live main window and `PANEL_CLASS` is registered.
    let panel = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PANEL_CLASS,
            w!(""),
            WINDOW_STYLE(WS_CHILD.0 | WS_CLIPCHILDREN.0),
            0,
            0,
            0,
            0,
            parent,
            HMENU(std::ptr::null_mut()),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create find bar panel: {error}"))?;

    let state = Box::new(PanelState {
        main_hwnd: parent,
        query: HWND::default(),
        replace: HWND::default(),
        expanded: false,
        font: HFONT::default(),
        icon_font: HFONT::default(),
        icon_dpi: 0,
        labels: PanelLabels::default(),
        status: String::new(),
        match_case: false,
        wrap_around: true,
        history: Vec::new(),
        history_open: false,
        history_selected: None,
        hover: None,
        pressed: None,
        focus: None,
        tracking_mouse: false,
        pending_char: None,
    });
    // SAFETY: `panel` was just created and owns `state` until `WM_NCDESTROY`.
    unsafe {
        SetWindowLongPtrW(panel, GWLP_USERDATA, Box::into_raw(state) as isize);
    }

    let query = match create_edit(panel, hinstance, QUERY_FIELD_ID) {
        Ok(hwnd) => hwnd,
        Err(error) => {
            // SAFETY: `panel` was just created and is not registered anywhere else.
            let _ = unsafe { DestroyWindow(panel) };
            return Err(error);
        }
    };
    let replace = match create_edit(panel, hinstance, REPLACE_FIELD_ID) {
        Ok(hwnd) => hwnd,
        Err(error) => {
            // SAFETY: `panel` was just created and is not registered anywhere else.
            let _ = unsafe { DestroyWindow(panel) };
            return Err(error);
        }
    };
    with_panel_state(panel, |state| {
        state.query = query;
        state.replace = replace;
    });

    for field in [query, replace] {
        theme::apply_dark_control(field);
        // SAFETY: `field` is a live child of the panel; `field_subclass_proc` has the
        // SUBCLASSPROC signature and only reads the main-window handle in `refdata`.
        if !unsafe {
            SetWindowSubclass(
                field,
                Some(field_subclass_proc),
                FIELD_SUBCLASS_ID,
                parent.0 as usize,
            )
        }
        .as_bool()
        {
            // SAFETY: `panel` was just created and is not registered anywhere else.
            let _ = unsafe { DestroyWindow(panel) };
            return Err("failed to install key handler on find field".to_string());
        }
    }

    let bar = FindBar {
        panel,
        query,
        replace,
        visible: false,
        expanded: false,
        dpi: 96,
    };
    bar.set_language(language);
    Ok(bar)
}

fn create_edit(panel: HWND, hinstance: HINSTANCE, id: usize) -> Result<HWND, String> {
    // SAFETY: `panel` is the live find-bar window; "EDIT" and the empty title are static
    // null-terminated UTF-16 literals; `id` is unique among the panel's children.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            PCWSTR::null(),
            WINDOW_STYLE(EDIT_STYLE),
            0,
            0,
            0,
            0,
            panel,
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
        let labels = PanelLabels {
            match_case: i18n::text(language, Text::MatchCase).to_string(),
            wrap_around: i18n::text(language, Text::WrapAround).to_string(),
            replace: i18n::text(language, Text::ReplaceButton).to_string(),
            replace_all: i18n::text(language, Text::ReplaceAllButton).to_string(),
            no_history: i18n::text(language, Text::NoSearchHistory).to_string(),
        };
        with_panel_state(self.panel, |state| state.labels = labels);
        set_cue_banner(self.query, i18n::text(language, Text::FindPlaceholder));
        set_cue_banner(self.replace, i18n::text(language, Text::ReplacePlaceholder));
        invalidate(self.panel);
    }

    /// Height the bar takes above the editor, in pixels. Zero while hidden.
    pub fn height(&self) -> i32 {
        if self.visible {
            find_bar_layout::bar_height(self.dpi, self.expanded)
        } else {
            0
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
        with_panel_state(self.panel, |state| {
            state.expanded = expanded;
            state.history_open = false;
            state.history_selected = None;
            state.hover = None;
            state.pressed = None;
            state.focus = None;
            state.tracking_mouse = false;
        });
        invalidate(self.panel);
    }

    pub fn hide(&mut self) {
        self.visible = false;
        with_panel_state(self.panel, |state| {
            state.history_open = false;
            state.history_selected = None;
            state.hover = None;
            state.pressed = None;
            state.focus = None;
            state.tracking_mouse = false;
            state.pending_char = None;
        });
        release_panel_capture(self.panel);
        invalidate(self.panel);
    }

    /// Show or hide the replace row.
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
        let expanded = self.expanded;
        with_panel_state(self.panel, |state| {
            state.expanded = expanded;
            state.history_open = false;
            state.history_selected = None;
            state.hover = None;
            state.pressed = None;
            if !expanded
                && matches!(
                    state.focus,
                    Some(Focus::ReplaceField | Focus::ReplaceButton | Focus::ReplaceAll)
                )
            {
                state.focus = None;
            }
        });
        invalidate(self.panel);
    }

    fn ensure_icon_font(state: &mut PanelState, dpi: u32) -> HFONT {
        let dpi = dpi.max(96);
        if !state.icon_font.0.is_null() && state.icon_dpi == dpi {
            return state.icon_font;
        }
        // SAFETY: `w!("Segoe Fluent Icons")` is a static null-terminated family name; CreateFontW
        // returns an owned HFONT or null. The previous handle stays valid until replaced below.
        let font = unsafe {
            CreateFontW(
                -scale_for_dpi(ICON_GLYPH_HEIGHT, dpi),
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                w!("Segoe Fluent Icons"),
            )
        };
        if font.0.is_null() {
            return state.icon_font;
        }
        if !state.icon_font.0.is_null() {
            // SAFETY: `icon_font` was created by CreateFontW for this panel and is no longer used
            // after the panel repaints with the new DPI font.
            let _ = unsafe { DeleteObject(HGDIOBJ(state.icon_font.0)) };
        }
        state.icon_font = font;
        state.icon_dpi = dpi;
        font
    }

    /// Place the panel and both fields for a client `width`, with the bar's top at `top`, give
    /// them the interface `font`, and apply the visibility flags.
    pub fn layout(&self, width: i32, top: i32, font: HFONT) {
        with_panel_state(self.panel, |state| {
            Self::ensure_icon_font(state, self.dpi);
        });
        // SAFETY: The panel and fields are live children; WM_SETFONT does not take ownership.
        unsafe {
            let _ = SendMessageW(self.panel, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            for field in [self.query, self.replace] {
                let _ = SendMessageW(field, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
                let _ = SendMessageW(field, EM_SETMARGINS, WPARAM(EC_LEFTRIGHT), LPARAM(0));
            }
        }
        let widths = panel_control_widths(self.panel);
        let layout = find_bar_layout::compute(width, self.dpi, widths);
        let height = find_bar_layout::bar_height(self.dpi, self.expanded);
        let expanded = self.expanded;
        with_panel_state(self.panel, |state| {
            state.expanded = expanded;
            state.history_open = false;
            state.history_selected = None;
            state.hover = None;
            state.pressed = None;
            state.tracking_mouse = false;
            if !expanded
                && matches!(
                    state.focus,
                    Some(Focus::ReplaceField | Focus::ReplaceButton | Focus::ReplaceAll)
                )
            {
                state.focus = None;
            }
        });
        // SAFETY: `panel`, `query` and `replace` are live child windows; MoveWindow only
        // applies bounds and repaints.
        unsafe {
            let _ = MoveWindow(self.panel, 0, top, width, height, true);
        }
        let query_rect = find_bar_layout::query_edit_rect(layout.query, self.dpi);
        let replace_rect = find_bar_layout::replace_edit_rect(layout.replace, self.dpi);
        place_rect(self.query, &query_rect);
        place_rect(self.replace, &replace_rect);
        apply_panel_region(self.panel, width, height, None);
        set_shown(self.panel, self.visible);
        set_shown(self.query, self.visible);
        set_shown(self.replace, self.visible && self.expanded);
    }

    /// Put the caret in the search field and select its text, ready to type over.
    pub fn focus_query(&self) {
        if with_panel_state(self.panel, |state| state.history_open).unwrap_or(false) {
            close_history(self.panel);
        }
        // SAFETY: `query` is a live child window; EM_SETSEL with 0 and -1 selects all.
        let _ = unsafe { SendMessageW(self.query, EM_SETSEL, WPARAM(0), LPARAM(-1)) };
        // SAFETY: `query` is a live child window; SetFocus takes no pointers.
        let _ = unsafe { SetFocus(self.query) };
    }

    /// Whether `focus` is one of the two text fields or the custom panel, where keys belong
    /// to the bar.
    pub fn owns_focus(&self, focus: HWND) -> bool {
        focus == self.query || focus == self.replace || focus == self.panel
    }

    /// The current search values, read from the fields and check boxes.
    pub fn fields(&self) -> SearchFields {
        let (match_case, wrap_around) =
            with_panel_state(self.panel, |state| (state.match_case, state.wrap_around))
                .unwrap_or((false, true));
        SearchFields {
            find: read_text(self.query),
            replace: read_text(self.replace),
            match_case,
            wrap_around,
        }
    }

    /// Show a short message next to the buttons, such as "Not found". Empty clears it.
    pub fn set_status(&self, text: &str) {
        with_panel_state(self.panel, |state| state.status = text.to_string());
        invalidate(self.panel);
    }

    /// Add an executed search to the session history, most recent first.
    pub fn remember_search(&self, query: &str) {
        with_panel_state(self.panel, |state| {
            remember_search(&mut state.history, query);
            state.history_selected = None;
        });
        invalidate(self.panel);
    }
}

/// Keep at most one entry per distinct search, newest first.
fn remember_search(history: &mut Vec<String>, query: &str) {
    if query.is_empty() {
        return;
    }
    if let Some(index) = history.iter().position(|entry| entry == query) {
        history.remove(index);
    }
    history.insert(0, query.to_string());
    history.truncate(find_bar_layout::HISTORY_MAX_ITEMS);
}

const FOCUS_ORDER: [Focus; 11] = [
    Focus::Expand,
    Focus::Query,
    Focus::History,
    Focus::Previous,
    Focus::Next,
    Focus::MatchCase,
    Focus::WrapAround,
    Focus::ReplaceField,
    Focus::ReplaceButton,
    Focus::ReplaceAll,
    Focus::Close,
];

fn focus_available(focus: Focus, expanded: bool) -> bool {
    expanded
        || !matches!(
            focus,
            Focus::ReplaceField | Focus::ReplaceButton | Focus::ReplaceAll
        )
}

/// Next focusable control after `current`, wrapping at both ends and skipping the replace row
/// while it is collapsed.
fn cycle_focus(current: Option<Focus>, backward: bool, expanded: bool) -> Focus {
    let len = FOCUS_ORDER.len() as i32;
    let start = match current {
        Some(current) => FOCUS_ORDER
            .iter()
            .position(|&focus| focus == current)
            .map(|index| index as i32)
            .unwrap_or(if backward { 0 } else { -1 }),
        None => {
            if backward {
                0
            } else {
                -1
            }
        }
    };
    let step = if backward { -1 } else { 1 };
    let mut index = start;
    for _ in 0..len {
        index = (index + step).rem_euclid(len);
        let candidate = FOCUS_ORDER[index as usize];
        if focus_available(candidate, expanded) {
            return candidate;
        }
    }
    Focus::Query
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

fn with_panel_state<R>(hwnd: HWND, f: impl FnOnce(&mut PanelState) -> R) -> Option<R> {
    // SAFETY: `GWLP_USERDATA` holds either null or a boxed `PanelState` owned by `hwnd`.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut PanelState;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ptr` is valid on the UI thread until `WM_NCDESTROY`.
    Some(f(unsafe { &mut *ptr }))
}

fn invalidate(hwnd: HWND) {
    // SAFETY: `hwnd` is a live child window; a null rect invalidates its whole client area.
    let _ = unsafe { InvalidateRect(hwnd, None, false) };
}

fn release_panel_capture(hwnd: HWND) {
    // SAFETY: GetCapture/ReleaseCapture take no pointers and act on the current thread.
    unsafe {
        if GetCapture() == hwnd {
            let _ = ReleaseCapture();
        }
    }
}

fn place_rect(hwnd: HWND, rect: &RECT) {
    let width = (rect.right - rect.left).max(0);
    let height = (rect.bottom - rect.top).max(0);
    // SAFETY: `hwnd` is a live child window; MoveWindow only applies bounds and repaints.
    let _ = unsafe { MoveWindow(hwnd, rect.left, rect.top, width, height, true) };
}

fn set_shown(hwnd: HWND, shown: bool) {
    // SAFETY: `hwnd` is a live child window; ShowWindow takes no pointers.
    let _ = unsafe { ShowWindow(hwnd, if shown { SW_SHOWNORMAL } else { SW_HIDE }) };
}

fn set_window_text(hwnd: HWND, text: &str) {
    let wide = to_wide_null(text);
    // SAFETY: `hwnd` is a live child; `wide` is a null-terminated UTF-16 buffer that outlives
    // the synchronous call.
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

fn key_down(vkey: u16) -> bool {
    // SAFETY: GetKeyState takes a virtual-key code and no pointers; a negative result means down.
    let state = unsafe { GetKeyState(i32::from(vkey)) };
    state < 0
}

fn panel_dpi(hwnd: HWND) -> u32 {
    // SAFETY: `hwnd` is a live window; GetDpiForWindow takes no pointers.
    unsafe { GetDpiForWindow(hwnd) }.max(96)
}

fn select_font(hdc: HDC, font: HFONT) -> Option<HGDIOBJ> {
    if font.0.is_null() {
        return None;
    }
    // SAFETY: `hdc` is a valid device context and `font` is selected only for measurement or
    // painting; the caller restores the returned previous object.
    let old = unsafe { SelectObject(hdc, HGDIOBJ(font.0)) };
    (!old.0.is_null()).then_some(old)
}

fn measure_text(hdc: HDC, text: &str) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    // SAFETY: `hdc` is a valid device context; `wide` and `size` are live for the call.
    let ok = unsafe { GetTextExtentPoint32W(hdc, &wide, &mut size) }.as_bool();
    if ok {
        size.cx.max(0)
    } else {
        0
    }
}

fn measure_control_widths(hwnd: HWND, state: &PanelState, dpi: u32) -> ControlWidths {
    let s = |value: i32| scale_for_dpi(value, dpi);
    // SAFETY: `hwnd` is live; GetDC returns a DC for the panel and is released below.
    let hdc = unsafe { GetDC(hwnd) };
    if hdc.is_invalid() {
        return ControlWidths {
            match_case: s(CHECK_EXTRA),
            wrap_around: s(CHECK_EXTRA),
            replace: s(BUTTON_EXTRA),
            replace_all: s(BUTTON_EXTRA),
        };
    }
    let old_font = select_font(hdc, state.font);
    let widths = ControlWidths {
        match_case: measure_text(hdc, &state.labels.match_case) + s(CHECK_EXTRA),
        wrap_around: measure_text(hdc, &state.labels.wrap_around) + s(CHECK_EXTRA),
        replace: measure_text(hdc, &state.labels.replace) + s(BUTTON_EXTRA),
        replace_all: measure_text(hdc, &state.labels.replace_all) + s(BUTTON_EXTRA),
    };
    if let Some(old) = old_font {
        // SAFETY: `old` was returned by SelectObject on this DC.
        let _ = unsafe { SelectObject(hdc, old) };
    }
    // SAFETY: `hdc` came from GetDC on `hwnd` and is released once here.
    let _ = unsafe { ReleaseDC(hwnd, hdc) };
    widths
}

fn panel_control_widths(panel: HWND) -> ControlWidths {
    let dpi = panel_dpi(panel);
    with_panel_state(panel, |state| measure_control_widths(panel, state, dpi)).unwrap_or(
        ControlWidths {
            match_case: scale_for_dpi(CHECK_EXTRA, dpi),
            wrap_around: scale_for_dpi(CHECK_EXTRA, dpi),
            replace: scale_for_dpi(BUTTON_EXTRA, dpi),
            replace_all: scale_for_dpi(BUTTON_EXTRA, dpi),
        },
    )
}

fn panel_layout(hwnd: HWND, state: &PanelState, dpi: u32) -> find_bar_layout::BarLayout {
    let mut client = RECT::default();
    // SAFETY: `hwnd` is live and `client` is writable.
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let width = (client.right - client.left).max(0);
    let widths = measure_control_widths(hwnd, state, dpi);
    find_bar_layout::compute(width, dpi, widths)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MouseDown {
    None,
    PressControl(Control),
    FocusField(usize),
    PopupItem(usize),
    ClosePopupOnly,
    DropPopupThen(Hit),
}

fn rect_contains(rect: RECT, x: i32, y: i32) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

fn cursor_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

fn request_mouse_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: `hwnd` is live and `tme` is properly sized and initialized.
    let _ = unsafe { TrackMouseEvent(&mut tme) };
}

fn control_id(control: Control) -> usize {
    match control {
        Control::Expand => EXPAND_BUTTON_ID,
        Control::History => HISTORY_BUTTON_ID,
        Control::Previous => PREVIOUS_BUTTON_ID,
        Control::Next => NEXT_BUTTON_ID,
        Control::MatchCase => MATCH_CASE_ID,
        Control::WrapAround => WRAP_AROUND_ID,
        Control::Close => CLOSE_BUTTON_ID,
        Control::ReplaceButton => REPLACE_BUTTON_ID,
        Control::ReplaceAll => REPLACE_ALL_BUTTON_ID,
    }
}

fn hit_test_panel(hwnd: HWND, state: &PanelState, x: i32, y: i32) -> Hit {
    let dpi = panel_dpi(hwnd);
    let mut client = RECT::default();
    // SAFETY: `hwnd` is live and `client` is writable.
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let width = (client.right - client.left).max(0);
    let layout = panel_layout(hwnd, state, dpi);
    if state.history_open {
        let popup =
            find_bar_layout::history_popup_rect(width, layout.query, state.history.len(), dpi);
        if rect_contains(popup, x, y) {
            if state.history.is_empty() {
                return Hit::PopupEmpty;
            }
            return match find_bar_layout::history_item_at(y - popup.top, state.history.len(), dpi) {
                Some(index) => Hit::HistoryItem(index),
                None => Hit::PopupEmpty,
            };
        }
    }
    let hit_control = |slot: Slot, row: usize, control: Control| {
        rect_contains(find_bar_layout::control_rect(slot, row, dpi), x, y)
            .then_some(Hit::Control(control))
    };
    if let Some(hit) = hit_control(layout.expand, 0, Control::Expand)
        .or_else(|| hit_control(layout.history, 0, Control::History))
        .or_else(|| hit_control(layout.previous, 0, Control::Previous))
        .or_else(|| hit_control(layout.next, 0, Control::Next))
        .or_else(|| hit_control(layout.match_case, 0, Control::MatchCase))
        .or_else(|| hit_control(layout.wrap_around, 0, Control::WrapAround))
        .or_else(|| hit_control(layout.close, 0, Control::Close))
    {
        return hit;
    }
    if state.expanded {
        if let Some(hit) = hit_control(layout.replace_button, 1, Control::ReplaceButton)
            .or_else(|| hit_control(layout.replace_all, 1, Control::ReplaceAll))
        {
            return hit;
        }
    }
    if rect_contains(find_bar_layout::field_rect(layout.query, 0, dpi), x, y) {
        return Hit::Field(0);
    }
    if state.expanded && rect_contains(find_bar_layout::field_rect(layout.replace, 1, dpi), x, y) {
        return Hit::Field(1);
    }
    Hit::PopupEmpty
}

fn focus_field(panel: HWND, row: usize) {
    let edit = with_panel_state(
        panel,
        |state| if row == 0 { state.query } else { state.replace },
    )
    .unwrap_or_default();
    if edit.0.is_null() {
        return;
    }
    with_panel_state(panel, |state| state.focus = None);
    // SAFETY: `edit` is a live child of `panel`; SetFocus takes no pointers.
    let _ = unsafe { SetFocus(edit) };
    invalidate(panel);
}

fn apply_focus(panel: HWND, target: Focus) {
    if target == Focus::Query {
        focus_field(panel, 0);
        return;
    }
    if target == Focus::ReplaceField {
        focus_field(panel, 1);
        return;
    }
    with_panel_state(panel, |state| state.focus = Some(target));
    // SAFETY: `panel` is a live child window; SetFocus takes no pointers.
    let _ = unsafe { SetFocus(panel) };
    invalidate(panel);
}

fn move_panel_focus(panel: HWND, backward: bool) {
    let (current, expanded) =
        with_panel_state(panel, |state| (state.focus, state.expanded)).unwrap_or((None, false));
    let target = cycle_focus(current, backward, expanded);
    apply_focus(panel, target);
}

fn move_focus_from_field(panel: HWND, field: HWND, backward: bool) {
    let (current, expanded) = with_panel_state(panel, |state| {
        let current = if state.query == field {
            Some(Focus::Query)
        } else if state.replace == field {
            Some(Focus::ReplaceField)
        } else {
            None
        };
        (current, state.expanded)
    })
    .unwrap_or((None, false));
    let Some(current) = current else {
        return;
    };
    let target = cycle_focus(Some(current), backward, expanded);
    apply_focus(panel, target);
}

fn resize_panel_for_popup(hwnd: HWND) {
    let payload = with_panel_state(hwnd, |state| {
        let dpi = panel_dpi(hwnd);
        let mut client = RECT::default();
        // SAFETY: `hwnd` is live and `client` is writable.
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        let width = (client.right - client.left).max(1);
        let bar_height = find_bar_layout::bar_height(dpi, state.expanded);
        let popup = if state.history_open {
            let layout = panel_layout(hwnd, state, dpi);
            Some(find_bar_layout::history_popup_rect(
                width,
                layout.query,
                state.history.len(),
                dpi,
            ))
        } else {
            None
        };
        let height = popup.map_or(bar_height, |popup| bar_height.max(popup.bottom));
        (width, height, bar_height, popup)
    });
    let Some((width, height, bar_height, popup)) = payload else {
        return;
    };
    // SAFETY: `hwnd` is the live find-bar panel; SetWindowPos changes only its position,
    // resizes its height to fit the dropdown and raises it above document EDIT siblings.
    let flags = if popup.is_some() {
        SWP_NOMOVE | SWP_NOACTIVATE
    } else {
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    };
    // SAFETY: `hwnd` is the live find-bar panel and `flags` are valid positioning flags. The
    // result is ignored because a failed raise/resize leaves the panel at its previous bounds.
    let _ = unsafe { SetWindowPos(hwnd, HWND_TOP, 0, 0, width, height, flags) };
    apply_panel_region(hwnd, width, bar_height, popup);
}

/// Clip the panel to the bar strip plus the history dropdown while it is open, so the panel's
/// extended height never covers the editor between the two.
fn apply_panel_region(hwnd: HWND, width: i32, bar_height: i32, popup: Option<RECT>) {
    let null_region = HRGN(std::ptr::null_mut());
    let Some(popup) = popup else {
        // SAFETY: `hwnd` is a live panel; a null region removes any existing clip region.
        let _ = unsafe { SetWindowRgn(hwnd, null_region, true) };
        return;
    };
    // SAFETY: Both regions are created here; SetWindowRgn takes ownership of `bar` on success
    // and redraws the panel. Failed creations and a failed call are deleted explicitly.
    unsafe {
        let bar = CreateRectRgn(0, 0, width, bar_height);
        let extra = CreateRectRgn(popup.left, popup.top, popup.right, popup.bottom);
        if bar.0.is_null() || extra.0.is_null() {
            if !bar.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(bar.0));
            }
            if !extra.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(extra.0));
            }
            let _ = SetWindowRgn(hwnd, null_region, true);
            return;
        }
        let _ = CombineRgn(bar, bar, extra, RGN_OR);
        let _ = DeleteObject(HGDIOBJ(extra.0));
        if SetWindowRgn(hwnd, bar, true) == 0 {
            let _ = DeleteObject(HGDIOBJ(bar.0));
            let _ = SetWindowRgn(hwnd, null_region, true);
        }
    }
}

fn repaint_below_panel(panel: HWND, popup: &RECT) {
    let main = with_panel_state(panel, |state| state.main_hwnd).unwrap_or_default();
    if main.0.is_null() {
        return;
    }
    let mut top_left = POINT {
        x: popup.left,
        y: popup.top,
    };
    let mut bottom_right = POINT {
        x: popup.right,
        y: popup.bottom,
    };
    // SAFETY: Both windows are live and the two points are writable; the API only converts
    // coordinates. The resulting rect lies within the main window's client area.
    unsafe {
        let _ = ClientToScreen(panel, &mut top_left);
        let _ = ClientToScreen(panel, &mut bottom_right);
        let _ = ScreenToClient(main, &mut top_left);
        let _ = ScreenToClient(main, &mut bottom_right);
        let rect = RECT {
            left: top_left.x,
            top: top_left.y,
            right: bottom_right.x,
            bottom: bottom_right.y,
        };
        let _ = RedrawWindow(
            main,
            Some(&rect as *const RECT),
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN,
        );
    }
}

fn open_history(hwnd: HWND) {
    let opened = with_panel_state(hwnd, |state| {
        if state.history_open {
            return false;
        }
        state.history_open = true;
        state.history_selected = None;
        state.pressed = None;
        state.hover = None;
        true
    })
    .unwrap_or(false);
    if !opened {
        return;
    }
    resize_panel_for_popup(hwnd);
    let query = with_panel_state(hwnd, |state| state.query).unwrap_or_default();
    if !query.0.is_null() {
        // SAFETY: `query` is a live EDIT child; SetFocus takes no pointers.
        let _ = unsafe { SetFocus(query) };
    }
    invalidate(hwnd);
}

fn close_history(hwnd: HWND) {
    let popup = with_panel_state(hwnd, |state| {
        if !state.history_open {
            return None;
        }
        let dpi = panel_dpi(hwnd);
        let mut client = RECT::default();
        // SAFETY: `hwnd` is live and `client` is writable.
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        let width = (client.right - client.left).max(0);
        let layout = panel_layout(hwnd, state, dpi);
        let popup =
            find_bar_layout::history_popup_rect(width, layout.query, state.history.len(), dpi);
        state.history_open = false;
        state.history_selected = None;
        state.pressed = None;
        state.hover = None;
        Some(popup)
    })
    .flatten();
    let Some(popup) = popup else {
        return;
    };
    resize_panel_for_popup(hwnd);
    invalidate(hwnd);
    repaint_below_panel(hwnd, &popup);
}

fn apply_history(hwnd: HWND, index: usize) {
    let payload = with_panel_state(hwnd, |state| {
        state
            .history
            .get(index)
            .map(|entry| (state.query, entry.clone()))
    })
    .flatten();
    let Some((query, entry)) = payload else {
        return;
    };
    set_window_text(query, &entry);
    // SAFETY: `query` is a live EDIT child; EM_SETSEL selects the whole entry.
    let _ = unsafe { SendMessageW(query, EM_SETSEL, WPARAM(0), LPARAM(-1)) };
    close_history(hwnd);
    if !query.0.is_null() {
        // SAFETY: `query` is a live EDIT child; SetFocus takes no pointers.
        let _ = unsafe { SetFocus(query) };
    }
    invalidate(hwnd);
}

fn toggle_option(hwnd: HWND, match_case: bool) {
    with_panel_state(hwnd, |state| {
        if match_case {
            state.match_case = !state.match_case;
        } else {
            state.wrap_around = !state.wrap_around;
        }
    });
    invalidate(hwnd);
}

fn activate_bar_button(hwnd: HWND, control: Control) {
    if control == Control::Close {
        close_history(hwnd);
    }
    let Some(main) = with_panel_state(hwnd, |state| state.main_hwnd) else {
        return;
    };
    let id = control_id(control);
    let wparam = WPARAM(id | ((BN_CLICKED as usize) << 16));
    // SAFETY: `main` is the live main window; WM_COMMAND reaches its command router, which
    // maps the button id to the same find-bar action as before.
    let _ = unsafe { SendMessageW(main, WM_COMMAND, wparam, LPARAM(hwnd.0 as isize)) };
}

fn activate_hit(hwnd: HWND, hit: Hit) {
    match hit {
        Hit::HistoryItem(index) => apply_history(hwnd, index),
        Hit::Control(Control::MatchCase) => toggle_option(hwnd, true),
        Hit::Control(Control::WrapAround) => toggle_option(hwnd, false),
        Hit::Control(Control::History) => {
            if with_panel_state(hwnd, |state| state.history_open).unwrap_or(false) {
                close_history(hwnd);
            } else {
                open_history(hwnd);
            }
        }
        Hit::Control(control) => activate_bar_button(hwnd, control),
        Hit::Field(row) => focus_field(hwnd, row),
        Hit::PopupEmpty => {}
    }
}

fn begin_bar_press(hwnd: HWND, hit: Hit) {
    match hit {
        Hit::Control(control) => {
            with_panel_state(hwnd, |state| {
                state.focus = Some(Focus::from(control));
                state.pressed = Some(Hit::Control(control));
                state.hover = Some(Hit::Control(control));
            });
            // SAFETY: `hwnd` is a live child; focus and capture take no pointers.
            unsafe {
                let _ = SetFocus(hwnd);
                let _ = SetCapture(hwnd);
            }
            invalidate(hwnd);
        }
        Hit::Field(row) => focus_field(hwnd, row),
        _ => {}
    }
}

fn handle_panel_mouse_move(hwnd: HWND, lparam: LPARAM) {
    let (x, y) = cursor_xy(lparam);
    let changed = with_panel_state(hwnd, |state| {
        if !state.tracking_mouse {
            request_mouse_leave(hwnd);
            state.tracking_mouse = true;
        }
        let hover = match hit_test_panel(hwnd, state, x, y) {
            Hit::Control(control) => Some(Hit::Control(control)),
            Hit::HistoryItem(index) => Some(Hit::HistoryItem(index)),
            _ => None,
        };
        let changed = state.hover != hover;
        state.hover = hover;
        changed
    })
    .unwrap_or(false);
    if changed {
        invalidate(hwnd);
    }
}

fn handle_panel_mouse_down(hwnd: HWND, lparam: LPARAM) {
    let (x, y) = cursor_xy(lparam);
    let action = with_panel_state(hwnd, |state| {
        let hit = hit_test_panel(hwnd, state, x, y);
        if state.history_open {
            return match hit {
                Hit::HistoryItem(index) => {
                    state.history_selected = Some(index);
                    state.pressed = Some(Hit::HistoryItem(index));
                    MouseDown::PopupItem(index)
                }
                Hit::PopupEmpty => MouseDown::None,
                Hit::Control(Control::History) => MouseDown::ClosePopupOnly,
                other => MouseDown::DropPopupThen(other),
            };
        }
        match hit {
            Hit::Control(control) => {
                state.focus = Some(Focus::from(control));
                state.pressed = Some(Hit::Control(control));
                state.hover = Some(Hit::Control(control));
                MouseDown::PressControl(control)
            }
            Hit::Field(row) => MouseDown::FocusField(row),
            _ => MouseDown::None,
        }
    })
    .unwrap_or(MouseDown::None);
    match action {
        MouseDown::PopupItem(_) => {
            // SAFETY: `hwnd` is a live child; SetCapture takes no pointers.
            let _ = unsafe { SetCapture(hwnd) };
            invalidate(hwnd);
        }
        MouseDown::ClosePopupOnly => close_history(hwnd),
        MouseDown::DropPopupThen(hit) => {
            close_history(hwnd);
            begin_bar_press(hwnd, hit);
        }
        MouseDown::PressControl(_) => {
            // SAFETY: `hwnd` is a live child; focus and capture take no pointers.
            unsafe {
                let _ = SetFocus(hwnd);
                let _ = SetCapture(hwnd);
            }
            invalidate(hwnd);
        }
        MouseDown::FocusField(row) => focus_field(hwnd, row),
        MouseDown::None => {}
    }
}

fn handle_panel_mouse_up(hwnd: HWND, lparam: LPARAM) {
    let (x, y) = cursor_xy(lparam);
    let released = with_panel_state(hwnd, |state| {
        let pressed = state.pressed.take()?;
        let hit = hit_test_panel(hwnd, state, x, y);
        (hit == pressed).then_some(pressed)
    })
    .flatten();
    release_panel_capture(hwnd);
    if let Some(hit) = released {
        activate_hit(hwnd, hit);
    }
    invalidate(hwnd);
}

fn activate_focused(hwnd: HWND) {
    let focus = with_panel_state(hwnd, |state| state.focus).flatten();
    match focus {
        Some(Focus::Query) => focus_field(hwnd, 0),
        Some(Focus::ReplaceField) => focus_field(hwnd, 1),
        Some(focus) => {
            if let Some(control) = focus.control() {
                activate_hit(hwnd, Hit::Control(control));
            }
        }
        None => {}
    }
}

fn handle_panel_keydown(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    let vkey = wparam.0 as u16;
    let shift = key_down(VK_SHIFT.0);
    let repeat = (lparam.0 & (1 << 30)) != 0;
    with_panel_state(hwnd, |state| state.pending_char = None);
    let history_open = with_panel_state(hwnd, |state| state.history_open).unwrap_or(false);
    if history_open {
        match history_key(vkey) {
            Some(HistoryKey::Previous) => {
                with_panel_state(hwnd, |state| {
                    state.history_selected =
                        step_history(state.history_selected, state.history.len(), false);
                });
                invalidate(hwnd);
                return;
            }
            Some(HistoryKey::Next) => {
                with_panel_state(hwnd, |state| {
                    state.history_selected =
                        step_history(state.history_selected, state.history.len(), true);
                });
                invalidate(hwnd);
                return;
            }
            Some(HistoryKey::Accept) => {
                let selected = with_panel_state(hwnd, |state| state.history_selected).flatten();
                if let Some(index) = selected {
                    apply_history(hwnd, index);
                } else {
                    close_history(hwnd);
                }
                return;
            }
            Some(HistoryKey::Dismiss) => {
                close_history(hwnd);
                return;
            }
            None => close_history(hwnd),
        }
    }
    if vkey == VK_TAB.0 {
        move_panel_focus(hwnd, shift);
        return;
    }
    let ctrl = key_down(VK_CONTROL.0);
    if let Some(key) = field_key(vkey, ctrl, shift) {
        if let Some(code) = shortcut_char(key) {
            with_panel_state(hwnd, |state| state.pending_char = Some(code));
        }
        if let Some(main) = with_panel_state(hwnd, |state| state.main_hwnd) {
            crate::window::handle_field_key(main, key);
        }
        return;
    }
    if repeat {
        return;
    }
    match vkey {
        v if v == VK_RETURN.0 || v == VK_SPACE.0 => activate_focused(hwnd),
        _ => {}
    }
}

fn handle_field_history_key(panel: HWND, field: HWND, vkey: u16) -> bool {
    let open = with_panel_state(panel, |state| state.history_open && state.query == field)
        .unwrap_or(false);
    if !open {
        return false;
    }
    match history_key(vkey) {
        Some(HistoryKey::Previous) => {
            with_panel_state(panel, |state| {
                state.history_selected =
                    step_history(state.history_selected, state.history.len(), false);
            });
            invalidate(panel);
            true
        }
        Some(HistoryKey::Next) => {
            with_panel_state(panel, |state| {
                state.history_selected =
                    step_history(state.history_selected, state.history.len(), true);
            });
            invalidate(panel);
            true
        }
        Some(HistoryKey::Accept) => {
            let selected = with_panel_state(panel, |state| state.history_selected).flatten();
            if let Some(index) = selected {
                apply_history(panel, index);
                true
            } else {
                close_history(panel);
                false
            }
        }
        Some(HistoryKey::Dismiss) => {
            close_history(panel);
            true
        }
        None => {
            close_history(panel);
            false
        }
    }
}

/// Keys typed in a find field: history arrows while the dropdown is open, Tab to move focus,
/// Enter, F3, Esc and Ctrl+F/H go to the bar; everything else stays with the field.
unsafe extern "system" fn field_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    refdata: usize,
) -> LRESULT {
    if id == FIELD_SUBCLASS_ID {
        match msg {
            WM_KEYDOWN => {
                let vkey = wparam.0 as u16;
                let shift = key_down(VK_SHIFT.0);
                // SAFETY: `hwnd` is the live EDIT field; GetParent returns its panel parent.
                let panel = unsafe { GetParent(hwnd) }.unwrap_or_default();
                if !panel.0.is_null() {
                    with_panel_state(panel, |state| state.pending_char = None);
                }
                if !panel.0.is_null() && handle_field_history_key(panel, hwnd, vkey) {
                    return LRESULT(0);
                }
                if vkey == VK_TAB.0 {
                    if !panel.0.is_null() {
                        move_focus_from_field(panel, hwnd, shift);
                    }
                    return LRESULT(0);
                }
                let ctrl = key_down(VK_CONTROL.0);
                if let Some(key) = field_key(vkey, ctrl, shift) {
                    if !panel.0.is_null() {
                        if let Some(code) = shortcut_char(key) {
                            with_panel_state(panel, |state| state.pending_char = Some(code));
                        }
                    }
                    let main = HWND(refdata as *mut c_void);
                    if !main.0.is_null() {
                        crate::window::handle_field_key(main, key);
                    }
                    return LRESULT(0);
                }
            }
            WM_CHAR => {
                // SAFETY: `hwnd` is the live EDIT field; GetParent returns its panel parent.
                let panel = unsafe { GetParent(hwnd) }.unwrap_or_default();
                let pending = if panel.0.is_null() {
                    None
                } else {
                    with_panel_state(panel, |state| state.pending_char.take()).flatten()
                };
                if swallowed_char(wparam.0, pending) {
                    return LRESULT(0);
                }
            }
            WM_LBUTTONDOWN | WM_KILLFOCUS => {
                // SAFETY: `hwnd` is the live EDIT field; GetParent returns its panel parent.
                if let Ok(panel) = unsafe { GetParent(hwnd) } {
                    close_history(panel);
                }
            }
            _ => {}
        }
    }
    // SAFETY: DefSubclassProc forwards the unchanged parameters to the next procedure.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS) && id == FIELD_SUBCLASS_ID {
        // SAFETY: `hwnd` is the live EDIT field; GetParent returns its panel parent.
        if let Ok(panel) = unsafe { GetParent(hwnd) } {
            invalidate(panel);
        }
    }
    result
}

unsafe extern "system" fn panel_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_panel(hwnd);
            LRESULT(0)
        }
        WM_SETFONT => {
            let font = HFONT(wparam.0 as *mut c_void);
            with_panel_state(hwnd, |state| state.font = font);
            if lparam.0 != 0 {
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut c_void);
            theme::color_find_field_control(hdc);
            let brush = theme::solid_brush(hdc, theme::FIELD_SURFACE_COLOR);
            LRESULT(brush.0 as isize)
        }
        WM_COMMAND => {
            let notification = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if notification == EN_SETFOCUS || notification == EN_KILLFOCUS {
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            handle_panel_mouse_move(hwnd, lparam);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let changed = with_panel_state(hwnd, |state| {
                let changed = state.hover.is_some();
                state.hover = None;
                state.tracking_mouse = false;
                changed
            })
            .unwrap_or(false);
            if changed {
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            handle_panel_mouse_down(hwnd, lparam);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            handle_panel_mouse_up(hwnd, lparam);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            let changed = with_panel_state(hwnd, |state| {
                let changed = state.pressed.is_some();
                state.pressed = None;
                changed
            })
            .unwrap_or(false);
            if changed {
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            handle_panel_keydown(hwnd, wparam, lparam);
            LRESULT(0)
        }
        WM_CHAR => LRESULT(0),
        WM_SETFOCUS => {
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            with_panel_state(hwnd, |state| {
                state.focus = None;
                state.pressed = None;
            });
            release_panel_capture(hwnd);
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: Reclaim the `PanelState` boxed in `create`.
            let ptr = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut PanelState;
            if !ptr.is_null() {
                drop(unsafe { Box::from_raw(ptr) });
            }
            // SAFETY: `hwnd` is the live window finishing destruction; default processing
            // completes `WM_NCDESTROY`.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => {
            // SAFETY: `hwnd` is the live window; unhandled messages are forwarded unchanged.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

fn fill_round(hdc: HDC, rect: RECT, radius: i32, color: windows::Win32::Foundation::COLORREF) {
    // SAFETY: `hdc` is a live DC; `DC_BRUSH` and `NULL_PEN` are shared stock objects. The
    // stock `DC_PEN` is selected again so later line helpers keep working.
    unsafe {
        let _ = SelectObject(hdc, GetStockObject(DC_BRUSH));
        let _ = SetDCBrushColor(hdc, color);
        let _ = SelectObject(hdc, GetStockObject(NULL_PEN));
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius * 2,
            radius * 2,
        );
        let _ = SelectObject(hdc, GetStockObject(DC_PEN));
    }
}

fn frame_round(hdc: HDC, rect: RECT, radius: i32, color: windows::Win32::Foundation::COLORREF) {
    // SAFETY: `hdc` is a live DC; `DC_PEN` and `NULL_BRUSH` are shared stock objects. The
    // stock `DC_BRUSH` is selected again so later fills keep working.
    unsafe {
        let _ = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = SetDCPenColor(hdc, color);
        let _ = SelectObject(hdc, GetStockObject(DC_PEN));
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius * 2,
            radius * 2,
        );
        let _ = SelectObject(hdc, GetStockObject(DC_BRUSH));
    }
}

fn draw_line(
    hdc: HDC,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: windows::Win32::Foundation::COLORREF,
) {
    // SAFETY: `hdc` is a live DC; `DC_PEN` is a shared stock pen whose color is per-DC.
    unsafe {
        let _ = SelectObject(hdc, GetStockObject(DC_PEN));
        let _ = SetDCPenColor(hdc, color);
        let _ = MoveToEx(hdc, x1, y1, None);
        let _ = LineTo(hdc, x2, y2);
    }
}

fn draw_glyph(
    hdc: HDC,
    font: HFONT,
    rect: RECT,
    glyph: char,
    color: windows::Win32::Foundation::COLORREF,
) -> bool {
    let Some(old_font) = select_font(hdc, font) else {
        return false;
    };
    let mut text = [glyph as u16];
    let mut area = rect;
    // SAFETY: `hdc` is a live DC; `text` and `area` are live buffers for this call; `old_font`
    // was returned by SelectObject on this DC and is restored before returning.
    unsafe {
        let _ = SetTextColor(hdc, color);
        let _ = DrawTextW(
            hdc,
            &mut text,
            &mut area,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        let _ = SelectObject(hdc, old_font);
    }
    true
}

fn draw_text_rect(
    hdc: HDC,
    text: &str,
    rect: RECT,
    color: windows::Win32::Foundation::COLORREF,
    format: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    if text.is_empty() {
        return;
    }
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut area = rect;
    // SAFETY: `hdc` is a live DC; `wide` and `area` are live writable buffers for this call.
    unsafe {
        let _ = SetTextColor(hdc, color);
        let _ = DrawTextW(hdc, &mut wide, &mut area, format);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chevron {
    Up,
    Down,
}

fn draw_chevron(
    hdc: HDC,
    center: (i32, i32),
    arm_x: i32,
    arm_y: i32,
    direction: Chevron,
    color: windows::Win32::Foundation::COLORREF,
) {
    let (cx, cy) = center;
    let dy = match direction {
        Chevron::Up => arm_y,
        Chevron::Down => -arm_y,
    };
    draw_line(hdc, cx - arm_x, cy + dy, cx, cy - dy, color);
    draw_line(hdc, cx, cy - dy, cx + arm_x, cy + dy, color);
}

fn draw_close_icon(
    hdc: HDC,
    center: (i32, i32),
    arm: i32,
    color: windows::Win32::Foundation::COLORREF,
) {
    let (cx, cy) = center;
    draw_line(hdc, cx - arm, cy - arm, cx + arm, cy + arm, color);
    draw_line(hdc, cx - arm, cy + arm, cx + arm, cy - arm, color);
}

fn draw_search_icon(
    hdc: HDC,
    center: (i32, i32),
    radius: i32,
    color: windows::Win32::Foundation::COLORREF,
) {
    let (cx, cy) = center;
    let offset = (radius * 3 / 4).max(1);
    // SAFETY: `hdc` is a live DC; stock brush and pen are shared objects and restored by callers.
    unsafe {
        let _ = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = SetDCPenColor(hdc, color);
        let _ = SelectObject(hdc, GetStockObject(DC_PEN));
        let _ = Ellipse(
            hdc,
            cx - radius,
            cy - radius,
            cx + radius + 1,
            cy + radius + 1,
        );
        let _ = SelectObject(hdc, GetStockObject(DC_BRUSH));
    }
    draw_line(
        hdc,
        cx + offset,
        cy + offset,
        cx + offset + (radius / 2).max(2),
        cy + offset + (radius / 2).max(2),
        color,
    );
}

fn draw_check_mark(hdc: HDC, rect: RECT, color: windows::Win32::Foundation::COLORREF) {
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let x0 = rect.left + width * 24 / 100;
    let y0 = rect.top + height * 55 / 100;
    let x1 = rect.left + width * 42 / 100;
    let y1 = rect.top + height * 73 / 100;
    let x2 = rect.left + width * 78 / 100;
    let y2 = rect.top + height * 30 / 100;
    draw_line(hdc, x0, y0, x1, y1, color);
    draw_line(hdc, x1, y1, x2, y2, color);
}

fn is_control_active(state: &PanelState, control: Control) -> (bool, bool, bool) {
    let hit = Hit::Control(control);
    let hovered = state.hover == Some(hit);
    let pressed = state.pressed == Some(hit);
    let focused = state.focus == Some(Focus::from(control));
    (hovered, pressed, focused)
}

fn paint_icon_button(
    hdc: HDC,
    rect: RECT,
    control: Control,
    state: &PanelState,
    dpi: u32,
    paint_icon: impl FnOnce(HDC, RECT, windows::Win32::Foundation::COLORREF),
) {
    let s = |value: i32| scale_for_dpi(value, dpi);
    let (hovered, pressed, focused) = is_control_active(state, control);
    let radius = s(CONTROL_RADIUS);
    if pressed {
        fill_round(hdc, rect, radius, theme::BORDER_COLOR);
    } else if hovered {
        fill_round(hdc, rect, radius, theme::HOVER_SURFACE_COLOR);
    }
    if focused {
        frame_round(hdc, rect, radius, theme::ACCENT_COLOR);
    }
    let color = if hovered || pressed || focused {
        theme::TEXT_COLOR
    } else {
        theme::MENU_TEXT_COLOR
    };
    paint_icon(hdc, rect, color);
}

fn paint_option(
    hdc: HDC,
    rect: RECT,
    control: Control,
    label: &str,
    checked: bool,
    state: &PanelState,
    dpi: u32,
) {
    let s = |value: i32| scale_for_dpi(value, dpi);
    let (hovered, pressed, focused) = is_control_active(state, control);
    let radius = s(CONTROL_RADIUS);
    if pressed {
        fill_round(hdc, rect, radius, theme::BORDER_COLOR);
    } else if hovered {
        fill_round(hdc, rect, radius, theme::HOVER_SURFACE_COLOR);
    }
    if focused {
        frame_round(hdc, rect, radius, theme::ACCENT_COLOR);
    }
    let box_size = s(CHECKBOX_SIZE);
    let left = rect.left + s(CHECKBOX_LEFT_PAD);
    let top = rect.top + (rect.bottom - rect.top - box_size) / 2;
    let box_rect = RECT {
        left,
        top,
        right: left + box_size,
        bottom: top + box_size,
    };
    let box_radius = s(3).max(1);
    if checked {
        fill_round(hdc, box_rect, box_radius, theme::ACCENT_COLOR);
        if !draw_glyph(
            hdc,
            state.icon_font,
            box_rect,
            CHECK_GLYPH,
            theme::BACKGROUND_COLOR,
        ) {
            draw_check_mark(hdc, box_rect, theme::BACKGROUND_COLOR);
        }
    } else {
        fill_round(hdc, box_rect, box_radius, theme::FIELD_SURFACE_COLOR);
        frame_round(
            hdc,
            box_rect,
            box_radius,
            if hovered || pressed {
                theme::TEXT_COLOR
            } else {
                theme::CHECK_BORDER_COLOR
            },
        );
    }
    let text_rect = RECT {
        left: box_rect.right + s(CHECKBOX_TEXT_GAP),
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    draw_text_rect(
        hdc,
        label,
        text_rect,
        theme::TEXT_COLOR,
        DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
}

fn paint_text_button(
    hdc: HDC,
    rect: RECT,
    label: &str,
    control: Control,
    state: &PanelState,
    dpi: u32,
) {
    let s = |value: i32| scale_for_dpi(value, dpi);
    let radius = s(CONTROL_RADIUS);
    let (hovered, pressed, focused) = is_control_active(state, control);
    if pressed {
        fill_round(hdc, rect, radius, theme::BORDER_COLOR);
    } else if hovered {
        fill_round(hdc, rect, radius, theme::HOVER_SURFACE_COLOR);
    }
    frame_round(
        hdc,
        rect,
        radius,
        if focused {
            theme::ACCENT_COLOR
        } else {
            theme::FIELD_BORDER_COLOR
        },
    );
    let text_rect = RECT {
        left: rect.left + s(6),
        top: rect.top,
        right: rect.right - s(6),
        bottom: rect.bottom,
    };
    draw_text_rect(
        hdc,
        label,
        text_rect,
        theme::TEXT_COLOR,
        DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
}

fn paint_field(hdc: HDC, rect: RECT, radius: i32, focused: bool) {
    fill_round(hdc, rect, radius, theme::FIELD_SURFACE_COLOR);
    frame_round(
        hdc,
        rect,
        radius,
        if focused {
            theme::ACCENT_COLOR
        } else {
            theme::FIELD_BORDER_COLOR
        },
    );
}

fn paint_contents(hwnd: HWND, hdc: HDC, width: i32, height: i32, state: &PanelState) {
    let s = |value: i32| scale_for_dpi(value, panel_dpi(hwnd));
    let dpi = panel_dpi(hwnd);
    let layout = panel_layout(hwnd, state, dpi);
    let bar_height = find_bar_layout::bar_height(dpi, state.expanded);
    let focus_hwnd = unsafe { GetFocus() };

    theme::fill_solid_rect(
        hdc,
        &RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        },
        theme::BACKGROUND_COLOR,
    );
    theme::fill_solid_rect(
        hdc,
        &RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: bar_height,
        },
        theme::SURFACE_COLOR,
    );
    let separator = s(1).max(1);
    theme::fill_solid_rect(
        hdc,
        &RECT {
            left: 0,
            top: (bar_height - separator).max(0),
            right: width,
            bottom: bar_height,
        },
        theme::BORDER_COLOR,
    );

    // SAFETY: `hdc` is the live memory DC; stock objects are restored before returning.
    let old_brush = unsafe { SelectObject(hdc, GetStockObject(DC_BRUSH)) };
    let old_pen = unsafe { SelectObject(hdc, GetStockObject(DC_PEN)) };
    let _ = unsafe { SetBkMode(hdc, TRANSPARENT) };
    let old_font = select_font(hdc, state.font);

    let field_radius = s(FIELD_RADIUS);
    let query_focused = focus_hwnd == state.query;
    let replace_focused = focus_hwnd == state.replace;
    let query_rect = find_bar_layout::field_rect(layout.query, 0, dpi);
    paint_field(hdc, query_rect, field_radius, query_focused);

    let icon_area = s(30);
    let icon_radius = s(4).max(2);
    let search_rect = RECT {
        left: query_rect.left,
        top: query_rect.top,
        right: query_rect.left + icon_area,
        bottom: query_rect.bottom,
    };
    if !draw_glyph(
        hdc,
        state.icon_font,
        search_rect,
        SEARCH_GLYPH,
        theme::MENU_TEXT_COLOR,
    ) {
        draw_search_icon(
            hdc,
            (
                query_rect.left + icon_area / 2,
                (query_rect.top + query_rect.bottom) / 2,
            ),
            icon_radius,
            theme::MENU_TEXT_COLOR,
        );
    }

    let history_rect = find_bar_layout::control_rect(layout.history, 0, dpi);
    let history_hovered = state.hover == Some(Hit::Control(Control::History));
    let history_pressed = state.pressed == Some(Hit::Control(Control::History));
    let history_focused = state.focus == Some(Focus::History);
    if history_pressed {
        fill_round(hdc, history_rect, s(4), theme::BORDER_COLOR);
    } else if history_hovered || state.history_open {
        fill_round(hdc, history_rect, s(4), theme::HOVER_SURFACE_COLOR);
    }
    if history_focused || state.history_open {
        frame_round(hdc, history_rect, s(4), theme::ACCENT_COLOR);
    }
    let history_center = (
        (history_rect.left + history_rect.right) / 2,
        (history_rect.top + history_rect.bottom) / 2,
    );
    let history_color =
        if history_hovered || history_pressed || history_focused || state.history_open {
            theme::TEXT_COLOR
        } else {
            theme::MENU_TEXT_COLOR
        };
    let history_glyph = if state.history_open {
        CHEVRON_UP_GLYPH
    } else {
        CHEVRON_DOWN_GLYPH
    };
    if !draw_glyph(
        hdc,
        state.icon_font,
        history_rect,
        history_glyph,
        history_color,
    ) {
        draw_chevron(
            hdc,
            history_center,
            s(4),
            s(2),
            if state.history_open {
                Chevron::Up
            } else {
                Chevron::Down
            },
            history_color,
        );
    }

    let expand_rect = find_bar_layout::control_rect(layout.expand, 0, dpi);
    paint_icon_button(
        hdc,
        expand_rect,
        Control::Expand,
        state,
        dpi,
        |hdc, rect, color| {
            let glyph = if state.expanded {
                CHEVRON_UP_GLYPH
            } else {
                CHEVRON_DOWN_GLYPH
            };
            if !draw_glyph(hdc, state.icon_font, rect, glyph, color) {
                let center = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
                draw_chevron(
                    hdc,
                    center,
                    s(4),
                    s(2),
                    if state.expanded {
                        Chevron::Up
                    } else {
                        Chevron::Down
                    },
                    color,
                );
            }
        },
    );

    let previous_rect = find_bar_layout::control_rect(layout.previous, 0, dpi);
    paint_icon_button(
        hdc,
        previous_rect,
        Control::Previous,
        state,
        dpi,
        |hdc, rect, color| {
            if !draw_glyph(hdc, state.icon_font, rect, CHEVRON_UP_GLYPH, color) {
                let center = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
                draw_chevron(hdc, center, s(4), s(2), Chevron::Up, color);
            }
        },
    );

    let next_rect = find_bar_layout::control_rect(layout.next, 0, dpi);
    paint_icon_button(
        hdc,
        next_rect,
        Control::Next,
        state,
        dpi,
        |hdc, rect, color| {
            if !draw_glyph(hdc, state.icon_font, rect, CHEVRON_DOWN_GLYPH, color) {
                let center = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
                draw_chevron(hdc, center, s(4), s(2), Chevron::Down, color);
            }
        },
    );

    let match_case_rect = find_bar_layout::control_rect(layout.match_case, 0, dpi);
    paint_option(
        hdc,
        match_case_rect,
        Control::MatchCase,
        &state.labels.match_case,
        state.match_case,
        state,
        dpi,
    );

    let wrap_around_rect = find_bar_layout::control_rect(layout.wrap_around, 0, dpi);
    paint_option(
        hdc,
        wrap_around_rect,
        Control::WrapAround,
        &state.labels.wrap_around,
        state.wrap_around,
        state,
        dpi,
    );

    let close_rect = find_bar_layout::control_rect(layout.close, 0, dpi);
    paint_icon_button(
        hdc,
        close_rect,
        Control::Close,
        state,
        dpi,
        |hdc, rect, color| {
            if !draw_glyph(hdc, state.icon_font, rect, CLOSE_GLYPH, color) {
                let center = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
                draw_close_icon(hdc, center, s(ICON_ARM), color);
            }
        },
    );

    if state.expanded {
        let replace_rect = find_bar_layout::field_rect(layout.replace, 1, dpi);
        paint_field(hdc, replace_rect, field_radius, replace_focused);
        let replace_button_rect = find_bar_layout::control_rect(layout.replace_button, 1, dpi);
        paint_text_button(
            hdc,
            replace_button_rect,
            &state.labels.replace,
            Control::ReplaceButton,
            state,
            dpi,
        );
        let replace_all_rect = find_bar_layout::control_rect(layout.replace_all, 1, dpi);
        paint_text_button(
            hdc,
            replace_all_rect,
            &state.labels.replace_all,
            Control::ReplaceAll,
            state,
            dpi,
        );
    }

    if let Some(slot) = layout.status {
        let status_rect = RECT {
            left: slot.x,
            top: find_bar_layout::row_top(dpi, 0),
            right: slot.right(),
            bottom: find_bar_layout::row_top(dpi, 0) + find_bar_layout::field_height(dpi),
        };
        draw_text_rect(
            hdc,
            &state.status,
            status_rect,
            theme::MUTED_TEXT_COLOR,
            DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }

    if state.history_open {
        let popup =
            find_bar_layout::history_popup_rect(width, layout.query, state.history.len(), dpi);
        let popup_radius = s(POPUP_RADIUS);
        fill_round(hdc, popup, popup_radius, theme::FIELD_SURFACE_COLOR);
        frame_round(hdc, popup, popup_radius, theme::FIELD_BORDER_COLOR);
        if state.history.is_empty() {
            let mut text_rect = popup;
            text_rect.left += s(POPUP_TEXT_PAD);
            text_rect.right -= s(POPUP_TEXT_PAD);
            draw_text_rect(
                hdc,
                &state.labels.no_history,
                text_rect,
                theme::MUTED_TEXT_COLOR,
                DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        } else {
            for (index, entry) in state.history.iter().enumerate() {
                let item = find_bar_layout::history_item_rect(popup, index, dpi);
                let hovered = state.hover == Some(Hit::HistoryItem(index));
                let selected = state.history_selected == Some(index);
                let pressed = state.pressed == Some(Hit::HistoryItem(index));
                if pressed {
                    fill_round(hdc, item, s(4), theme::BORDER_COLOR);
                } else if hovered || selected {
                    fill_round(hdc, item, s(4), theme::HOVER_SURFACE_COLOR);
                }
                let mut text_rect = item;
                text_rect.left += s(POPUP_TEXT_PAD);
                text_rect.right -= s(POPUP_TEXT_PAD);
                draw_text_rect(
                    hdc,
                    entry,
                    text_rect,
                    theme::TEXT_COLOR,
                    DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }
        }
    }

    if let Some(old) = old_font {
        // SAFETY: `old` was returned by SelectObject on this DC.
        let _ = unsafe { SelectObject(hdc, old) };
    }
    // SAFETY: Restores the objects that were selected when entering this function.
    unsafe {
        let _ = SelectObject(hdc, old_pen);
        let _ = SelectObject(hdc, old_brush);
    }
}

fn paint_panel(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: `hwnd` is live and `ps` is writable; EndPaint matches BeginPaint.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_invalid() {
        return;
    }
    let mut client = RECT::default();
    // SAFETY: `hwnd` is live and `client` is writable.
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let width = (client.right - client.left).max(1);
    let height = (client.bottom - client.top).max(1);
    // SAFETY: The memory DC and bitmap are created for this paint, deselected and deleted
    // before EndPaint; all failures fall back to painting nothing and ending the paint.
    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        if mem_dc.is_invalid() {
            let _ = EndPaint(hwnd, &ps);
            return;
        }
        let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
        if mem_bmp.0.is_null() {
            let _ = DeleteDC(mem_dc);
            let _ = EndPaint(hwnd, &ps);
            return;
        }
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));
        with_panel_state(hwnd, |state| {
            paint_contents(hwnd, mem_dc, width, height, state);
        });
        let _ = BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        let _ = SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_distinct_searches_newest_first_up_to_the_limit() {
        let mut history = Vec::new();
        remember_search(&mut history, "");
        assert!(history.is_empty());
        remember_search(&mut history, "one");
        remember_search(&mut history, "two");
        remember_search(&mut history, "one");
        assert_eq!(history, vec!["one", "two"]);
        for index in 0..find_bar_layout::HISTORY_MAX_ITEMS + 2 {
            remember_search(&mut history, &format!("q{index}"));
        }
        assert_eq!(history.len(), find_bar_layout::HISTORY_MAX_ITEMS);
        assert_eq!(history.first().map(String::as_str), Some("q9"));
    }

    #[test]
    fn keyboard_focus_order_wraps_and_skips_the_collapsed_replace_row() {
        assert_eq!(cycle_focus(None, false, false), Focus::Expand);
        assert_eq!(cycle_focus(Some(Focus::Expand), false, false), Focus::Query);
        assert_eq!(
            cycle_focus(Some(Focus::WrapAround), false, false),
            Focus::Close
        );
        assert_eq!(cycle_focus(Some(Focus::Close), false, false), Focus::Expand);
        assert_eq!(cycle_focus(Some(Focus::Expand), true, false), Focus::Close);
        assert_eq!(
            cycle_focus(Some(Focus::WrapAround), false, true),
            Focus::ReplaceField
        );
        assert_eq!(
            cycle_focus(Some(Focus::Close), true, true),
            Focus::ReplaceAll
        );
    }
}

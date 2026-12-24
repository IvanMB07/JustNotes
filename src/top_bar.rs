//! Custom dark Win32 tab bar and menu bar controls for JustNotes.

use std::mem::size_of;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC,
    GetStockObject, GetTextExtentPoint32W, InvalidateRect, LineTo, MoveToEx, ReleaseDC, RoundRect,
    ScreenToClient, SelectObject, SetBkMode, SetDCBrushColor, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DC_BRUSH, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC,
    HFONT, HGDIOBJ, NULL_PEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetCursorPos, GetWindowLongPtrW, IsZoomed,
    LoadCursorW, RegisterClassExW, SendMessageW, SetCursor, SetWindowLongPtrW, UnregisterClassW,
    CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HMENU, HTCAPTION, HTCLIENT, HTTOP,
    HTTOPLEFT, IDC_ARROW, IDC_SIZENS, IDC_SIZENWSE, SM_CXPADDEDBORDER, SM_CXSIZEFRAME,
    SM_CYSIZEFRAME, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_ERASEBKGND, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_PAINT, WM_SETCURSOR, WNDCLASSEXW, WNDCLASS_STYLES, WS_CHILD, WS_VISIBLE,
};

use crate::theme;
use crate::win32::to_wide_null;

/// Logical height of the tab bar at 96 DPI.
pub const TAB_BAR_HEIGHT: i32 = 36;
/// Logical height of the menu bar at 96 DPI.
pub const MENU_BAR_HEIGHT: i32 = 28;

/// Notification sent to the main window when a tab is clicked (`wparam = index`).
pub const WM_APP_TAB_SELECT: u32 = WM_APP + 1;
/// Notification sent to the main window when a tab close button is clicked (`wparam = index`).
pub const WM_APP_TAB_CLOSE: u32 = WM_APP + 2;
/// Notification sent to the main window when the `+` button is clicked.
pub const WM_APP_NEW_TAB: u32 = WM_APP + 3;
/// Notification sent to the main window when a menu bar item is clicked (`wparam = index`).
pub const WM_APP_MENU_OPEN: u32 = WM_APP + 4;

const TAB_BAR_CLASS: PCWSTR = w!("JustNotesTabBar");
const MENU_BAR_CLASS: PCWSTR = w!("JustNotesMenuBar");

const TAB_LEFT_MARGIN: i32 = 6;
const TAB_TOP_MARGIN: i32 = 4;
const TAB_RIGHT_MARGIN: i32 = 6;
const TAB_GAP: i32 = 2;
const TAB_MAX_WIDTH: i32 = 220;
const TAB_ALWAYS_SHOW_CLOSE_MIN_WIDTH: i32 = 92;
const PLUS_BUTTON_SIZE: i32 = 28;
const PLUS_BUTTON_GAP: i32 = 6;
const CLOSE_BUTTON_SIZE: i32 = 24;
const CLOSE_BUTTON_RIGHT_PAD: i32 = 6;
/// Diameter and trailing gap of the unsaved-changes dot, at 96 DPI.
const MODIFIED_DOT_SIZE: i32 = 7;
const MODIFIED_DOT_GAP: i32 = 7;
const MENU_LEFT_MARGIN: i32 = 6;
const MENU_ITEM_GAP: i32 = 2;
const MENU_ITEM_PAD_X: i32 = 10;
const MENU_ITEM_PAD_Y: i32 = 3;

/// Display metadata for one tab in the custom tab bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabItem {
    pub title: String,
    pub is_modified: bool,
}

/// Geometry of a single tab in the custom tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabSlot {
    pub rect: RECT,
    pub close_rect: RECT,
    pub show_close: bool,
}

/// Complete layout of all tabs and the `+` button inside the tab bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabBarLayout {
    pub tabs: Vec<TabSlot>,
    pub new_tab_rect: RECT,
}

/// Hit-test result inside the custom tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabBarHit {
    None,
    Tab(usize),
    Close(usize),
    NewTab,
}

struct TabBarState {
    main_hwnd: HWND,
    items: Vec<TabItem>,
    active_index: Option<usize>,
    hovered_tab: Option<usize>,
    hovered_close: Option<usize>,
    hovered_new_tab: bool,
    pressed_close: Option<usize>,
    pressed_new_tab: bool,
    tracking_mouse: bool,
}

struct MenuBarState {
    main_hwnd: HWND,
    labels: [String; 3],
    hovered_item: Option<usize>,
    active_item: Option<usize>,
    tracking_mouse: bool,
}

/// Register the custom tab bar and menu bar window classes.
pub fn register_classes(hinstance: HINSTANCE) -> Result<(), String> {
    // SAFETY: IDC_ARROW is a shared system cursor identifier.
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }
        .map_err(|error| format!("failed to load arrow cursor: {error}"))?;

    // CS_DBLCLKS makes Windows deliver WM_LBUTTONDBLCLK, which lets an empty part of the strip
    // maximize or restore the window on a double click.
    let tab_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: WNDCLASS_STYLES(CS_DBLCLKS.0 | CS_HREDRAW.0 | CS_VREDRAW.0),
        lpfnWndProc: Some(tab_bar_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: cursor,
        hbrBackground: HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: TAB_BAR_CLASS,
        hIconSm: Default::default(),
    };
    // SAFETY: `tab_class` is fully initialized and remains valid for the call.
    if unsafe { RegisterClassExW(&tab_class) } == 0 {
        let error = windows::core::Error::from_win32();
        return Err(format!("failed to register tab bar class: {error}"));
    }

    let menu_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: WNDCLASS_STYLES(CS_HREDRAW.0 | CS_VREDRAW.0),
        lpfnWndProc: Some(menu_bar_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: Default::default(),
        hCursor: cursor,
        hbrBackground: HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: MENU_BAR_CLASS,
        hIconSm: Default::default(),
    };
    // SAFETY: `menu_class` is fully initialized and remains valid for the call.
    if unsafe { RegisterClassExW(&menu_class) } == 0 {
        let error = windows::core::Error::from_win32();
        let _ = unsafe { UnregisterClassW(TAB_BAR_CLASS, hinstance) };
        return Err(format!("failed to register menu bar class: {error}"));
    }

    Ok(())
}

/// Unregister the custom tab bar and menu bar window classes after the message loop exits.
pub fn unregister_classes(hinstance: HINSTANCE) {
    // SAFETY: Both classes were registered by `register_classes` with `hinstance`.
    unsafe {
        let _ = UnregisterClassW(MENU_BAR_CLASS, hinstance);
        let _ = UnregisterClassW(TAB_BAR_CLASS, hinstance);
    }
}

/// Create the custom dark tab bar child window.
pub fn create_tab_bar(
    parent: HWND,
    hinstance: HINSTANCE,
    control_id: usize,
) -> Result<HWND, String> {
    // SAFETY: `parent` is the live main window and `TAB_BAR_CLASS` is registered.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            TAB_BAR_CLASS,
            w!(""),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0),
            0,
            0,
            0,
            TAB_BAR_HEIGHT,
            parent,
            HMENU(std::ptr::without_provenance_mut(control_id)),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create tab bar: {error}"))?;

    let state = Box::new(TabBarState {
        main_hwnd: parent,
        items: Vec::new(),
        active_index: None,
        hovered_tab: None,
        hovered_close: None,
        hovered_new_tab: false,
        pressed_close: None,
        pressed_new_tab: false,
        tracking_mouse: false,
    });
    // SAFETY: `hwnd` is newly created and owns `state` until `WM_NCDESTROY`.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
    }
    Ok(hwnd)
}

/// Create the custom dark menu bar child window.
pub fn create_menu_bar(
    parent: HWND,
    hinstance: HINSTANCE,
    control_id: usize,
) -> Result<HWND, String> {
    // SAFETY: `parent` is the live main window and `MENU_BAR_CLASS` is registered.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            MENU_BAR_CLASS,
            w!(""),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0),
            0,
            0,
            0,
            MENU_BAR_HEIGHT,
            parent,
            HMENU(std::ptr::without_provenance_mut(control_id)),
            hinstance,
            None,
        )
    }
    .map_err(|error| format!("failed to create menu bar: {error}"))?;

    let state = Box::new(MenuBarState {
        main_hwnd: parent,
        labels: ["File".to_string(), "Edit".to_string(), "View".to_string()],
        hovered_item: None,
        active_item: None,
        tracking_mouse: false,
    });
    // SAFETY: `hwnd` is newly created and owns `state` until `WM_NCDESTROY`.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
    }
    Ok(hwnd)
}

/// Update the tab items and active selection rendered by `tab_hwnd`.
pub fn set_tabs(tab_hwnd: HWND, items: Vec<TabItem>, active_index: Option<usize>) {
    with_tab_state(tab_hwnd, |state| {
        state.items = items;
        state.active_index = active_index;
        if let Some(hovered) = state.hovered_tab {
            if hovered >= state.items.len() {
                state.hovered_tab = None;
            }
        }
        if let Some(hovered) = state.hovered_close {
            if hovered >= state.items.len() {
                state.hovered_close = None;
            }
        }
        state.pressed_close = None;
    });
    // SAFETY: `tab_hwnd` is a live child window.
    let _ = unsafe { InvalidateRect(tab_hwnd, None, false) };
}

/// Update the localized labels rendered by `menu_bar_hwnd`.
pub fn set_menu_labels(menu_bar_hwnd: HWND, labels: [&str; 3]) {
    with_menu_state(menu_bar_hwnd, |state| {
        state.labels = [
            strip_mnemonic(labels[0]),
            strip_mnemonic(labels[1]),
            strip_mnemonic(labels[2]),
        ];
    });
    // SAFETY: `menu_bar_hwnd` is a live child window.
    let _ = unsafe { InvalidateRect(menu_bar_hwnd, None, false) };
}

/// Highlight `active_item` while a popup menu is open, or clear with `None`.
pub fn set_active_menu_item(menu_bar_hwnd: HWND, active_item: Option<usize>) {
    with_menu_state(menu_bar_hwnd, |state| {
        state.active_item = active_item;
    });
    // SAFETY: `menu_bar_hwnd` is a live child window.
    let _ = unsafe { InvalidateRect(menu_bar_hwnd, None, false) };
}

/// Return the screen-coordinate anchor `(x, y)` directly below menu item `index`.
pub fn menu_popup_anchor(menu_bar_hwnd: HWND, index: usize) -> Option<POINT> {
    let mut client = RECT::default();
    // SAFETY: `menu_bar_hwnd` is live and `client` is writable.
    if unsafe { GetClientRect(menu_bar_hwnd, &mut client) }.is_err() {
        return None;
    }
    let dpi = unsafe { GetDpiForWindow(menu_bar_hwnd) };
    let rects = measure_menu_item_rects(menu_bar_hwnd, dpi);
    let rect = rects.get(index)?;
    let mut pt = POINT {
        x: rect.left,
        y: client.bottom,
    };
    // SAFETY: `menu_bar_hwnd` is live and `pt` is writable.
    if !unsafe { ClientToScreen(menu_bar_hwnd, &mut pt) }.as_bool() {
        return None;
    }
    Some(pt)
}

/// Scale a logical 96-DPI pixel measurement for `dpi`.
pub fn scale_for_dpi(value: i32, dpi: u32) -> i32 {
    let dpi = dpi.max(96);
    ((i64::from(value) * i64::from(dpi) + 48) / 96) as i32
}

/// Compute tab and `+` button rectangles inside a tab bar of `width` x `height` at `dpi`.
pub fn compute_tab_bar_layout(
    width: i32,
    height: i32,
    tab_count: usize,
    active_index: Option<usize>,
    hovered_tab: Option<usize>,
    dpi: u32,
) -> TabBarLayout {
    let width = width.max(0);
    let height = height.max(0);
    let left_margin = scale_for_dpi(TAB_LEFT_MARGIN, dpi);
    let top_margin = scale_for_dpi(TAB_TOP_MARGIN, dpi).min(height);
    let right_margin = scale_for_dpi(TAB_RIGHT_MARGIN, dpi);
    let gap = scale_for_dpi(TAB_GAP, dpi);
    let max_tab_width = scale_for_dpi(TAB_MAX_WIDTH, dpi);
    let always_close_min = scale_for_dpi(TAB_ALWAYS_SHOW_CLOSE_MIN_WIDTH, dpi);
    let plus_size = scale_for_dpi(PLUS_BUTTON_SIZE, dpi).min(width);
    let plus_gap = scale_for_dpi(PLUS_BUTTON_GAP, dpi);
    let close_size = scale_for_dpi(CLOSE_BUTTON_SIZE, dpi);
    let close_pad = scale_for_dpi(CLOSE_BUTTON_RIGHT_PAD, dpi);

    let mut tabs = Vec::with_capacity(tab_count);
    let mut next_x = left_margin;

    if tab_count > 0 {
        let available_for_tabs = (width - left_margin - plus_gap - plus_size - right_margin).max(0);
        let total_gaps = (tab_count.saturating_sub(1) as i32) * gap;
        let raw_tab_width = (available_for_tabs - total_gaps).max(0) / (tab_count as i32);
        let tab_width = raw_tab_width.min(max_tab_width).max(0);

        for i in 0..tab_count {
            let x = left_margin + (i as i32) * (tab_width + gap);
            let rect = RECT {
                left: x,
                top: top_margin,
                right: x + tab_width,
                bottom: height,
            };
            let is_active_or_hovered = active_index == Some(i) || hovered_tab == Some(i);
            let show_close = (tab_width >= always_close_min
                || (is_active_or_hovered && tab_width >= close_size + 4))
                && (height - top_margin) >= close_size;
            let close_right = (rect.right - close_pad).max(rect.left);
            let close_left = (close_right - close_size).max(rect.left);
            let close_top = top_margin + ((height - top_margin) - close_size) / 2;
            let close_rect = RECT {
                left: close_left,
                top: close_top,
                right: close_right,
                bottom: close_top + close_size,
            };
            tabs.push(TabSlot {
                rect,
                close_rect,
                show_close,
            });
            next_x = rect.right + plus_gap;
        }
    }

    let plus_x = next_x.min((width - plus_size).max(0));
    let plus_top = top_margin + ((height - top_margin - plus_size).max(0)) / 2;
    let new_tab_rect = RECT {
        left: plus_x,
        top: plus_top,
        right: (plus_x + plus_size).min(width),
        bottom: (plus_top + plus_size).min(height),
    };

    TabBarLayout { tabs, new_tab_rect }
}

/// Determine which element in `layout` lies under `(x, y)`.
pub fn hit_test_tab_bar(layout: &TabBarLayout, x: i32, y: i32) -> TabBarHit {
    if rect_contains(layout.new_tab_rect, x, y) {
        return TabBarHit::NewTab;
    }
    for (index, slot) in layout.tabs.iter().enumerate() {
        if slot.show_close && rect_contains(slot.close_rect, x, y) {
            return TabBarHit::Close(index);
        }
        if rect_contains(slot.rect, x, y) {
            return TabBarHit::Tab(index);
        }
    }
    TabBarHit::None
}

/// Compute horizontal menu item rectangles from measured text widths.
pub fn compute_menu_bar_layout(text_widths: &[i32], height: i32, dpi: u32) -> Vec<RECT> {
    let mut x = scale_for_dpi(MENU_LEFT_MARGIN, dpi);
    let gap = scale_for_dpi(MENU_ITEM_GAP, dpi);
    let pad_x = scale_for_dpi(MENU_ITEM_PAD_X, dpi);
    let pad_y = scale_for_dpi(MENU_ITEM_PAD_Y, dpi);
    let top = pad_y.min(height);
    let bottom = (height - pad_y).max(top);

    text_widths
        .iter()
        .map(|&text_width| {
            let item_width = text_width.max(0) + pad_x * 2;
            let rect = RECT {
                left: x,
                top,
                right: x + item_width,
                bottom,
            };
            x = rect.right + gap;
            rect
        })
        .collect()
}

/// Determine which menu item lies under `(x, y)`.
pub fn hit_test_menu_bar(rects: &[RECT], x: i32, y: i32) -> Option<usize> {
    rects.iter().position(|&rect| rect_contains(rect, x, y))
}

/// Remove `&` mnemonic markers from a Win32 menu label while preserving `&&` as `&`.
pub fn strip_mnemonic(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if chars.peek() == Some(&'&') {
                out.push('&');
                chars.next();
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Extract the uppercase mnemonic character following `&` in a Win32 menu label.
pub fn mnemonic_char(label: &str) -> Option<char> {
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            match chars.next() {
                Some('&') | None => {}
                Some(next) => return next.to_uppercase().next(),
            }
        }
    }
    None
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

fn create_ui_font(dpi: u32, bold: bool) -> HFONT {
    let height = -((9 * dpi.max(96) as i32 + 36) / 72);
    let weight = if bold { FW_SEMIBOLD.0 } else { FW_NORMAL.0 };
    // SAFETY: Static null-terminated font family name; CreateFontW returns an owned HFONT.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            w!("Segoe UI"),
        )
    }
}

fn fill_solid_rect(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = HBRUSH(unsafe { GetStockObject(DC_BRUSH) }.0);
    // SAFETY: `hdc` is a live DC and `DC_BRUSH` is a shared stock brush.
    unsafe {
        let _ = SetDCBrushColor(hdc, color);
        let _ = FillRect(hdc, rect, brush);
    }
}

fn fill_round_rect(hdc: HDC, rect: &RECT, radius: i32, fill: COLORREF, border: Option<COLORREF>) {
    // SAFETY: GDI objects created here are selected out and deleted before returning.
    unsafe {
        let brush = CreateSolidBrush(fill);
        let old_brush = SelectObject(hdc, HGDIOBJ(brush.0));
        let (pen, old_pen) = match border {
            Some(border_color) => {
                let p = CreatePen(PS_SOLID, 1, border_color);
                let old = SelectObject(hdc, HGDIOBJ(p.0));
                (Some(p), old)
            }
            None => {
                let null_pen = GetStockObject(NULL_PEN);
                let old = SelectObject(hdc, null_pen);
                (None, old)
            }
        };
        let _ = RoundRect(
            hdc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius,
            radius,
        );
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        if let Some(p) = pen {
            let _ = DeleteObject(HGDIOBJ(p.0));
        }
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF, thickness: i32) {
    // SAFETY: `hdc` is live; the created pen is deselected and deleted before returning.
    unsafe {
        let pen = CreatePen(PS_SOLID, thickness.max(1), color);
        let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
        let _ = MoveToEx(hdc, x1, y1, None);
        let _ = LineTo(hdc, x2, y2);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

fn with_tab_state<R>(hwnd: HWND, f: impl FnOnce(&mut TabBarState) -> R) -> Option<R> {
    // SAFETY: `GWLP_USERDATA` holds either null or a boxed `TabBarState` owned by `hwnd`.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut TabBarState;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ptr` is valid on the UI thread until `WM_NCDESTROY`.
    Some(f(unsafe { &mut *ptr }))
}

fn with_menu_state<R>(hwnd: HWND, f: impl FnOnce(&mut MenuBarState) -> R) -> Option<R> {
    // SAFETY: `GWLP_USERDATA` holds either null or a boxed `MenuBarState` owned by `hwnd`.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut MenuBarState;
    if ptr.is_null() {
        return None;
    }
    // SAFETY: `ptr` is valid on the UI thread until `WM_NCDESTROY`.
    Some(f(unsafe { &mut *ptr }))
}

unsafe extern "system" fn tab_bar_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_tab_bar(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = cursor_xy(lparam);
            let mut client = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut client) };
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let changed = with_tab_state(hwnd, |state| {
                if !state.tracking_mouse {
                    request_mouse_leave(hwnd);
                    state.tracking_mouse = true;
                }
                let layout = compute_tab_bar_layout(
                    client.right - client.left,
                    client.bottom - client.top,
                    state.items.len(),
                    state.active_index,
                    state.hovered_tab,
                    dpi,
                );
                let hit = hit_test_tab_bar(&layout, x, y);
                let (new_tab, new_close, new_plus) = match hit {
                    TabBarHit::Close(i) => (Some(i), Some(i), false),
                    TabBarHit::Tab(i) => (Some(i), None, false),
                    TabBarHit::NewTab => (None, None, true),
                    TabBarHit::None => (None, None, false),
                };
                let dirty = state.hovered_tab != new_tab
                    || state.hovered_close != new_close
                    || state.hovered_new_tab != new_plus;
                state.hovered_tab = new_tab;
                state.hovered_close = new_close;
                state.hovered_new_tab = new_plus;
                dirty
            })
            .unwrap_or(false);
            if changed {
                let _ = unsafe { InvalidateRect(hwnd, None, false) };
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let changed = with_tab_state(hwnd, |state| {
                let dirty = state.hovered_tab.is_some()
                    || state.hovered_close.is_some()
                    || state.hovered_new_tab
                    || state.pressed_close.is_some()
                    || state.pressed_new_tab;
                state.hovered_tab = None;
                state.hovered_close = None;
                state.hovered_new_tab = false;
                state.pressed_close = None;
                state.pressed_new_tab = false;
                state.tracking_mouse = false;
                dirty
            })
            .unwrap_or(false);
            if changed {
                let _ = unsafe { InvalidateRect(hwnd, None, false) };
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let dpi = unsafe { GetDpiForWindow(hwnd) };
                let frame_x = unsafe { GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) }
                    + unsafe { GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
                let frame_y = unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) }
                    + unsafe { GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
                let mut point = POINT::default();
                // SAFETY: `point` is writable and `hwnd` is the live tab bar.
                if unsafe { GetCursorPos(&mut point) }.is_ok() {
                    // SAFETY: `point` holds screen coordinates and `hwnd` is live.
                    let _ = unsafe { ScreenToClient(hwnd, &mut point) };
                    let resizable = if point.y < frame_y {
                        match with_tab_state(hwnd, |state| state.main_hwnd) {
                            // SAFETY: the stored parent window is live while this child exists.
                            Some(main_hwnd) => !unsafe { IsZoomed(main_hwnd) }.as_bool(),
                            None => false,
                        }
                    } else {
                        false
                    };
                    if resizable {
                        let id = if point.x < frame_x {
                            IDC_SIZENWSE
                        } else {
                            IDC_SIZENS
                        };
                        // SAFETY: `id` is a shared system cursor identifier owned by the system.
                        if let Ok(cursor) = unsafe { LoadCursorW(None, id) } {
                            // SAFETY: `cursor` is a valid shared cursor handle.
                            unsafe { SetCursor(cursor) };
                            return LRESULT(1);
                        }
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = cursor_xy(lparam);
            let mut client = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut client) };
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let frame_x = unsafe { GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) }
                + unsafe { GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
            let frame_y = unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) }
                + unsafe { GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
            if y < frame_y {
                // The client area covers the former top frame; hand the top edge back to the
                // native resize loop of the parent window.
                if let Some(main_hwnd) = with_tab_state(hwnd, |state| state.main_hwnd) {
                    // SAFETY: the stored parent window is live while this child exists.
                    if !unsafe { IsZoomed(main_hwnd) }.as_bool() {
                        let hit = if x < frame_x { HTTOPLEFT } else { HTTOP };
                        let mut point = POINT { x, y };
                        // SAFETY: `point` holds client coordinates and `hwnd` is live.
                        let _ = unsafe { ClientToScreen(hwnd, &mut point) };
                        let screen_lparam = LPARAM(
                            (((point.y as isize) & 0xFFFF) << 16) | ((point.x as isize) & 0xFFFF),
                        );
                        // SAFETY: `main_hwnd` is the live parent window; releasing any capture
                        // lets its native resize loop take over from the screen point.
                        let _ = unsafe {
                            let _ = ReleaseCapture();
                            SendMessageW(
                                main_hwnd,
                                WM_NCLBUTTONDOWN,
                                WPARAM(hit as usize),
                                screen_lparam,
                            )
                        };
                        return LRESULT(0);
                    }
                }
            }
            let action = with_tab_state(hwnd, |state| {
                let layout = compute_tab_bar_layout(
                    client.right - client.left,
                    client.bottom - client.top,
                    state.items.len(),
                    state.active_index,
                    state.hovered_tab,
                    dpi,
                );
                match hit_test_tab_bar(&layout, x, y) {
                    TabBarHit::Close(i) => {
                        state.pressed_close = Some(i);
                        state.pressed_new_tab = false;
                        None
                    }
                    TabBarHit::NewTab => {
                        state.pressed_new_tab = true;
                        state.pressed_close = None;
                        None
                    }
                    TabBarHit::Tab(i) => {
                        state.pressed_close = None;
                        state.pressed_new_tab = false;
                        Some((state.main_hwnd, Some(i)))
                    }
                    TabBarHit::None => {
                        // Empty strip acts as the window caption: drag the window from here.
                        state.pressed_close = None;
                        state.pressed_new_tab = false;
                        Some((state.main_hwnd, None))
                    }
                }
            })
            .flatten();
            let _ = unsafe { InvalidateRect(hwnd, None, false) };
            if let Some((main_hwnd, tab_index)) = action {
                if let Some(index) = tab_index {
                    // SAFETY: `main_hwnd` is the live parent window.
                    let _ = unsafe {
                        SendMessageW(main_hwnd, WM_APP_TAB_SELECT, WPARAM(index), LPARAM(0))
                    };
                } else {
                    // SAFETY: `main_hwnd` is the live main window; releasing the capture started
                    // by the button down lets the default caption move loop take over.
                    let _ = unsafe {
                        let _ = ReleaseCapture();
                        SendMessageW(
                            main_hwnd,
                            WM_NCLBUTTONDOWN,
                            WPARAM(HTCAPTION as usize),
                            LPARAM(0),
                        )
                    };
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = cursor_xy(lparam);
            let mut client = RECT::default();
            // SAFETY: `hwnd` is the live strip; GetClientRect only writes the RECT it is given.
            let _ = unsafe { GetClientRect(hwnd, &mut client) };
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            // Only the empty part of the strip acts as the caption. Tabs, their close buttons
            // and the + button ignore the second click; the first click already handled them.
            let caption_main = with_tab_state(hwnd, |state| {
                let layout = compute_tab_bar_layout(
                    client.right - client.left,
                    client.bottom - client.top,
                    state.items.len(),
                    state.active_index,
                    state.hovered_tab,
                    dpi,
                );
                matches!(hit_test_tab_bar(&layout, x, y), TabBarHit::None)
                    .then_some(state.main_hwnd)
            })
            .flatten();
            if let Some(main_hwnd) = caption_main {
                let mut point = POINT { x, y };
                // SAFETY: `point` holds client coordinates and `hwnd` is live.
                let _ = unsafe { ClientToScreen(hwnd, &mut point) };
                let screen_lparam =
                    LPARAM((((point.y as isize) & 0xFFFF) << 16) | ((point.x as isize) & 0xFFFF));
                // SAFETY: `main_hwnd` is the live main window. DefWindowProc maximizes or restores
                // the window for a caption double click, as it does for the native title bar.
                let _ = unsafe {
                    SendMessageW(
                        main_hwnd,
                        WM_NCLBUTTONDBLCLK,
                        WPARAM(HTCAPTION as usize),
                        screen_lparam,
                    )
                };
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = cursor_xy(lparam);
            let mut client = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut client) };
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let action = with_tab_state(hwnd, |state| {
                let layout = compute_tab_bar_layout(
                    client.right - client.left,
                    client.bottom - client.top,
                    state.items.len(),
                    state.active_index,
                    state.hovered_tab,
                    dpi,
                );
                let hit = hit_test_tab_bar(&layout, x, y);
                let pressed_close = state.pressed_close.take();
                let pressed_new = std::mem::take(&mut state.pressed_new_tab);
                match hit {
                    TabBarHit::Close(i) if pressed_close == Some(i) => {
                        Some((state.main_hwnd, WM_APP_TAB_CLOSE, i))
                    }
                    TabBarHit::NewTab if pressed_new => Some((state.main_hwnd, WM_APP_NEW_TAB, 0)),
                    _ => None,
                }
            })
            .flatten();
            let _ = unsafe { InvalidateRect(hwnd, None, false) };
            if let Some((main_hwnd, msg_id, param)) = action {
                // SAFETY: `main_hwnd` is the live parent window.
                let _ = unsafe { SendMessageW(main_hwnd, msg_id, WPARAM(param), LPARAM(0)) };
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: Reclaim the `TabBarState` boxed in `create_tab_bar`.
            let ptr = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut TabBarState;
            if !ptr.is_null() {
                drop(unsafe { Box::from_raw(ptr) });
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_tab_bar(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: `hwnd` is live and `ps` is writable; EndPaint matches BeginPaint.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_invalid() {
        return;
    }

    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let width = (client.right - client.left).max(1);
    let height = (client.bottom - client.top).max(1);
    let dpi = unsafe { GetDpiForWindow(hwnd) };

    // SAFETY: Double-buffering avoids flicker; memory DC and bitmap are deleted before EndPaint.
    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));

        fill_solid_rect(mem_dc, &client, theme::BACKGROUND_COLOR);

        let normal_font = create_ui_font(dpi, false);
        let active_font = create_ui_font(dpi, true);
        let old_font = SelectObject(mem_dc, HGDIOBJ(normal_font.0));
        let _ = SetBkMode(mem_dc, TRANSPARENT);

        with_tab_state(hwnd, |state| {
            let layout = compute_tab_bar_layout(
                width,
                height,
                state.items.len(),
                state.active_index,
                state.hovered_tab,
                dpi,
            );
            let radius = scale_for_dpi(8, dpi);
            let divider_pad = scale_for_dpi(8, dpi);
            let pen_width = scale_for_dpi(1, dpi);

            for (i, (item, slot)) in state.items.iter().zip(layout.tabs.iter()).enumerate() {
                let is_active = state.active_index == Some(i);
                let is_hovered = state.hovered_tab == Some(i);

                if is_active {
                    fill_round_rect(mem_dc, &slot.rect, radius, theme::TAB_ACTIVE_COLOR, None);
                    let bottom_square = RECT {
                        left: slot.rect.left,
                        top: (slot.rect.bottom - radius).max(slot.rect.top),
                        right: slot.rect.right,
                        bottom: slot.rect.bottom,
                    };
                    fill_solid_rect(mem_dc, &bottom_square, theme::TAB_ACTIVE_COLOR);
                    let accent_h = scale_for_dpi(2, dpi).max(2);
                    let accent_rect = RECT {
                        left: slot.rect.left + scale_for_dpi(8, dpi),
                        top: (slot.rect.bottom - accent_h).max(slot.rect.top),
                        right: (slot.rect.right - scale_for_dpi(8, dpi)).max(slot.rect.left),
                        bottom: slot.rect.bottom,
                    };
                    if accent_rect.right > accent_rect.left {
                        fill_solid_rect(mem_dc, &accent_rect, theme::ACCENT_COLOR);
                    }
                } else if is_hovered {
                    let hover_rect = RECT {
                        left: slot.rect.left,
                        top: slot.rect.top,
                        right: slot.rect.right,
                        bottom: (slot.rect.bottom - scale_for_dpi(3, dpi)).max(slot.rect.top),
                    };
                    fill_round_rect(mem_dc, &hover_rect, radius, theme::SURFACE_COLOR, None);
                } else {
                    let next_is_highlighted =
                        state.active_index == Some(i + 1) || state.hovered_tab == Some(i + 1);
                    if i + 1 < state.items.len() && !next_is_highlighted {
                        let sep_x = slot.rect.right;
                        draw_line(
                            mem_dc,
                            sep_x,
                            slot.rect.top + divider_pad,
                            sep_x,
                            (slot.rect.bottom - divider_pad).max(slot.rect.top + divider_pad),
                            theme::BORDER_COLOR,
                            1,
                        );
                    }
                }

                SelectObject(
                    mem_dc,
                    HGDIOBJ(if is_active {
                        active_font.0
                    } else {
                        normal_font.0
                    }),
                );
                let _ = SetTextColor(
                    mem_dc,
                    if is_active || is_hovered {
                        theme::TEXT_COLOR
                    } else {
                        theme::TAB_INACTIVE_TEXT_COLOR
                    },
                );

                let mut text_left = slot.rect.left + scale_for_dpi(12, dpi);
                if item.is_modified {
                    // A small accent dot marks unsaved changes without moving the title around
                    // like a leading asterisk did.
                    let dot = scale_for_dpi(MODIFIED_DOT_SIZE, dpi);
                    let dot_top = slot.rect.top + ((slot.rect.bottom - slot.rect.top) - dot) / 2;
                    let dot_rect = RECT {
                        left: text_left,
                        top: dot_top,
                        right: text_left + dot,
                        bottom: dot_top + dot,
                    };
                    fill_round_rect(mem_dc, &dot_rect, dot, theme::ACCENT_COLOR, None);
                    text_left += dot + scale_for_dpi(MODIFIED_DOT_GAP, dpi);
                }
                let text_right = if slot.show_close {
                    slot.close_rect.left - scale_for_dpi(4, dpi)
                } else {
                    slot.rect.right - scale_for_dpi(8, dpi)
                };
                if text_right > text_left {
                    let mut wide = to_wide_null(&item.title);
                    let len = wide.len().saturating_sub(1);
                    let mut text_rect = RECT {
                        left: text_left,
                        top: slot.rect.top,
                        right: text_right,
                        bottom: slot.rect.bottom,
                    };
                    let _ = DrawTextW(
                        mem_dc,
                        &mut wide[..len],
                        &mut text_rect,
                        DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }

                if slot.show_close {
                    let close_hovered = state.hovered_close == Some(i);
                    if close_hovered {
                        let close_fill = if state.pressed_close == Some(i) {
                            theme::BUTTON_PRESSED_COLOR
                        } else {
                            theme::HOVER_SURFACE_COLOR
                        };
                        fill_round_rect(
                            mem_dc,
                            &slot.close_rect,
                            scale_for_dpi(4, dpi),
                            close_fill,
                            None,
                        );
                    }
                    let cx = (slot.close_rect.left + slot.close_rect.right) / 2;
                    let cy = (slot.close_rect.top + slot.close_rect.bottom) / 2;
                    let arm = scale_for_dpi(4, dpi).max(3);
                    let x_color = if close_hovered || is_active {
                        theme::TEXT_COLOR
                    } else {
                        theme::MUTED_TEXT_COLOR
                    };
                    draw_line(
                        mem_dc,
                        cx - arm,
                        cy - arm,
                        cx + arm + 1,
                        cy + arm + 1,
                        x_color,
                        pen_width,
                    );
                    draw_line(
                        mem_dc,
                        cx - arm,
                        cy + arm,
                        cx + arm + 1,
                        cy - arm - 1,
                        x_color,
                        pen_width,
                    );
                }
            }

            let plus_bg = if state.pressed_new_tab {
                Some(theme::HOVER_SURFACE_COLOR)
            } else if state.hovered_new_tab {
                Some(theme::SURFACE_COLOR)
            } else {
                None
            };
            if let Some(bg) = plus_bg {
                fill_round_rect(
                    mem_dc,
                    &layout.new_tab_rect,
                    scale_for_dpi(6, dpi),
                    bg,
                    None,
                );
            }
            let px = (layout.new_tab_rect.left + layout.new_tab_rect.right) / 2;
            let py = (layout.new_tab_rect.top + layout.new_tab_rect.bottom) / 2;
            let arm = scale_for_dpi(5, dpi).max(4);
            let plus_color = if state.hovered_new_tab || state.pressed_new_tab {
                theme::TEXT_COLOR
            } else {
                theme::MUTED_TEXT_COLOR
            };
            draw_line(
                mem_dc,
                px - arm,
                py,
                px + arm + 1,
                py,
                plus_color,
                pen_width,
            );
            draw_line(
                mem_dc,
                px,
                py - arm,
                px,
                py + arm + 1,
                plus_color,
                pen_width,
            );
        });

        SelectObject(mem_dc, old_font);
        let _ = DeleteObject(HGDIOBJ(normal_font.0));
        let _ = DeleteObject(HGDIOBJ(active_font.0));

        let _ = BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn measure_menu_item_rects(hwnd: HWND, dpi: u32) -> Vec<RECT> {
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let height = client.bottom - client.top;

    with_menu_state(hwnd, |state| {
        // SAFETY: GetDC/ReleaseDC pair on the live control window.
        let hdc = unsafe { GetDC(hwnd) };
        if hdc.is_invalid() {
            return Vec::new();
        }
        let font = create_ui_font(dpi, false);
        let old_font = unsafe { SelectObject(hdc, HGDIOBJ(font.0)) };
        let mut widths = Vec::with_capacity(state.labels.len());
        for label in &state.labels {
            let wide = to_wide_null(label);
            let len = wide.len().saturating_sub(1);
            let mut size = windows::Win32::Foundation::SIZE::default();
            let _ = unsafe { GetTextExtentPoint32W(hdc, &wide[..len], &mut size) };
            widths.push(size.cx);
        }
        unsafe {
            SelectObject(hdc, old_font);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = ReleaseDC(hwnd, hdc);
        }
        compute_menu_bar_layout(&widths, height, dpi)
    })
    .unwrap_or_default()
}

unsafe extern "system" fn menu_bar_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_menu_bar(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = cursor_xy(lparam);
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let rects = measure_menu_item_rects(hwnd, dpi);
            let hit = hit_test_menu_bar(&rects, x, y);
            let changed = with_menu_state(hwnd, |state| {
                if !state.tracking_mouse {
                    request_mouse_leave(hwnd);
                    state.tracking_mouse = true;
                }
                let dirty = state.hovered_item != hit;
                state.hovered_item = hit;
                dirty
            })
            .unwrap_or(false);
            if changed {
                let _ = unsafe { InvalidateRect(hwnd, None, false) };
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let changed = with_menu_state(hwnd, |state| {
                let dirty = state.hovered_item.is_some();
                state.hovered_item = None;
                state.tracking_mouse = false;
                dirty
            })
            .unwrap_or(false);
            if changed {
                let _ = unsafe { InvalidateRect(hwnd, None, false) };
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = cursor_xy(lparam);
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let rects = measure_menu_item_rects(hwnd, dpi);
            if let Some(index) = hit_test_menu_bar(&rects, x, y) {
                if let Some(main_hwnd) = with_menu_state(hwnd, |state| state.main_hwnd) {
                    // SAFETY: `main_hwnd` is the live parent window.
                    let _ = unsafe {
                        SendMessageW(main_hwnd, WM_APP_MENU_OPEN, WPARAM(index), LPARAM(0))
                    };
                }
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            // SAFETY: Reclaim the `MenuBarState` boxed in `create_menu_bar`.
            let ptr = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) } as *mut MenuBarState;
            if !ptr.is_null() {
                drop(unsafe { Box::from_raw(ptr) });
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_menu_bar(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: `hwnd` is live and `ps` is writable; EndPaint matches BeginPaint.
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_invalid() {
        return;
    }

    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let width = (client.right - client.left).max(1);
    let height = (client.bottom - client.top).max(1);
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let rects = measure_menu_item_rects(hwnd, dpi);

    // SAFETY: Double-buffering avoids flicker; memory DC and bitmap are deleted before EndPaint.
    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));

        fill_solid_rect(mem_dc, &client, theme::BACKGROUND_COLOR);
        let border_rect = RECT {
            left: client.left,
            top: (client.bottom - 1).max(client.top),
            right: client.right,
            bottom: client.bottom,
        };
        fill_solid_rect(mem_dc, &border_rect, theme::BORDER_COLOR);

        let font = create_ui_font(dpi, false);
        let old_font = SelectObject(mem_dc, HGDIOBJ(font.0));
        let _ = SetBkMode(mem_dc, TRANSPARENT);
        let radius = scale_for_dpi(5, dpi);

        with_menu_state(hwnd, |state| {
            for (i, (label, rect)) in state.labels.iter().zip(rects.iter()).enumerate() {
                let is_active = state.active_item == Some(i);
                let is_hovered = state.hovered_item == Some(i);
                if is_active {
                    fill_round_rect(mem_dc, rect, radius, theme::HOVER_SURFACE_COLOR, None);
                } else if is_hovered {
                    fill_round_rect(mem_dc, rect, radius, theme::SURFACE_COLOR, None);
                }

                let _ = SetTextColor(
                    mem_dc,
                    if is_active || is_hovered {
                        theme::TEXT_COLOR
                    } else {
                        theme::MENU_TEXT_COLOR
                    },
                );
                let mut wide = to_wide_null(label);
                let len = wide.len().saturating_sub(1);
                let mut text_rect = *rect;
                let _ = DrawTextW(
                    mem_dc,
                    &mut wide[..len],
                    &mut text_rect,
                    DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_NOPREFIX,
                );
            }
        });

        SelectObject(mem_dc, old_font);
        let _ = DeleteObject(HGDIOBJ(font.0));

        let _ = BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_tab_button_sits_immediately_after_last_tab() {
        let layout = compute_tab_bar_layout(1000, 36, 2, Some(0), None, 96);
        assert_eq!(layout.tabs.len(), 2);
        let last_tab = layout.tabs[1].rect;
        assert_eq!(layout.new_tab_rect.left, last_tab.right + PLUS_BUTTON_GAP);
        assert!(layout.new_tab_rect.right < 600);
    }

    #[test]
    fn many_tabs_shrink_without_overlapping_new_tab_button() {
        let layout = compute_tab_bar_layout(420, 36, 10, Some(3), None, 96);
        assert_eq!(layout.tabs.len(), 10);
        let last_tab = layout.tabs[9].rect;
        assert!(last_tab.right <= layout.new_tab_rect.left);
        assert!(layout.new_tab_rect.right <= 420);
    }

    #[test]
    fn close_button_has_comfortable_hit_target() {
        let layout = compute_tab_bar_layout(800, 36, 1, Some(0), None, 96);
        let close = layout.tabs[0].close_rect;
        assert!(close.right - close.left >= 24);
        assert!(close.bottom - close.top >= 24);

        let scaled = compute_tab_bar_layout(800, 72, 1, Some(0), None, 192);
        let close = scaled.tabs[0].close_rect;
        assert!(close.right - close.left >= 48);
        assert!(close.bottom - close.top >= 48);
    }

    #[test]
    fn close_button_hit_takes_priority_over_tab_body() {
        let layout = compute_tab_bar_layout(800, 36, 2, Some(0), None, 96);
        let close = layout.tabs[0].close_rect;
        let cx = (close.left + close.right) / 2;
        let cy = (close.top + close.bottom) / 2;
        assert_eq!(hit_test_tab_bar(&layout, cx, cy), TabBarHit::Close(0));
    }

    #[test]
    fn inactive_narrow_tab_hides_close_unless_hovered_or_active() {
        let normal = compute_tab_bar_layout(500, 36, 6, Some(0), None, 96);
        assert!(normal.tabs[0].show_close);
        assert!(!normal.tabs[2].show_close);

        let hovered = compute_tab_bar_layout(500, 36, 6, Some(0), Some(2), 96);
        assert!(hovered.tabs[2].show_close);
    }

    #[test]
    fn menu_bar_layout_and_hit_testing_work() {
        let rects = compute_menu_bar_layout(&[30, 32, 34], 28, 96);
        assert_eq!(rects.len(), 3);
        assert_eq!(hit_test_menu_bar(&rects, rects[1].left + 5, 14), Some(1));
        assert_eq!(hit_test_menu_bar(&rects, 300, 14), None);
    }

    #[test]
    fn mnemonic_helpers_strip_ampersand_and_extract_key() {
        assert_eq!(strip_mnemonic("&File"), "File");
        assert_eq!(strip_mnemonic("A&yuda"), "Ayuda");
        assert_eq!(strip_mnemonic("Save && &Exit"), "Save & Exit");
        assert_eq!(mnemonic_char("&File"), Some('F'));
        assert_eq!(mnemonic_char("A&yuda"), Some('Y'));
    }
}

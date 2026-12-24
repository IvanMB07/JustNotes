//! Native visual theme for JustNotes.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, Error, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, GetStockObject, SetBkColor, SetBkMode,
    SetDCBrushColor, SetTextColor, DC_BRUSH, HBRUSH, HDC, OPAQUE,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::SetWindowTheme;

/// Convert 8-bit RGB channels to a Win32 `COLORREF` (`0x00BBGGRR`).
pub const fn colorref(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

/// Charcoal background (`#191B20`).
pub const BACKGROUND_COLOR: COLORREF = colorref(0x19, 0x1B, 0x20);
/// Raised surface used by the tab strip and secondary chrome (`#22252B`).
pub const SURFACE_COLOR: COLORREF = colorref(0x22, 0x25, 0x2B);
/// Active tab surface, slightly lighter than the main background (`#252830`).
pub const TAB_ACTIVE_COLOR: COLORREF = colorref(0x25, 0x28, 0x30);
/// Subtle hover fill for tab close buttons and pressed states (`#363A44`).
pub const HOVER_SURFACE_COLOR: COLORREF = colorref(0x36, 0x3A, 0x44);
/// Subtle separators and inactive outlines (`#30343C`).
pub const BORDER_COLOR: COLORREF = colorref(0x30, 0x34, 0x3C);
/// Muted labels and secondary metadata (`#9298A3`).
pub const MUTED_TEXT_COLOR: COLORREF = colorref(0x92, 0x98, 0xA3);
/// Slightly brighter muted gray for inactive tab titles (`#A7ADB8`), so they stay legible.
pub const TAB_INACTIVE_TEXT_COLOR: COLORREF = colorref(0xA7, 0xAD, 0xB8);
/// Secondary light gray text for menu bar items (`#C8CDD6`).
pub const MENU_TEXT_COLOR: COLORREF = colorref(0xC8, 0xCD, 0xD6);
/// Orange accent (`#FF7B1D`) for selected states and small highlights.
pub const ACCENT_COLOR: COLORREF = colorref(0xFF, 0x7B, 0x1D);
/// Soft white text (`#ECEEF2`).
pub const TEXT_COLOR: COLORREF = colorref(0xEC, 0xEE, 0xF2);
/// Status bar surface, slightly lifted from the editor background (`#1F2228`).
pub const STATUS_BAR_COLOR: COLORREF = colorref(0x1F, 0x22, 0x28);
/// Recessed input-field surface inside dialogs (`#14161A`).
pub const FIELD_BACKGROUND_COLOR: COLORREF = colorref(0x14, 0x16, 0x1A);
/// Raised input-field surface inside the find bar (`#292C32`).
pub const FIELD_SURFACE_COLOR: COLORREF = colorref(0x29, 0x2C, 0x32);
/// Subtle outline and button edge on raised find-bar surfaces (`#3A3F49`).
pub const FIELD_BORDER_COLOR: COLORREF = colorref(0x3A, 0x3F, 0x49);
/// Visible outline for unchecked custom check boxes (`#5A606C`).
pub const CHECK_BORDER_COLOR: COLORREF = colorref(0x5A, 0x60, 0x6C);
/// Neutral secondary button fill (`#282C34`).
pub const BUTTON_COLOR: COLORREF = colorref(0x28, 0x2C, 0x34);
/// Pressed secondary button fill (`#1E2128`).
pub const BUTTON_PRESSED_COLOR: COLORREF = colorref(0x1E, 0x21, 0x28);
/// Hover fill for the orange primary button (`#FF9142`).
pub const ACCENT_HOVER_COLOR: COLORREF = colorref(0xFF, 0x91, 0x42);
/// Pressed fill for the orange primary button (`#E0680F`).
pub const ACCENT_PRESSED_COLOR: COLORREF = colorref(0xE0, 0x68, 0x0F);
// Windows 10 version 1809 used attribute 19 before the documented value 20 was available.
const DWMWA_USE_IMMERSIVE_DARK_MODE_PRE_20H1: i32 = 19;

/// Owns the GDI brush shared by the main window class and the EDIT control.
pub struct ThemeResources {
    background_brush: HBRUSH,
}

impl ThemeResources {
    /// Create the solid background brush, failing cleanly if GDI returns no object.
    pub fn new() -> Result<Self, String> {
        // SAFETY: CreateSolidBrush takes a valid COLORREF and returns an owned GDI brush or
        // an invalid handle; no pointers are involved.
        let brush = unsafe { CreateSolidBrush(BACKGROUND_COLOR) };
        if brush.is_invalid() {
            return Err("failed to create background brush".to_string());
        }
        Ok(Self {
            background_brush: brush,
        })
    }

    /// Borrow the background brush for the window class and control coloring.
    pub fn background_brush(&self) -> HBRUSH {
        self.background_brush
    }
}

impl Drop for ThemeResources {
    fn drop(&mut self) {
        // SAFETY: The brush was created by CreateSolidBrush and is owned by this struct. It is
        // dropped after the window class is unregistered and all windows are destroyed, so no
        // window class or device context can still reference it. DeleteObject has no recoverable
        // error path; failure is ignored because Drop cannot report errors.
        let _ = unsafe { DeleteObject(self.background_brush) };
    }
}

/// Configure the EDIT control's device context with the dark theme colors.
pub fn color_edit_control(hdc: HDC) {
    // SAFETY: `hdc` is a valid device context supplied by Windows while painting the control.
    // These calls only change DC state and return previous values rather than fatal failures.
    unsafe {
        SetTextColor(hdc, TEXT_COLOR);
        SetBkColor(hdc, BACKGROUND_COLOR);
        let _ = SetBkMode(hdc, OPAQUE);
    }
}

/// Configure the status bar's device context with muted metadata text on its own surface.
pub fn color_status_control(hdc: HDC) {
    // SAFETY: hdc is a valid device context supplied by Windows while painting the STATIC child.
    unsafe {
        SetTextColor(hdc, MUTED_TEXT_COLOR);
        SetBkColor(hdc, STATUS_BAR_COLOR);
        let _ = SetBkMode(hdc, OPAQUE);
    }
}

/// Configure a dialog text field's device context with light text on a recessed surface.
pub fn color_field_control(hdc: HDC) {
    // SAFETY: hdc is a valid device context supplied by Windows while painting the EDIT child.
    unsafe {
        SetTextColor(hdc, TEXT_COLOR);
        SetBkColor(hdc, FIELD_BACKGROUND_COLOR);
        let _ = SetBkMode(hdc, OPAQUE);
    }
}

/// Configure a find-bar field's device context with light text on its raised surface.
pub fn color_find_field_control(hdc: HDC) {
    // SAFETY: hdc is a valid device context supplied by Windows while painting the find field.
    unsafe {
        SetTextColor(hdc, TEXT_COLOR);
        SetBkColor(hdc, FIELD_SURFACE_COLOR);
        let _ = SetBkMode(hdc, OPAQUE);
    }
}

/// Configure a dialog label's device context with primary text on the dialog background.
pub fn color_dialog_label(hdc: HDC) {
    // SAFETY: hdc is a valid device context supplied by Windows while painting the STATIC child.
    unsafe {
        SetTextColor(hdc, TEXT_COLOR);
        SetBkColor(hdc, BACKGROUND_COLOR);
        let _ = SetBkMode(hdc, OPAQUE);
    }
}

/// Return the shared stock brush configured for `color` on `hdc`, without allocating a GDI object.
pub fn solid_brush(hdc: HDC, color: COLORREF) -> HBRUSH {
    // SAFETY: hdc is a valid DC and DC_BRUSH is a system stock brush whose color is per-DC.
    unsafe {
        let _ = SetDCBrushColor(hdc, color);
        HBRUSH(GetStockObject(DC_BRUSH).0)
    }
}

/// Fill `rect` on `hdc` with a solid `color`.
pub fn fill_solid_rect(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = solid_brush(hdc, color);
    // SAFETY: hdc is a valid DC, rect is readable, and the brush is the shared stock brush.
    unsafe {
        let _ = FillRect(hdc, rect, brush);
    }
}

/// Apply the Windows dark-mode visual style to a common control.
///
/// The control keeps its native Win32 implementation; this only selects the dark themed
/// renderer supplied by the operating system. Older Windows builds may ignore the theme name.
pub fn apply_dark_control(hwnd: HWND) {
    // SAFETY: hwnd is a live child control on the UI thread. SetWindowTheme copies both
    // null-terminated theme strings during the call and does not retain their pointers.
    let _ = unsafe { SetWindowTheme(hwnd, w!("DarkMode_Explorer"), PCWSTR::null()) };
}

pub fn enable_native_dark_controls() {
    // SAFETY: uxtheme.dll is already loaded because the process imports SetWindowTheme.
    // Ordinals 135 (SetPreferredAppMode) and 136 (FlushMenuThemes) are undocumented; when
    // absent the popup menus keep the system theme. ForceDark (2) matches the dark-only UI.
    let ordinal = |value: usize| windows::core::PCSTR(std::ptr::without_provenance(value));
    unsafe {
        let Ok(module) = GetModuleHandleW(w!("uxtheme.dll")) else {
            return;
        };
        if let Some(set_mode) = GetProcAddress(module, ordinal(135)) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            let _ = set_mode(2);
        }
        if let Some(flush) = GetProcAddress(module, ordinal(136)) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}

/// Request the native dark title bar on supported Windows versions.
pub fn apply_dark_title_bar(hwnd: HWND) -> Result<(), Error> {
    set_immersive_dark_mode(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE).or_else(|_| {
        set_immersive_dark_mode(
            hwnd,
            DWMWINDOWATTRIBUTE(DWMWA_USE_IMMERSIVE_DARK_MODE_PRE_20H1),
        )
    })
}

fn set_immersive_dark_mode(hwnd: HWND, attribute: DWMWINDOWATTRIBUTE) -> Result<(), Error> {
    let enabled = BOOL(1);
    // SAFETY: `hwnd` is a live top-level window on this thread; `enabled` is a readable BOOL
    // with the documented size, and DWM does not retain the pointer after the call.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attribute,
            &enabled as *const BOOL as *const c_void,
            size_of::<BOOL>() as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        colorref, ACCENT_COLOR, BACKGROUND_COLOR, BORDER_COLOR, CHECK_BORDER_COLOR,
        FIELD_BORDER_COLOR, FIELD_SURFACE_COLOR, MUTED_TEXT_COLOR, SURFACE_COLOR, TEXT_COLOR,
    };
    use windows::Win32::Foundation::COLORREF;

    #[test]
    fn palette_matches_agreed_colors() {
        assert_eq!(BACKGROUND_COLOR, COLORREF(0x201B19));
        assert_eq!(SURFACE_COLOR, COLORREF(0x2B2522));
        assert_eq!(BORDER_COLOR, COLORREF(0x3C3430));
        assert_eq!(MUTED_TEXT_COLOR, COLORREF(0xA39892));
        assert_eq!(ACCENT_COLOR, COLORREF(0x1D7BFF));
        assert_eq!(TEXT_COLOR, COLORREF(0xF2EEEC));
        assert_eq!(FIELD_SURFACE_COLOR, COLORREF(0x322C29));
        assert_eq!(FIELD_BORDER_COLOR, COLORREF(0x493F3A));
        assert_eq!(CHECK_BORDER_COLOR, COLORREF(0x6C605A));
    }

    #[test]
    fn colorref_uses_win32_bbggrr_byte_order() {
        assert_eq!(colorref(0x11, 0x22, 0x33), COLORREF(0x332211));
    }
}

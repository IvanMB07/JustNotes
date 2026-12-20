//! Native visual theme for JustNotes.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{w, Error, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, SetBkColor, SetBkMode, SetTextColor, HBRUSH, HDC, OPAQUE,
};
use windows::Win32::UI::Controls::SetWindowTheme;

/// Convert 8-bit RGB channels to a Win32 `COLORREF` (`0x00BBGGRR`).
pub const fn colorref(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

/// Charcoal background (`#191B20`).
pub const BACKGROUND_COLOR: COLORREF = colorref(0x19, 0x1B, 0x20);
/// Raised surface used by the tab strip and secondary chrome (`#22252B`).
pub const SURFACE_COLOR: COLORREF = colorref(0x22, 0x25, 0x2B);
/// Subtle separators and inactive outlines (`#30343C`).
pub const BORDER_COLOR: COLORREF = colorref(0x30, 0x34, 0x3C);
/// Muted labels and secondary metadata (`#9298A3`).
pub const MUTED_TEXT_COLOR: COLORREF = colorref(0x92, 0x98, 0xA3);
/// Orange accent (`#FF7B1D`) for selected states and small highlights.
pub const ACCENT_COLOR: COLORREF = colorref(0xFF, 0x7B, 0x1D);
/// Soft white text (`#ECEEF2`).
pub const TEXT_COLOR: COLORREF = colorref(0xEC, 0xEE, 0xF2);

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

/// Configure the status bar's device context with muted metadata text on charcoal.
pub fn color_status_control(hdc: HDC) {
    // SAFETY: hdc is a valid device context supplied by Windows while painting the STATIC child.
    unsafe {
        SetTextColor(hdc, MUTED_TEXT_COLOR);
        SetBkColor(hdc, BACKGROUND_COLOR);
        let _ = SetBkMode(hdc, OPAQUE);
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
        colorref, ACCENT_COLOR, BACKGROUND_COLOR, BORDER_COLOR, MUTED_TEXT_COLOR, SURFACE_COLOR,
        TEXT_COLOR,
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
    }

    #[test]
    fn colorref_uses_win32_bbggrr_byte_order() {
        assert_eq!(colorref(0x11, 0x22, 0x33), COLORREF(0x332211));
    }
}

//! Win32 font cache for per-document editor profiles and zoom levels.

use std::collections::HashMap;
use std::ptr::null_mut;

use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontIndirectW, DeleteDC, DeleteObject, GetTextFaceW, SelectObject,
    DEFAULT_CHARSET, FW_NORMAL, HDC, HFONT, HGDIOBJ, LOGFONTW, OUT_TT_PRECIS,
};

use crate::font::EditorFont;
use crate::zoom::{scaled_font_height, DEFAULT_ZOOM};

/// Default editor face: Segoe UI at 11 pt (15 px at 96 DPI), the same regular weight at every zoom.
const BASE_FONT_HEIGHT: i32 = -15;
const BASE_FONT_FAMILY: &str = "Segoe UI";

#[derive(Default)]
pub struct ZoomFonts {
    fonts: HashMap<(u16, Option<EditorFont>), HFONT>,
}

impl ZoomFonts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns null only when a custom font family is unavailable at 100%, which keeps the native
    /// EDIT font. All created fonts are owned by this cache and remain alive until the editor
    /// controls have been destroyed.
    pub fn font_for(&mut self, percent: u16, profile: Option<EditorFont>) -> Result<HFONT, String> {
        let key = (percent, profile);
        if let Some(&font) = self.fonts.get(&key) {
            return Ok(font);
        }

        let mut logfont = match profile {
            Some(profile) => custom_logfont(profile),
            None => base_logfont(),
        };
        if percent != DEFAULT_ZOOM {
            logfont.lfHeight = scaled_font_height(logfont.lfHeight, percent);
        }

        // SAFETY: logfont is fully initialized and remains alive for this synchronous call.
        let mut font = unsafe { CreateFontIndirectW(&logfont) };
        if font.0.is_null() {
            return Err(format!("failed to create the editor font at {percent}%"));
        }

        if let Some(profile) = profile {
            if !font_matches_family(font, &profile.family()) {
                // GDI silently substitutes unavailable families. Fall back to the native EDIT
                // font at 100%, or to the legacy scalable font at another zoom level.
                // SAFETY: font was created above and is not selected into any persistent DC.
                let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
                if percent == DEFAULT_ZOOM {
                    return Ok(HFONT(null_mut()));
                }
                let mut fallback = base_logfont();
                fallback.lfHeight = scaled_font_height(fallback.lfHeight, percent);
                // SAFETY: fallback is fully initialized and lives through this synchronous call.
                font = unsafe { CreateFontIndirectW(&fallback) };
                if font.0.is_null() {
                    return Err(format!(
                        "failed to create fallback editor font at {percent}%"
                    ));
                }
            }
        }

        self.fonts.insert(key, font);
        Ok(font)
    }
}

fn font_matches_family(font: HFONT, expected: &str) -> bool {
    // SAFETY: a null input creates a memory DC compatible with the display.
    let dc = unsafe { CreateCompatibleDC(HDC::default()) };
    if dc.0.is_null() {
        return false;
    }
    // SAFETY: font is a live HFONT created by this module; dc is a live memory DC.
    let previous = unsafe { SelectObject(dc, HGDIOBJ(font.0)) };
    if previous.0.is_null() || previous.0 as isize == -1 {
        // SAFETY: dc was created above and has no selected application-owned objects.
        let _ = unsafe { DeleteDC(dc) };
        return false;
    }
    let mut buffer = [0u16; 64];
    // SAFETY: buffer is writable and large enough for a LOGFONT family name.
    let length = unsafe { GetTextFaceW(dc, Some(&mut buffer)) };
    // SAFETY: restore the original object before deleting the DC or its selected font.
    let _ = unsafe { SelectObject(dc, previous) };
    // SAFETY: dc was created above and is no longer needed.
    let _ = unsafe { DeleteDC(dc) };
    if length <= 0 {
        return false;
    }
    let actual = String::from_utf16_lossy(&buffer[..(length as usize).min(buffer.len())])
        .trim_end_matches('\0')
        .to_string();
    actual.eq_ignore_ascii_case(expected)
}

fn custom_logfont(font: EditorFont) -> LOGFONTW {
    let mut logfont = LOGFONTW {
        lfHeight: font.font_height(96),
        lfWeight: 400,
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_TT_PRECIS,
        ..LOGFONTW::default()
    };
    for (slot, unit) in logfont
        .lfFaceName
        .iter_mut()
        .zip(font.family().encode_utf16())
    {
        *slot = unit;
    }
    logfont
}

fn base_logfont() -> LOGFONTW {
    let mut logfont = LOGFONTW {
        lfHeight: BASE_FONT_HEIGHT,
        lfWeight: FW_NORMAL.0 as i32,
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_TT_PRECIS,
        ..LOGFONTW::default()
    };
    for (slot, unit) in logfont
        .lfFaceName
        .iter_mut()
        .zip(BASE_FONT_FAMILY.encode_utf16())
    {
        *slot = unit;
    }
    logfont
}

impl Drop for ZoomFonts {
    fn drop(&mut self) {
        for &font in self.fonts.values() {
            // SAFETY: each handle was created by CreateFontIndirectW and is deleted exactly once.
            let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ZoomFonts, HGDIOBJ, LOGFONTW};
    use crate::font::EditorFont;
    use crate::zoom::DEFAULT_ZOOM;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Graphics::Gdi::{GetObjectW, FW_NORMAL};

    fn logfont_of(font: windows::Win32::Graphics::Gdi::HFONT) -> LOGFONTW {
        let mut logfont = LOGFONTW::default();
        // SAFETY: `font` is a live cached HFONT and logfont is a writable output buffer.
        let copied = unsafe {
            GetObjectW(
                HGDIOBJ(font.0),
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut c_void),
            )
        };
        assert_eq!(copied, size_of::<LOGFONTW>() as i32);
        logfont
    }

    #[test]
    fn default_font_is_the_same_regular_face_at_every_zoom() {
        let mut fonts = ZoomFonts::new();
        let normal = fonts.font_for(DEFAULT_ZOOM, None).unwrap();
        let enlarged = fonts.font_for(110, None).unwrap();
        assert!(!normal.0.is_null());
        let (normal, enlarged) = (logfont_of(normal), logfont_of(enlarged));
        assert_eq!(normal.lfFaceName, enlarged.lfFaceName);
        assert_eq!(normal.lfWeight, FW_NORMAL.0 as i32);
        assert_eq!(enlarged.lfWeight, FW_NORMAL.0 as i32);
        assert_eq!(normal.lfHeight, -15);
    }

    #[test]
    fn legacy_zoom_font_is_scaled_and_cached() {
        let mut fonts = ZoomFonts::new();
        let first = fonts.font_for(110, None).unwrap();
        let second = fonts.font_for(110, None).unwrap();
        assert_eq!(first.0, second.0);

        let mut logfont = LOGFONTW::default();
        // SAFETY: first is a live cached HFONT and logfont is a writable output buffer.
        let copied = unsafe {
            GetObjectW(
                HGDIOBJ(first.0),
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut c_void),
            )
        };
        assert_eq!(copied, size_of::<LOGFONTW>() as i32);
        assert_eq!(logfont.lfHeight, -17);
        assert_eq!(logfont.lfWeight, FW_NORMAL.0 as i32);
    }

    #[test]
    fn custom_profile_is_used_at_one_hundred_percent_and_scaled_above_it() {
        let profile = EditorFont::new("Consolas", 12).unwrap();
        let mut fonts = ZoomFonts::new();
        let normal = fonts.font_for(100, Some(profile)).unwrap();
        let enlarged = fonts.font_for(150, Some(profile)).unwrap();
        assert!(!normal.0.is_null());
        assert!(!enlarged.0.is_null());
        assert_ne!(normal.0, enlarged.0);
    }

    #[test]
    fn different_profiles_have_separate_cached_handles() {
        let mut fonts = ZoomFonts::new();
        let first = fonts
            .font_for(100, Some(EditorFont::new("Consolas", 12).unwrap()))
            .unwrap();
        let second = fonts
            .font_for(100, Some(EditorFont::new("Arial", 12).unwrap()))
            .unwrap();
        assert_ne!(first.0, second.0);
    }
}

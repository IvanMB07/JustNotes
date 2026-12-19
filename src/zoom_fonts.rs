//! Win32 font cache for per-document editor profiles and zoom levels.

use std::collections::HashMap;
use std::ptr::null_mut;

use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, DEFAULT_CHARSET, FW_BOLD, HFONT, HGDIOBJ, LOGFONTW,
    OUT_TT_PRECIS,
};

use crate::font::EditorFont;
use crate::zoom::{scaled_font_height, DEFAULT_ZOOM};

const BASE_FONT_HEIGHT: i32 = -13;

#[derive(Default)]
pub struct ZoomFonts {
    fonts: HashMap<(u16, Option<EditorFont>), HFONT>,
}

impl ZoomFonts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns null only for the native EDIT font at 100%. All created fonts are owned by this
    /// cache and remain alive until the editor controls have been destroyed.
    pub fn font_for(
        &mut self,
        percent: u16,
        profile: Option<EditorFont>,
    ) -> Result<HFONT, String> {
        if percent == DEFAULT_ZOOM && profile.is_none() {
            return Ok(HFONT(null_mut()));
        }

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
        let font = unsafe { CreateFontIndirectW(&logfont) };
        if font.0.is_null() {
            return Err(format!("failed to create the editor font at {percent}%"));
        }
        self.fonts.insert(key, font);
        Ok(font)
    }
}

fn custom_logfont(font: EditorFont) -> LOGFONTW {
    let mut logfont = LOGFONTW {
        lfHeight: font.font_height(96),
        lfWeight: 400,
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_TT_PRECIS,
        ..LOGFONTW::default()
    };
    for (slot, unit) in logfont.lfFaceName.iter_mut().zip(font.family().encode_utf16()) {
        *slot = unit;
    }
    logfont
}

fn base_logfont() -> LOGFONTW {
    let mut logfont = LOGFONTW {
        lfHeight: BASE_FONT_HEIGHT,
        lfWeight: FW_BOLD.0 as i32,
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_TT_PRECIS,
        ..LOGFONTW::default()
    };
    for (slot, unit) in logfont.lfFaceName.iter_mut().zip("Tahoma".encode_utf16()) {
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
    use windows::Win32::Graphics::Gdi::{GetObjectW, FW_BOLD};

    #[test]
    fn default_zoom_without_profile_uses_native_control_font() {
        let mut fonts = ZoomFonts::new();
        let font = fonts.font_for(DEFAULT_ZOOM, None).unwrap();
        assert!(font.0.is_null());
        assert!(fonts.fonts.is_empty());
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
        assert_eq!(logfont.lfHeight, -14);
        assert_eq!(logfont.lfWeight, FW_BOLD.0 as i32);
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
        let first = fonts.font_for(100, Some(EditorFont::new("Consolas", 12).unwrap())).unwrap();
        let second = fonts.font_for(100, Some(EditorFont::new("Arial", 12).unwrap())).unwrap();
        assert_ne!(first.0, second.0);
    }
}

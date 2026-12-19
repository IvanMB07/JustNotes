//! Win32 font cache for the editor zoom (View → Zoom, Phase 3 B4).
//!
//! The font for a zoom level is the system font with only its height scaled, so the typeface and
//! every other attribute stay the same. Fonts are created on first use, shared by every document
//! at that zoom, and deleted when the cache is dropped.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, GetObjectW, GetStockObject, HFONT, HGDIOBJ, LOGFONTW,
    SYSTEM_FONT,
};

use crate::zoom::scaled_font_height;

/// Fonts for zoom percentages, created on demand and owned by this cache.
#[derive(Default)]
pub struct ZoomFonts {
    /// The system font's description, read once and scaled for every zoom level.
    base: Option<LOGFONTW>,
    fonts: HashMap<u16, HFONT>,
}

impl ZoomFonts {
    /// An empty cache. No Win32 font is created until the first `font_for` call.
    pub fn new() -> Self {
        Self::default()
    }

    /// The font for `percent`, created and cached on first use.
    pub fn font_for(&mut self, percent: u16) -> Result<HFONT, String> {
        if let Some(&font) = self.fonts.get(&percent) {
            return Ok(font);
        }
        let mut logfont = self.base_logfont()?;
        logfont.lfHeight = scaled_font_height(logfont.lfHeight, percent);
        // SAFETY: `logfont` is a fully initialized LOGFONTW that lives for the call;
        // CreateFontIndirectW reads it synchronously and copies what it needs.
        let font = unsafe { CreateFontIndirectW(&logfont) };
        if font.0.is_null() {
            return Err(format!("failed to create a {percent}% font"));
        }
        self.fonts.insert(percent, font);
        Ok(font)
    }

    fn base_logfont(&mut self) -> Result<LOGFONTW, String> {
        if let Some(base) = self.base {
            return Ok(base);
        }
        // SAFETY: LOGFONTW is plain data (integers and arrays of u16), so the all-zero value is
        // valid; GetObjectW overwrites it completely before it is read.
        let mut logfont: LOGFONTW = unsafe { std::mem::zeroed() };
        // SAFETY: SYSTEM_FONT is a stock object that is never deleted by the caller. GetObjectW
        // writes at most size_of::<LOGFONTW>() bytes into `logfont`, which lives for the call.
        let copied = unsafe {
            GetObjectW(
                GetStockObject(SYSTEM_FONT),
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut c_void),
            )
        };
        if copied == 0 {
            return Err("failed to read the system font".to_string());
        }
        self.base = Some(logfont);
        Ok(logfont)
    }
}

impl Drop for ZoomFonts {
    fn drop(&mut self) {
        for &font in self.fonts.values() {
            // SAFETY: Each handle came from CreateFontIndirectW and is deleted exactly once, here.
            // The owning window destroys its EDIT controls before its state is dropped, so no
            // control still uses these fonts.
            let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
        }
    }
}

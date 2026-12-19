//! Win32 font cache for the editor zoom (View → Zoom, Phase 3 B4).
//!
//! At 100% the EDIT control keeps its stock SYSTEM_FONT, which can be a raster font that GDI
//! does not scale by height. Other zoom levels use a scalable Tahoma bold font whose metrics
//! match that default and whose height is scaled. Fonts are created on first use, shared by
//! every document at that zoom, and deleted when the cache is dropped.

use std::collections::HashMap;
use std::ptr::null_mut;

use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, DEFAULT_CHARSET, FW_BOLD, HFONT, HGDIOBJ, LOGFONTW,
    OUT_TT_PRECIS,
};

use crate::zoom::{scaled_font_height, DEFAULT_ZOOM};
use crate::font::EditorFont;

/// Base height of the scalable font. At this height Tahoma bold is within one pixel of the
/// stock SYSTEM_FONT's cell height, ascent and line width on a standard display.
const BASE_FONT_HEIGHT: i32 = -13;

/// Fonts for zoom percentages, created on demand and owned by this cache.
#[derive(Default)]
pub struct ZoomFonts {
    fonts: HashMap<(u16, Option<EditorFont>), HFONT>,
}

impl ZoomFonts {
    /// An empty cache. No Win32 font is created until the first non-default zoom is used.
    pub fn new() -> Self {
        Self::default()
    }

    /// The font for `percent`, created and cached on first use. The null handle at 100%
    /// restores the EDIT control's stock font.
    pub fn font_for(&mut self, percent: u16) -> Result<HFONT, String> {
        if percent == DEFAULT_ZOOM {
            return Ok(HFONT(null_mut()));
        }
        if let Some(&font) = self.fonts.get(&percent) {
            return Ok(font);
        }
        let mut logfont = base_logfont();
        logfont.lfHeight = scaled_font_height(logfont.lfHeight, percent);
        // SAFETY: `logfont` is a fully initialized LOGFONTW that lives for the call;
        // CreateFontIndirectW reads it synchronously and copies what it needs.
        let font = unsafe { CreateFontIndirectW(&logfont) };
        if font.0.is_null() {
            return Err(format!("failed to create a {percent}% font"));
        }
        self.fonts.insert(key, font);
        Ok(font)
    }
}

fn custom_logfont(font: EditorFont) -> LOGFONTW {\n    let mut logfont = LOGFONTW {\n        lfHeight: font.font_height(96),\n        lfWeight: 400,\n        lfCharSet: DEFAULT_CHARSET,\n        lfOutPrecision: OUT_TT_PRECIS,\n        ..LOGFONTW::default()\n    };\n    for (slot, unit) in logfont.lfFaceName.iter_mut().zip(font.family().encode_utf16()) { *slot = unit; }\n    logfont\n}\n\nfn base_logfont() -> LOGFONTW {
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
            // SAFETY: Each handle came from CreateFontIndirectW and is deleted exactly once, here.
            // The owning window destroys its EDIT controls before its state is dropped, so no
            // control still uses these fonts.
            let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ZoomFonts, HGDIOBJ, LOGFONTW};
    use crate::zoom::DEFAULT_ZOOM;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Graphics::Gdi::{GetObjectW, FW_BOLD};

    #[test]
    fn default_zoom_uses_the_native_control_font() {
        let mut fonts = ZoomFonts::new();
        let font = fonts
            .font_for(DEFAULT_ZOOM, None)
            .expect("100% needs no custom font");
        assert!(
            font.0.is_null(),
            "100% must restore the EDIT control's stock font"
        );
        assert!(
            fonts.fonts.is_empty(),
            "100% must not allocate a custom font"
        );
    }

    #[test]
    fn zoomed_font_is_scaled_tahoma_bold_and_cached() {
        let mut fonts = ZoomFonts::new();
        let first = fonts.font_for(110, None).expect("110% needs a custom font");
        let second = fonts
            .font_for(110)
            .expect("cached 110% font must be returned");
        assert_eq!(first.0, second.0, "same zoom level must share one HFONT");

        let mut logfont = LOGFONTW::default();
        // SAFETY: `first` is a live HFONT owned by `fonts`; GetObjectW writes at most
        // size_of::<LOGFONTW>() bytes into `logfont`, which is a valid writable buffer.
        let copied = unsafe {
            GetObjectW(
                HGDIOBJ(first.0),
                size_of::<LOGFONTW>() as i32,
                Some(&mut logfont as *mut LOGFONTW as *mut c_void),
            )
        };
        assert_eq!(copied, size_of::<LOGFONTW>() as i32);
        assert_eq!(logfont.lfHeight, -14, "110% scales the -13 base height");
        assert_eq!(logfont.lfWeight, FW_BOLD.0 as i32);
        let face = logfont
            .lfFaceName
            .iter()
            .copied()
            .take_while(|&unit| unit != 0)
            .collect::<Vec<_>>();
        assert_eq!(String::from_utf16_lossy(&face), "Tahoma");
    }
}

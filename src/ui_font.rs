//! The shared interface font (Segoe UI 9 pt) for native controls that Windows draws itself.

use windows::core::w;
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, FF_SWISS, FW_NORMAL, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS,
};

/// Pixel height of a negative-height LOGFONT for `points` at `dpi`.
pub fn pixel_height(points: i32, dpi: u32) -> i32 {
    -((points * dpi.max(96) as i32 + 36) / 72)
}

/// Owns the interface font for the current DPI. Replacing it keeps the old handle alive until the
/// owner is dropped, because controls may still reference it until they receive the new one.
pub struct UiFont {
    handle: HFONT,
    dpi: u32,
    retired: Vec<HFONT>,
}

impl UiFont {
    pub fn new() -> Self {
        Self {
            handle: HFONT::default(),
            dpi: 0,
            retired: Vec::new(),
        }
    }

    /// The font for `dpi`, created on first use and whenever the DPI changes. Null if GDI fails,
    /// which makes controls fall back to the system font.
    pub fn for_dpi(&mut self, dpi: u32) -> HFONT {
        let dpi = dpi.max(96);
        if self.dpi == dpi && !self.handle.0.is_null() {
            return self.handle;
        }
        // SAFETY: static null-terminated family name; CreateFontW returns an owned HFONT or null.
        let font = unsafe {
            CreateFontW(
                pixel_height(9, dpi),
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
                (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                w!("Segoe UI"),
            )
        };
        if font.0.is_null() {
            return self.handle;
        }
        if !self.handle.0.is_null() {
            self.retired.push(self.handle);
        }
        self.handle = font;
        self.dpi = dpi;
        font
    }
}

impl Default for UiFont {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for UiFont {
    fn drop(&mut self) {
        for font in self.retired.drain(..).chain([self.handle]) {
            if !font.0.is_null() {
                // SAFETY: each handle was created by CreateFontW here and is deleted exactly once,
                // after the windows that used it have been destroyed.
                let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::pixel_height;

    #[test]
    fn nine_points_is_twelve_pixels_at_96_dpi() {
        assert_eq!(pixel_height(9, 96), -12);
    }

    #[test]
    fn height_scales_with_dpi_and_never_goes_below_96() {
        assert_eq!(pixel_height(9, 192), -24);
        assert_eq!(pixel_height(9, 0), -12);
    }
}

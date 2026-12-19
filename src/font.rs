//! Validated font preferences shared by document views and settings.
use std::fmt;

pub const MAX_FONT_FAMILY_UNITS: usize = 31;
pub const MIN_FONT_SIZE_PT: u8 = 6;
pub const MAX_FONT_SIZE_PT: u8 = 72;

/// A validated font family and point size. The fixed UTF-16 storage keeps Settings Copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EditorFont {
    family: [u16; 32],
    size_pt: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontValidationError {
    EmptyFamily,
    FamilyTooLong,
    InvalidFamily,
    InvalidSize,
}

impl fmt::Display for FontValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyFamily => "Font family cannot be empty.",
            Self::FamilyTooLong => "Font family must fit in 31 UTF-16 characters.",
            Self::InvalidFamily => "Font family contains unsupported control characters.",
            Self::InvalidSize => "Font size must be between 6 and 72 points.",
        })
    }
}

impl EditorFont {
    pub fn new(family: &str, size_pt: u8) -> Result<Self, FontValidationError> {
        let family = family.trim();
        if family.is_empty() {
            return Err(FontValidationError::EmptyFamily);
        }
        if family.encode_utf16().count() > MAX_FONT_FAMILY_UNITS {
            return Err(FontValidationError::FamilyTooLong);
        }
        if family.chars().any(char::is_control) {
            return Err(FontValidationError::InvalidFamily);
        }
        if !(MIN_FONT_SIZE_PT..=MAX_FONT_SIZE_PT).contains(&size_pt) {
            return Err(FontValidationError::InvalidSize);
        }
        let mut units = [0; 32];
        for (slot, unit) in units.iter_mut().zip(family.encode_utf16()) {
            *slot = unit;
        }
        Ok(Self {
            family: units,
            size_pt,
        })
    }

    pub fn family(&self) -> String {
        let end = self.family.iter().position(|&unit| unit == 0).unwrap_or(32);
        String::from_utf16_lossy(&self.family[..end])
    }

    pub fn size_pt(&self) -> u8 {
        self.size_pt
    }

    pub fn font_height(&self, dpi: u32) -> i32 {
        -(((u32::from(self.size_pt) * dpi + 36) / 72).max(1) as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn font_profile_round_trips_family_and_size() {
        let font = EditorFont::new("Consolas", 12).unwrap();
        assert_eq!(font.family(), "Consolas");
        assert_eq!(font.size_pt(), 12);
    }
    #[test]
    fn font_profile_trims_and_rejects_invalid_values() {
        assert_eq!(EditorFont::new("  Arial  ", 10).unwrap().family(), "Arial");
        assert_eq!(
            EditorFont::new("", 10),
            Err(FontValidationError::EmptyFamily)
        );
        assert_eq!(
            EditorFont::new("Arial", 5),
            Err(FontValidationError::InvalidSize)
        );
        assert_eq!(
            EditorFont::new("A\nB", 10),
            Err(FontValidationError::InvalidFamily)
        );
    }
    #[test]
    fn font_height_uses_negative_logical_units() {
        let font = EditorFont::new("Arial", 12).unwrap();
        assert_eq!(font.font_height(96), -16);
    }
}

//! Zoom levels for the editor text (View → Zoom, Phase 3 B4).
//!
//! A zoom level is a percentage between `MIN_ZOOM` and `MAX_ZOOM`, moved by `ZOOM_STEP`. Only
//! the arithmetic lives here; the font is built from it in `zoom_fonts`.

/// Zoom percentage shown when a document is created.
pub const DEFAULT_ZOOM: u16 = 100;
/// Smallest allowed zoom percentage.
pub const MIN_ZOOM: u16 = 50;
/// Largest allowed zoom percentage.
pub const MAX_ZOOM: u16 = 300;
/// Constant distance between two adjacent zoom levels, in percentage points.
pub const ZOOM_STEP: u16 = 10;
/// Win32 `WHEEL_DELTA`: one mouse wheel detent in `WM_MOUSEWHEEL` delta units.
pub const WHEEL_DELTA: i32 = 120;

/// Add `delta` to `remainder` and return how many whole wheel detents it completes. A
/// positive count zooms in and a negative count zooms out; any partial detent is kept in
/// `remainder` so fine-resolution wheels accumulate the same way native scrolling does.
pub fn wheel_steps(delta: i32, remainder: &mut i32) -> i32 {
    let total = *remainder + delta;
    let steps = total / WHEEL_DELTA;
    *remainder = total - steps * WHEEL_DELTA;
    steps
}

/// A zoom percentage that is always within `MIN_ZOOM..=MAX_ZOOM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomLevel(u16);

impl ZoomLevel {
    /// The default level, 100%.
    pub const DEFAULT: Self = Self(DEFAULT_ZOOM);

    /// Build a level from any percentage, clamping it into the allowed range.
    pub fn from_percent(percent: u16) -> Self {
        Self(percent.clamp(MIN_ZOOM, MAX_ZOOM))
    }

    /// The percentage, between `MIN_ZOOM` and `MAX_ZOOM`.
    pub fn percent(self) -> u16 {
        self.0
    }

    /// The next larger level, or the same level at `MAX_ZOOM`.
    pub fn zoom_in(self) -> Self {
        Self(self.0.saturating_add(ZOOM_STEP).min(MAX_ZOOM))
    }

    /// The next smaller level, or the same level at `MIN_ZOOM`.
    pub fn zoom_out(self) -> Self {
        Self(self.0.saturating_sub(ZOOM_STEP).max(MIN_ZOOM))
    }

    /// The default level, whatever the current one is.
    pub fn restore_default(self) -> Self {
        Self::DEFAULT
    }

    /// Text for the menu, such as "Current zoom: 110%".
    pub fn label(self) -> String {
        format!("Current zoom: {}%", self.0)
    }
}

impl Default for ZoomLevel {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Font height for a zoom level. `base_height` is the font's `lfHeight`: negative values are
/// character heights, positive values are cell heights, and zero means the default size.
pub fn scaled_font_height(base_height: i32, percent: u16) -> i32 {
    // Round half away from zero. For a non-zero height and a percentage of at least
    // MIN_ZOOM, the result is never zero.
    let product = i64::from(base_height) * i64::from(percent);
    let rounding = if product < 0 { -50 } else { 50 };
    ((product + rounding) / 100) as i32
}

#[cfg(test)]
mod tests {
    use super::{
        scaled_font_height, wheel_steps, ZoomLevel, DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, WHEEL_DELTA,
        ZOOM_STEP,
    };

    #[test]
    fn default_level_is_one_hundred_percent() {
        assert_eq!(ZoomLevel::default().percent(), DEFAULT_ZOOM);
        assert_eq!(ZoomLevel::default().percent(), 100);
    }

    #[test]
    fn zoom_in_and_out_move_by_one_step() {
        assert_eq!(ZoomLevel::DEFAULT.zoom_in().percent(), 110);
        assert_eq!(ZoomLevel::DEFAULT.zoom_out().percent(), 90);
    }

    #[test]
    fn zoom_in_stops_at_the_maximum() {
        let mut level = ZoomLevel::DEFAULT;
        for _ in 0..100 {
            level = level.zoom_in();
        }
        assert_eq!(level.percent(), MAX_ZOOM);
        assert_eq!(level.zoom_in().percent(), MAX_ZOOM);
    }

    #[test]
    fn zoom_out_stops_at_the_minimum() {
        let mut level = ZoomLevel::DEFAULT;
        for _ in 0..100 {
            level = level.zoom_out();
        }
        assert_eq!(level.percent(), MIN_ZOOM);
        assert_eq!(level.zoom_out().percent(), MIN_ZOOM);
    }

    #[test]
    fn every_step_is_the_same_size() {
        let mut level = ZoomLevel::from_percent(MIN_ZOOM);
        let mut previous = level.percent();
        while level.percent() < MAX_ZOOM {
            level = level.zoom_in();
            assert_eq!(level.percent() - previous, ZOOM_STEP);
            previous = level.percent();
        }
    }

    #[test]
    fn restore_default_returns_one_hundred_percent_from_any_level() {
        assert_eq!(
            ZoomLevel::from_percent(MAX_ZOOM).restore_default(),
            ZoomLevel::DEFAULT
        );
        assert_eq!(
            ZoomLevel::from_percent(MIN_ZOOM).restore_default(),
            ZoomLevel::DEFAULT
        );
    }

    #[test]
    fn out_of_range_percentages_are_clamped() {
        assert_eq!(ZoomLevel::from_percent(0).percent(), MIN_ZOOM);
        assert_eq!(ZoomLevel::from_percent(u16::MAX).percent(), MAX_ZOOM);
        assert_eq!(ZoomLevel::from_percent(140).percent(), 140);
    }

    #[test]
    fn label_shows_the_current_percentage() {
        assert_eq!(ZoomLevel::from_percent(110).label(), "Current zoom: 110%");
    }

    #[test]
    fn scaling_keeps_the_default_height_at_one_hundred_percent() {
        assert_eq!(scaled_font_height(-16, 100), -16);
    }

    #[test]
    fn scaling_doubles_and_halves_the_height() {
        assert_eq!(scaled_font_height(-16, 200), -32);
        assert_eq!(scaled_font_height(-16, 50), -8);
    }

    #[test]
    fn scaling_rounds_to_the_nearest_height() {
        // -15 * 110 / 100 = -16.5, which rounds away from zero to -17.
        assert_eq!(scaled_font_height(-15, 110), -17);
    }

    #[test]
    fn scaling_keeps_positive_cell_heights_positive() {
        assert_eq!(scaled_font_height(16, 200), 32);
    }

    #[test]
    fn scaling_never_turns_a_font_into_zero_height() {
        assert_eq!(scaled_font_height(-1, 50), -1);
        assert_eq!(scaled_font_height(1, 50), 1);
    }

    #[test]
    fn scaling_leaves_the_default_size_marker_alone() {
        assert_eq!(scaled_font_height(0, 200), 0);
    }

    #[test]
    fn wheel_delta_accumulates_into_whole_detent_steps() {
        let mut remainder = 0;
        assert_eq!(wheel_steps(WHEEL_DELTA, &mut remainder), 1);
        assert_eq!(remainder, 0);
        assert_eq!(wheel_steps(-WHEEL_DELTA, &mut remainder), -1);
        assert_eq!(remainder, 0);
        assert_eq!(wheel_steps(60, &mut remainder), 0);
        assert_eq!(wheel_steps(60, &mut remainder), 1);
        assert_eq!(wheel_steps(-60, &mut remainder), 0);
        assert_eq!(wheel_steps(-60, &mut remainder), -1);
        assert_eq!(remainder, 0);
    }

    #[test]
    fn wheel_delta_handles_multiple_steps_and_partial_remainder() {
        let mut remainder = 0;
        assert_eq!(wheel_steps(2 * WHEEL_DELTA + 30, &mut remainder), 2);
        assert_eq!(remainder, 30);
        assert_eq!(wheel_steps(-WHEEL_DELTA - 30, &mut remainder), -1);
        assert_eq!(remainder, 0);
        assert_eq!(wheel_steps(i16::MIN as i32, &mut remainder), -273);
        assert_eq!(remainder, -8);
    }
}

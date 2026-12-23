//! Pure geometry of the find bar, so it can be tested without a window.
//!
//! All inputs and outputs are device pixels at the given DPI. Text widths are measured by the
//! caller with the real font, so a longer translation never gets clipped by a fixed slot.

/// A horizontal slot: left edge and width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub x: i32,
    pub w: i32,
}

impl Slot {
    pub const fn right(self) -> i32 {
        self.x + self.w
    }
}

/// Measured widths of the controls whose size depends on their text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlWidths {
    pub match_case: i32,
    pub wrap_around: i32,
    pub replace: i32,
    pub replace_all: i32,
}

/// Placement of every control of the bar for one client width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarLayout {
    pub expand: Slot,
    pub query: Slot,
    pub previous: Slot,
    pub next: Slot,
    pub match_case: Slot,
    pub wrap_around: Slot,
    /// `None` when there is no room left for the status message.
    pub status: Option<Slot>,
    pub close: Slot,
    pub replace: Slot,
    pub replace_button: Slot,
    pub replace_all: Slot,
}

// Logical sizes at 96 DPI.
const PAD: i32 = 8;
const EXPAND_W: i32 = 26;
const GAP: i32 = 6;
const ICON_W: i32 = 28;
const ICON_GAP: i32 = 4;
const CLOSE_W: i32 = 28;
const QUERY_MIN: i32 = 90;
const QUERY_COMFORT: i32 = 150;
const QUERY_MAX: i32 = 300;
const STATUS_MIN: i32 = 120;
const FIELD_X: i32 = 38;

/// Place the controls of the bar for a client `width` at `dpi`.
///
/// The search field takes the spare width up to a cap. The status message appears only when the
/// field can keep a comfortable size, so a narrow window loses the message before it loses
/// anything usable. The close button stays pinned to the right edge.
pub fn compute(width: i32, dpi: u32, widths: ControlWidths) -> BarLayout {
    let s = |value: i32| crate::top_bar::scale_for_dpi(value, dpi);
    let (pad, gap, icon) = (s(PAD), s(GAP), s(ICON_W));
    let icon_gap = s(ICON_GAP);
    let field_x = s(FIELD_X);

    let expand = Slot {
        x: s(6),
        w: s(EXPAND_W),
    };
    let close = Slot {
        x: (width - pad - s(CLOSE_W)).max(0),
        w: s(CLOSE_W),
    };

    // Everything between the search field and the close button except the status message.
    let after_query =
        gap + icon + icon_gap + icon + gap + widths.match_case + gap + widths.wrap_around;
    let available = close.x - gap - field_x - after_query;
    let with_status = available - gap - s(STATUS_MIN);
    let (query_w, show_status) = if with_status >= s(QUERY_COMFORT) {
        (with_status.min(s(QUERY_MAX)), true)
    } else {
        (available.clamp(s(QUERY_MIN), s(QUERY_MAX)), false)
    };

    let query = Slot {
        x: field_x,
        w: query_w,
    };
    let previous = Slot {
        x: query.right() + gap,
        w: icon,
    };
    let next = Slot {
        x: previous.right() + icon_gap,
        w: icon,
    };
    let match_case = Slot {
        x: next.right() + gap,
        w: widths.match_case,
    };
    let wrap_around = Slot {
        x: match_case.right() + gap,
        w: widths.wrap_around,
    };
    let status = show_status.then(|| {
        let x = wrap_around.right() + gap;
        Slot {
            x,
            w: (close.x - gap - x).max(0),
        }
    });

    let replace = Slot {
        x: query.x,
        w: query.w,
    };
    let replace_button = Slot {
        x: replace.right() + gap,
        w: widths.replace,
    };
    let replace_all = Slot {
        x: replace_button.right() + gap,
        w: widths.replace_all,
    };

    BarLayout {
        expand,
        query,
        previous,
        next,
        match_case,
        wrap_around,
        status,
        close,
        replace,
        replace_button,
        replace_all,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: ControlWidths = ControlWidths {
        match_case: 100,
        wrap_around: 130,
        replace: 84,
        replace_all: 100,
    };

    fn all(layout: &BarLayout) -> Vec<Slot> {
        let mut slots = vec![
            layout.expand,
            layout.query,
            layout.previous,
            layout.next,
            layout.match_case,
            layout.wrap_around,
            layout.close,
        ];
        slots.extend(layout.status);
        slots
    }

    #[test]
    fn row_one_controls_never_overlap_and_stay_inside_the_window() {
        for width in [520, 640, 760, 960, 1280, 1920] {
            let layout = compute(width, 96, WIDTHS);
            let mut slots = all(&layout);
            slots.sort_by_key(|slot| slot.x);
            for pair in slots.windows(2) {
                assert!(pair[0].right() <= pair[1].x, "width {width}: {pair:?}");
            }
            assert!(slots.last().unwrap().right() <= width, "width {width}");
            assert!(slots.first().unwrap().x >= 0);
        }
    }

    #[test]
    fn close_button_is_pinned_to_the_right_edge() {
        let layout = compute(900, 96, WIDTHS);
        assert_eq!(layout.close.right(), 900 - 8);
        let narrow = compute(520, 96, WIDTHS);
        assert_eq!(narrow.close.right(), 520 - 8);
    }

    #[test]
    fn query_field_grows_with_the_window_up_to_a_cap() {
        let narrow = compute(560, 96, WIDTHS).query.w;
        let wide = compute(900, 96, WIDTHS).query.w;
        let huge = compute(1920, 96, WIDTHS).query.w;
        assert!(narrow >= 90, "never narrower than the minimum: {narrow}");
        assert!(wide > narrow);
        assert_eq!(huge, 300);
    }

    #[test]
    fn status_message_is_dropped_before_anything_else_when_space_runs_out() {
        assert!(compute(1280, 96, WIDTHS).status.is_some());
        let tight = compute(600, 96, WIDTHS);
        assert!(tight.status.is_none());
        assert!(tight.query.w >= 90);
    }

    #[test]
    fn label_widths_are_honoured_so_text_is_not_clipped() {
        let layout = compute(1280, 96, WIDTHS);
        assert_eq!(layout.match_case.w, WIDTHS.match_case);
        assert_eq!(layout.wrap_around.w, WIDTHS.wrap_around);
        assert_eq!(layout.replace_button.w, WIDTHS.replace);
        assert_eq!(layout.replace_all.w, WIDTHS.replace_all);
    }

    #[test]
    fn replace_row_lines_up_with_the_search_field() {
        let layout = compute(1280, 96, WIDTHS);
        assert_eq!(layout.replace.x, layout.query.x);
        assert_eq!(layout.replace.w, layout.query.w);
        assert!(layout.replace_button.x >= layout.replace.right());
        assert!(layout.replace_all.x >= layout.replace_button.right());
    }

    #[test]
    fn fixed_sizes_scale_with_dpi() {
        let normal = compute(1280, 96, WIDTHS);
        let doubled = compute(2560, 192, WIDTHS);
        assert_eq!(doubled.expand.w, normal.expand.w * 2);
        assert_eq!(doubled.previous.w, normal.previous.w * 2);
        assert_eq!(doubled.close.w, normal.close.w * 2);
        assert_eq!(doubled.query.w, normal.query.w * 2);
    }
}

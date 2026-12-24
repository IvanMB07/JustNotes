//! Pure geometry of the find bar, so it can be tested without a window.
//!
//! All inputs and outputs are device pixels at the given DPI. Text widths are measured by the
//! caller with the real font, so a longer translation never gets clipped by a fixed slot.

use windows::Win32::Foundation::RECT;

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
    /// The history chevron sits inside the right edge of the search field.
    pub history: Slot,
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

/// Maximum number of remembered searches shown in the history dropdown.
pub const HISTORY_MAX_ITEMS: usize = 8;

// Logical geometry at 96 DPI.
const SIDE_PAD: i32 = 8;
const TOP_PAD: i32 = 6;
const ROW_GAP: i32 = 6;
const FIELD_HEIGHT: i32 = 30;
const CONTROL_SIZE: i32 = 28;
const EXPAND_GAP: i32 = 6;
const GAP: i32 = 8;
const ICON_GAP: i32 = 2;
const OPTION_GAP: i32 = 8;
const GROUP_GAP: i32 = 10;
const QUERY_MIN: i32 = 100;
const QUERY_COMFORT: i32 = 150;
const QUERY_MAX: i32 = 360;
const STATUS_MIN: i32 = 110;
const HISTORY_W: i32 = 28;
const HISTORY_RIGHT_INSET: i32 = 2;
const QUERY_ICON_AREA: i32 = 30;
const FIELD_EDIT_INSET_Y: i32 = 6;
const REPLACE_SIDE_INSET: i32 = 10;
const HISTORY_PAD: i32 = 4;
const HISTORY_ITEM_H: i32 = 28;
const HISTORY_MIN_W: i32 = 180;
const HISTORY_MAX_W: i32 = 420;

fn s(value: i32, dpi: u32) -> i32 {
    crate::top_bar::scale_for_dpi(value, dpi)
}

/// Height of the find bar, including both rows when `expanded`.
pub fn bar_height(dpi: u32, expanded: bool) -> i32 {
    let top = s(TOP_PAD, dpi);
    let field = s(FIELD_HEIGHT, dpi);
    let second_row = if expanded { s(ROW_GAP, dpi) + field } else { 0 };
    top * 2 + field + second_row
}

/// Top edge of a row inside the bar: 0 for search, 1 for replace.
pub fn row_top(dpi: u32, row: usize) -> i32 {
    s(TOP_PAD, dpi) + row as i32 * (s(FIELD_HEIGHT, dpi) + s(ROW_GAP, dpi))
}

/// Height of a search or replace field.
pub fn field_height(dpi: u32) -> i32 {
    s(FIELD_HEIGHT, dpi)
}

/// Height of a custom button or checkbox control.
pub fn control_height(dpi: u32) -> i32 {
    s(CONTROL_SIZE, dpi)
}

/// Bounds of a control centered vertically in `row`.
pub fn control_rect(slot: Slot, row: usize, dpi: u32) -> RECT {
    let top = row_top(dpi, row) + (field_height(dpi) - control_height(dpi)) / 2;
    RECT {
        left: slot.x,
        top,
        right: slot.right(),
        bottom: top + control_height(dpi),
    }
}

/// Painted bounds of a search or replace field.
pub fn field_rect(slot: Slot, row: usize, dpi: u32) -> RECT {
    let top = row_top(dpi, row);
    RECT {
        left: slot.x,
        top,
        right: slot.right(),
        bottom: top + field_height(dpi),
    }
}

/// Bounds of the native EDIT child inside the query field, leaving space for the search icon
/// on the left and the history chevron on the right.
pub fn query_edit_rect(query: Slot, dpi: u32) -> RECT {
    let field = field_rect(query, 0, dpi);
    let history = history_slot(query, dpi);
    let inset = s(FIELD_EDIT_INSET_Y, dpi);
    let left = field.left + s(QUERY_ICON_AREA, dpi);
    let right = history.x - s(2, dpi);
    RECT {
        left,
        top: field.top + inset,
        right: right.max(left),
        bottom: (field.bottom - inset).max(field.top + inset),
    }
}

/// Bounds of the native EDIT child inside the replace field, with balanced side padding.
pub fn replace_edit_rect(replace: Slot, dpi: u32) -> RECT {
    let field = field_rect(replace, 1, dpi);
    let inset = s(FIELD_EDIT_INSET_Y, dpi);
    let side = s(REPLACE_SIDE_INSET, dpi).min(field.right - field.left);
    RECT {
        left: field.left + side,
        top: field.top + inset,
        right: (field.right - side).max(field.left + side),
        bottom: (field.bottom - inset).max(field.top + inset),
    }
}

fn history_slot(query: Slot, dpi: u32) -> Slot {
    let width = s(HISTORY_W, dpi);
    Slot {
        x: query.right() - width - s(HISTORY_RIGHT_INSET, dpi),
        w: width,
    }
}

/// Place the controls of the bar for a client `width` at `dpi`.
///
/// The search field takes the spare width up to a cap. The status message appears only when the
/// field can keep a comfortable size, so a narrow window loses the message before it loses
/// anything usable. The close button stays pinned to the right edge.
pub fn compute(width: i32, dpi: u32, widths: ControlWidths) -> BarLayout {
    let (side, gap, control) = (s(SIDE_PAD, dpi), s(GAP, dpi), s(CONTROL_SIZE, dpi));
    let query_x = side + control + s(EXPAND_GAP, dpi);

    let expand = Slot {
        x: side,
        w: control,
    };
    let close = Slot {
        x: (width - side - control).max(0),
        w: control,
    };

    // Everything between the search field and the close button except the status message.
    let after_query = gap
        + control
        + s(ICON_GAP, dpi)
        + control
        + s(GROUP_GAP, dpi)
        + widths.match_case
        + s(OPTION_GAP, dpi)
        + widths.wrap_around;
    let available = close.x - gap - query_x - after_query;
    let with_status = available - gap - s(STATUS_MIN, dpi);
    let (query_w, show_status) = if with_status >= s(QUERY_COMFORT, dpi) {
        (with_status.min(s(QUERY_MAX, dpi)), true)
    } else {
        (available.clamp(s(QUERY_MIN, dpi), s(QUERY_MAX, dpi)), false)
    };

    let query = Slot {
        x: query_x,
        w: query_w,
    };
    let history = history_slot(query, dpi);
    let previous = Slot {
        x: query.right() + gap,
        w: control,
    };
    let next = Slot {
        x: previous.right() + s(ICON_GAP, dpi),
        w: control,
    };
    let match_case = Slot {
        x: next.right() + s(GROUP_GAP, dpi),
        w: widths.match_case,
    };
    let wrap_around = Slot {
        x: match_case.right() + s(OPTION_GAP, dpi),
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
        history,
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

/// Width and height of the history dropdown below the search field.
pub fn history_popup_size(query: Slot, entry_count: usize, dpi: u32) -> (i32, i32) {
    let width = query
        .w
        .max(s(HISTORY_MIN_W, dpi))
        .min(s(HISTORY_MAX_W, dpi));
    let rows = entry_count.clamp(1, HISTORY_MAX_ITEMS) as i32;
    let height = s(HISTORY_PAD, dpi) * 2 + rows * s(HISTORY_ITEM_H, dpi);
    (width, height)
}

/// Bounds of the history dropdown: directly below the search field and kept inside a panel of
/// `panel_width` pixels.
pub fn history_popup_rect(panel_width: i32, query: Slot, entry_count: usize, dpi: u32) -> RECT {
    let (raw_width, height) = history_popup_size(query, entry_count, dpi);
    let width = raw_width.min(panel_width.max(1));
    let field = field_rect(query, 0, dpi);
    let top = field.bottom + s(2, dpi);
    let left = query.x.min((panel_width - width).max(0)).max(0);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Bounds of one history row inside a dropdown `popup` with the standard inner padding.
pub fn history_item_rect(popup: RECT, index: usize, dpi: u32) -> RECT {
    let pad = s(HISTORY_PAD, dpi);
    let item_h = s(HISTORY_ITEM_H, dpi);
    let top = popup.top + pad + index as i32 * item_h;
    RECT {
        left: popup.left + pad,
        top,
        right: popup.right - pad,
        bottom: top + item_h,
    }
}

/// Index of the history entry under client coordinate `y`, or `None` in the padding area or
/// while the list is empty.
pub fn history_item_at(y: i32, entry_count: usize, dpi: u32) -> Option<usize> {
    if entry_count == 0 {
        return None;
    }
    let pad = s(HISTORY_PAD, dpi);
    let item_h = s(HISTORY_ITEM_H, dpi);
    let rows = entry_count.min(HISTORY_MAX_ITEMS) as i32;
    if y < pad || y >= pad + rows * item_h || item_h <= 0 {
        return None;
    }
    Some(((y - pad) / item_h) as usize)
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

    fn scaled_widths(dpi: u32) -> ControlWidths {
        let s = |value: i32| crate::top_bar::scale_for_dpi(value, dpi);
        ControlWidths {
            match_case: s(WIDTHS.match_case),
            wrap_around: s(WIDTHS.wrap_around),
            replace: s(WIDTHS.replace),
            replace_all: s(WIDTHS.replace_all),
        }
    }

    #[test]
    fn row_one_controls_never_overlap_and_stay_inside_the_window() {
        for (width, dpi) in [
            (520, 96),
            (600, 96),
            (760, 96),
            (960, 96),
            (1920, 96),
            (900, 144),
        ] {
            let layout = compute(width, dpi, scaled_widths(dpi));
            let mut slots = all(&layout);
            slots.sort_by_key(|slot| slot.x);
            for pair in slots.windows(2) {
                assert!(
                    pair[0].right() <= pair[1].x,
                    "width {width} dpi {dpi}: {pair:?}"
                );
            }
            assert!(
                slots.last().unwrap().right() <= width,
                "width {width} dpi {dpi}"
            );
            assert!(slots.first().unwrap().x >= 0);
        }
    }

    #[test]
    fn history_chevron_stays_inside_the_query_field() {
        for dpi in [96, 144] {
            let layout = compute(960, dpi, scaled_widths(dpi));
            assert!(layout.history.x >= layout.query.x + s(QUERY_ICON_AREA, dpi));
            assert!(layout.history.right() <= layout.query.right());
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
        let narrow = compute(520, 96, WIDTHS).query.w;
        let wide = compute(960, 96, WIDTHS).query.w;
        let huge = compute(1920, 96, WIDTHS).query.w;
        assert!(narrow >= 100, "never narrower than the minimum: {narrow}");
        assert!(wide > narrow);
        assert_eq!(huge, 360);
    }

    #[test]
    fn status_message_is_dropped_before_anything_else_when_space_runs_out() {
        assert!(compute(1280, 96, WIDTHS).status.is_some());
        let tight = compute(600, 96, WIDTHS);
        assert!(tight.status.is_none());
        assert!(tight.query.w >= 100);
        let six_hundred = compute(600, 96, scaled_widths(96));
        assert!(
            six_hundred.query.w > 180,
            "600 px still leaves a usable field"
        );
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
        assert!(layout.replace_all.right() <= 1280);
    }

    #[test]
    fn fixed_sizes_and_field_geometry_scale_with_dpi() {
        let normal = compute(1280, 96, WIDTHS);
        let doubled = compute(2560, 192, WIDTHS);
        assert_eq!(doubled.expand.w, normal.expand.w * 2);
        assert_eq!(doubled.previous.w, normal.previous.w * 2);
        assert_eq!(doubled.close.w, normal.close.w * 2);
        assert_eq!(doubled.query.w, normal.query.w * 2);
        assert_eq!(bar_height(192, true), bar_height(96, true) * 2);
        assert_eq!(bar_height(144, false), 63);
        assert_eq!(bar_height(144, true), 117);
    }

    #[test]
    fn native_edit_rects_stay_inside_their_fields_and_scale() {
        for dpi in [96, 120, 144] {
            let layout = compute(960, dpi, scaled_widths(dpi));
            let query = field_rect(layout.query, 0, dpi);
            let query_edit = query_edit_rect(layout.query, dpi);
            assert!(query_edit.left >= query.left + s(QUERY_ICON_AREA, dpi));
            assert!(query_edit.right <= layout.history.x);
            assert!(query_edit.top > query.top && query_edit.bottom < query.bottom);
            assert_eq!(query_edit.top - query.top, query.bottom - query_edit.bottom);

            let replace = field_rect(layout.replace, 1, dpi);
            let replace_edit = replace_edit_rect(layout.replace, dpi);
            assert!(replace_edit.left > replace.left && replace_edit.right < replace.right);
            assert!(replace_edit.top > replace.top && replace_edit.bottom < replace.bottom);
            assert_eq!(
                replace_edit.top - replace.top,
                replace.bottom - replace_edit.bottom
            );
            assert_eq!(
                control_rect(layout.close, 0, dpi).bottom - control_rect(layout.close, 0, dpi).top,
                control_height(dpi)
            );
        }
    }

    #[test]
    fn history_popup_sizes_rows_and_maps_the_pointer_to_an_entry() {
        let query = Slot { x: 42, w: 220 };
        let (width, height) = history_popup_size(query, 3, 96);
        assert_eq!(width, 220);
        assert_eq!(height, 8 + 3 * 28);
        assert_eq!(history_item_at(8 + 28 + 5, 3, 96), Some(1));
        assert_eq!(history_item_at(2, 3, 96), None);
        assert_eq!(history_item_at(92, 3, 96), None);

        let empty = history_popup_size(Slot { x: 0, w: 120 }, 0, 96);
        assert_eq!(empty, (180, 8 + 28));
        assert_eq!(history_item_at(10, 0, 96), None);
        let (scaled_w, scaled_h) = history_popup_size(Slot { x: 84, w: 440 }, 3, 192);
        assert_eq!(scaled_w, 440);
        assert_eq!(scaled_h, height * 2);
    }

    #[test]
    fn history_popup_sits_below_the_search_field_and_stays_inside_the_panel() {
        let layout = compute(960, 96, WIDTHS);
        let popup = history_popup_rect(960, layout.query, 3, 96);
        let field = field_rect(layout.query, 0, 96);
        assert_eq!(popup.left, layout.query.x);
        assert_eq!(popup.right, layout.query.right());
        assert_eq!(popup.top, field.bottom + 2);
        assert_eq!(popup.bottom - popup.top, 8 + 3 * 28);

        let narrow = Slot { x: 500, w: 120 };
        let clamped = history_popup_rect(600, narrow, 2, 96);
        assert!(clamped.left >= 0);
        assert!(clamped.right <= 600);
        assert_eq!(clamped.left, 420);
        let tight = history_popup_rect(150, narrow, 2, 96);
        assert_eq!(tight.left, 0);
        assert_eq!(tight.right, 150);

        let item = history_item_rect(popup, 1, 96);
        assert_eq!(item.left, popup.left + 4);
        assert_eq!(item.right, popup.right - 4);
        assert_eq!(item.top, popup.top + 4 + 28);
        assert_eq!(item.bottom - item.top, 28);
    }
}

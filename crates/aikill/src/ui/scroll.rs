//! Shared row-window scrolling: derives which slice of a list is visible from the current
//! selection (no `AppState` field — pure function of selection/total/capacity, so a scrolled-off
//! selection always self-corrects on the next frame) and draws a ▲/track/▼ indicator in a block's
//! right column when its rows overflow it. Extracted from `triage.rs`'s original card-grid
//! scrolling (kept the exact offset-pinning formula and glyph track) after Scanner and Path tree
//! turned out to need the identical shape at leaf-row granularity, and `agent_split.rs`'s sidebar
//! already had a third copy of the offset math inline — rather than let a fourth view hand-roll
//! it again, this is now the one implementation all of them call.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Span;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use super::hittest::{HitAction, HitRegistry};
use crate::theme::Palette;

/// The visible window's top offset for `selected` out of `total` items shown `capacity` at a
/// time, derived fresh each frame: pins the selection to the window's trailing edge once it
/// scrolls past the last visible slot, otherwise leaves the window at the top.
pub fn window_offset(selected: usize, total: usize, capacity: usize) -> usize {
    if capacity == 0 || total <= capacity {
        return 0;
    }
    let max_scroll = total - capacity;
    selected.saturating_sub(capacity - 1).min(max_scroll)
}

/// Draws a ▲/track/▼ indicator along `area`'s right edge; `total`/`capacity` are in whatever unit
/// the caller windowed by (leaf rows for Scanner/Path tree, grid rows for Triage's card grid) so
/// the thumb stays proportional to that caller's own notion of a "row". No-op when everything
/// already fits (`total <= capacity`) — callers should also skip reserving the indicator's column
/// in that case so unscrolled rows keep the block's full width.
pub fn draw_scrollbar(
    frame: &mut Frame,
    area: Rect,
    offset: usize,
    total: usize,
    capacity: usize,
    palette: &Palette,
) {
    if total <= capacity || area.width == 0 || area.height < 3 {
        return;
    }
    let max_scroll = total - capacity;
    let x = area.x + area.width - 1;
    let track_h = area.height.saturating_sub(2);

    let up_color = if offset > 0 {
        palette.accent
    } else {
        palette.border
    };
    frame.render_widget(
        Paragraph::new(Span::styled("▲", Style::new().fg(up_color))),
        Rect {
            x,
            y: area.y,
            width: 1,
            height: 1,
        },
    );
    let down_color = if offset < max_scroll {
        palette.accent
    } else {
        palette.border
    };
    frame.render_widget(
        Paragraph::new(Span::styled("▼", Style::new().fg(down_color))),
        Rect {
            x,
            y: area.y + 1 + track_h,
            width: 1,
            height: 1,
        },
    );

    let thumb_h = ((track_h as f64 * capacity as f64 / total as f64).round() as u16)
        .max(1)
        .min(track_h);
    let thumb_y_offset = if max_scroll > 0 {
        (((track_h.saturating_sub(thumb_h)) as f64) * (offset as f64 / max_scroll as f64)).round()
            as u16
    } else {
        0
    };
    let thumb_start = area.y + 1 + thumb_y_offset;
    for row in 0..track_h {
        let y = area.y + 1 + row;
        let in_thumb = y >= thumb_start && y < thumb_start + thumb_h;
        let color = if in_thumb {
            palette.accent
        } else {
            palette.border
        };
        frame.render_widget(
            Paragraph::new(Span::styled("│", Style::new().fg(color))),
            Rect {
                x,
                y,
                width: 1,
                height: 1,
            },
        );
    }
}

/// A scrollbar's track geometry (its rows, excluding the arrow rows above/below) plus the item
/// count it spans — everything [`row_to_index`] needs to turn a clicked or dragged row back into
/// an item index. Carried on [`super::hittest::HitAction::ScrubListIndex`] so the event loop can
/// keep mapping rows to an index for the lifetime of a drag, including rows outside `track` once
/// the cursor leaves the block (clamped, per the map's "cursor leaves the block" rule), without
/// re-querying the hit registry — which only reflects whatever the frame just drawn registered,
/// not out-of-bounds rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollTrack {
    pub track: Rect,
    pub total: usize,
}

impl ScrollTrack {
    /// `row`, clamped into `0..track.height`, relative to the track's own top edge.
    pub fn row_in_track(&self, row: u16) -> usize {
        let max = self.track.height.saturating_sub(1);
        row.saturating_sub(self.track.y).min(max) as usize
    }
}

/// The inverse of [`window_offset`]: given a row within a track of height `track_h` (already
/// clamped via [`ScrollTrack::row_in_track`]), which of `total` items does it correspond to.
/// Maps proportionally across the *full* item range rather than the currently-visible window —
/// matching the map's "no distinction between grabbed the thumb and grabbed empty track" rule, a
/// click anywhere in the column jumps straight to that fraction of the whole list, not a
/// page-relative scroll.
pub fn row_to_index(row_in_track: usize, track_h: u16, total: usize) -> usize {
    if total == 0 {
        return 0;
    }
    let max_row = track_h.saturating_sub(1);
    if max_row == 0 {
        return 0;
    }
    let row = (row_in_track as u16).min(max_row);
    let frac = row as f64 / max_row as f64;
    (frac * (total - 1) as f64).round() as usize
}

/// The up-arrow/down-arrow/track hit rects for a scrollbar over `area`, matching the glyphs
/// [`draw_scrollbar`] paints there — `None` when [`draw_scrollbar`] would itself no-op. Shared by
/// [`register_hits`] and Path tree's own registration: Path tree's rows mix `Dir`/`Leaf` entries,
/// so a track/thumb click there needs a different [`super::hittest::HitAction`] than
/// `ScrubListIndex` carries (a `Dir` row has no `list_index` of its own), but the geometry is
/// identical.
pub fn hit_regions(area: Rect, total: usize, capacity: usize) -> Option<(Rect, Rect, Rect)> {
    if total <= capacity || area.width == 0 || area.height < 3 {
        return None;
    }
    let x = area.x + area.width - 1;
    let track_h = area.height.saturating_sub(2);
    let up = Rect {
        x,
        y: area.y,
        width: 1,
        height: 1,
    };
    let down = Rect {
        x,
        y: area.y + 1 + track_h,
        width: 1,
        height: 1,
    };
    let track = Rect {
        x,
        y: area.y + 1,
        width: 1,
        height: track_h,
    };
    Some((up, down, track))
}

/// Registers a scrollbar's interactive regions (arrows + track/thumb) into `hit`, matching the
/// glyphs [`draw_scrollbar`] draws over the same `area`. Split out from `draw_scrollbar` itself —
/// rather than folding registration into it — because not every caller has decided its own
/// row→index mapping yet (Triage's card grid windows by row-of-cards, not by `list_index`);
/// callers opt in once they have.
pub fn register_hits(hit: &mut HitRegistry, area: Rect, total: usize, capacity: usize) {
    let Some((up, down, track)) = hit_regions(area, total, capacity) else {
        return;
    };
    hit.register(up, HitAction::NudgeListIndex(-1));
    hit.register(down, HitAction::NudgeListIndex(1));
    hit.register(
        track,
        HitAction::ScrubListIndex(ScrollTrack { track, total }),
    );
}

#[cfg(test)]
mod tests {
    use super::{row_to_index, window_offset, ScrollTrack};
    use ratatui::layout::Rect;

    #[test]
    fn row_to_index_maps_top_and_bottom_row_to_first_and_last_item() {
        assert_eq!(row_to_index(0, 10, 100), 0);
        assert_eq!(row_to_index(9, 10, 100), 99);
    }

    #[test]
    fn row_to_index_is_proportional_across_the_full_track() {
        assert_eq!(row_to_index(5, 11, 101), 50);
    }

    #[test]
    fn row_to_index_clamps_rows_past_the_track() {
        assert_eq!(row_to_index(999, 10, 100), 99);
    }

    #[test]
    fn row_to_index_is_zero_for_a_degenerate_single_row_track() {
        assert_eq!(row_to_index(0, 1, 100), 0);
        assert_eq!(row_to_index(0, 0, 100), 0);
    }

    #[test]
    fn row_to_index_is_zero_for_an_empty_list() {
        assert_eq!(row_to_index(5, 10, 0), 0);
    }

    #[test]
    fn scroll_track_row_in_track_clamps_above_and_below() {
        let track = ScrollTrack {
            track: Rect {
                x: 0,
                y: 5,
                width: 1,
                height: 10,
            },
            total: 100,
        };
        assert_eq!(track.row_in_track(0), 0, "above the track clamps to 0");
        assert_eq!(track.row_in_track(5), 0, "the track's own top row");
        assert_eq!(track.row_in_track(7), 2);
        assert_eq!(
            track.row_in_track(999),
            9,
            "below the track clamps to the last row"
        );
    }

    #[test]
    fn offset_stays_zero_when_everything_fits() {
        assert_eq!(window_offset(0, 2, 2), 0);
        assert_eq!(window_offset(5, 2, 2), 0);
    }

    #[test]
    fn offset_stays_zero_while_selection_is_within_the_first_window() {
        assert_eq!(window_offset(0, 5, 2), 0);
        assert_eq!(window_offset(1, 5, 2), 0);
    }

    #[test]
    fn offset_pins_selection_to_the_windows_trailing_edge() {
        assert_eq!(window_offset(2, 5, 2), 1);
        assert_eq!(window_offset(3, 5, 2), 2);
        assert_eq!(window_offset(4, 5, 2), 3);
    }

    #[test]
    fn offset_never_exceeds_max_scroll() {
        assert_eq!(window_offset(999, 5, 2), 3);
    }

    #[test]
    fn zero_capacity_never_scrolls() {
        assert_eq!(window_offset(10, 20, 0), 0);
    }
}

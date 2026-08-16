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

#[cfg(test)]
mod tests {
    use super::window_offset;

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

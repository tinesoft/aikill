//! Triage (view 5), per `design/README.md`'s "5. Triage cards" section, against the chrome/modal/
//! hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
//! screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md) established, and
//! the 20-agent layout decisions [Chip colors + Triage layout for 20
//! agents](../../../.scratch/aikill/issues/34-chip-colors-triage-layout-20-agents.md) already made
//! (found-only cards, a 2-visible-row cap with an edge scrollbar, a pinned detail strip). Last of
//! the four remaining views, built after [Agent split](../../../.scratch/aikill/issues/41-ratatui-agent-split.md)
//! so it can reuse that ticket's agent-selection rendering conventions.
//!
//! `AppState` gained no new field for the >2-row scroll case: the visible row window is derived
//! from `card_index` at render time (`offset = selected_row.saturating_sub(visible_rows - 1)`,
//! clamped to `max_scroll`) — the exact same "pin the selection to the window's trailing edge
//! once scrolled" shape [`agent_split::draw_sidebar`]'s own scroll offset already established,
//! just at row granularity instead of per-agent. This differs from `Aikill.dc.html`'s `cardScroll`,
//! which is stateful and path-dependent (minimal-movement scrolling that remembers where the
//! window was) — the derived version can't replicate that hysteresis, but it satisfies the same
//! invariant (the selected card is always inside the visible window) without a new `AppState`
//! field, consistent with ticket 41's precedent.

use std::time::SystemTime;

use aikill_core::AgentId;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use super::hittest::{HitAction, HitRegistry};
use super::RowBuilder;
use crate::app::AppState;
use crate::theme::{self, Palette};

const CARD_HEIGHT: u16 = 11;
const VISIBLE_ROWS: u16 = 2;

/// `s`/`S`/`/` are omitted for the same reason [`super::agent_split::key_hints`] omits them: the
/// detail strip's list is `AppState::targets_for_agent`, which doesn't respond to sort or filter.
pub fn key_hints(_state: &AppState) -> Vec<(String, String)> {
    vec![
        ("1-5".into(), "layout".into()),
        ("←→".into(), "agent".into()),
        ("↑↓".into(), "move".into()),
        ("space".into(), "mark".into()),
        ("a".into(), "safe".into()),
        ("n".into(), "clear".into()),
        ("d".into(), "delete".into()),
        ("r".into(), "rescan".into()),
        ("t".into(), "theme".into()),
        ("T".into(), "accent".into()),
        ("?".into(), "help".into()),
        ("q".into(), "quit".into()),
    ]
}

pub fn draw(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let agents = state.agents_with_targets();
    if agents.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "nothing found on this machine yet",
                Style::new().fg(palette.dim),
            )),
            area,
        );
        return;
    }

    let grid_height = (CARD_HEIGHT * VISIBLE_ROWS).min(area.height);
    let rows = Layout::new(
        Direction::Vertical,
        [Constraint::Length(grid_height), Constraint::Min(0)],
    )
    .split(area);

    draw_grid(frame, rows[0], state, &agents, palette, truecolor, hit);
    if rows.len() > 1 && rows[1].height > 0 {
        draw_detail_strip(frame, rows[1], state, &agents, palette, hit);
    }
}

/// The visible-row window's top offset for a given selected card, derived (not stored) — see this
/// module's doc comment for why, and [`super::agent_split::draw_sidebar`] for the identical
/// formula shape at per-agent (not per-row) granularity: pin the selected row to the window's
/// trailing edge once it scrolls past the last visible row, otherwise leave the window at the top.
/// Extracted to a pure function so the >2-row scroll math is unit-testable without a live
/// `>8-agent` fixture (this ticket's own text flags a real one may not exist on the dev machine
/// verifying it) or a `TestBackend` snapshot (out of scope per this ticket, deferred to the map's
/// "Testing strategy" fog).
fn visible_row_offset(card_index: usize, total_rows: usize, visible_rows: usize) -> usize {
    if total_rows <= visible_rows {
        return 0;
    }
    let max_scroll = total_rows - visible_rows;
    let sel_row = card_index / 4;
    sel_row.saturating_sub(visible_rows - 1).min(max_scroll)
}

fn draw_grid(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    agents: &[AgentId],
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    if area.width < 8 || area.height == 0 {
        return;
    }
    // `floor((w-2)/4)`, per `design/README.md` — matches `Aikill.dc.html`'s `drawCards()` exactly.
    let cw = ((area.width.saturating_sub(2)) / 4).max(1);
    let total = agents.len();
    let visible_rows = VISIBLE_ROWS as usize;
    let total_rows = total.div_ceil(4).max(1);
    let max_scroll = total_rows.saturating_sub(visible_rows);

    let offset = visible_row_offset(state.selection.card_index, total_rows, visible_rows);

    let first_idx = offset * 4;
    let last_idx = (first_idx + visible_rows * 4).min(total);
    let now = SystemTime::now();

    for (i, &agent) in agents.iter().enumerate().take(last_idx).skip(first_idx) {
        let col = i % 4;
        let row = i / 4 - offset;
        let x = area.x + col as u16 * cw;
        let y = area.y + row as u16 * CARD_HEIGHT;
        if x >= area.x + area.width || y >= area.y + area.height {
            continue;
        }
        let card_area = Rect {
            x,
            y,
            width: cw.saturating_sub(1).min(area.x + area.width - x),
            height: CARD_HEIGHT.saturating_sub(1).min(area.y + area.height - y),
        };
        draw_card(frame, card_area, state, agent, i, palette, truecolor, now);
        hit.register(card_area, HitAction::SelectCardIndex(i));
    }

    if total_rows > visible_rows {
        draw_scrollbar(
            frame,
            area,
            offset,
            max_scroll,
            total_rows,
            visible_rows,
            palette,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_card(
    frame: &mut Frame,
    card_area: Rect,
    state: &AppState,
    agent: AgentId,
    index: usize,
    palette: &Palette,
    truecolor: bool,
    now: SystemTime,
) {
    if card_area.width < 4 || card_area.height < 4 {
        return;
    }
    let selected = index == state.selection.card_index;
    let block = Block::bordered().border_style(Style::new().fg(if selected {
        palette.accent
    } else {
        palette.border
    }));
    let inner = block.inner(card_area);
    frame.render_widget(block, card_area);
    if selected {
        frame.render_widget(Block::new().style(Style::new().bg(palette.panel)), inner);
    }
    if inner.height == 0 {
        return;
    }
    let bg = if selected { palette.panel } else { palette.bg };

    let items = state.targets_for_agent(agent);
    let size: u64 = items.iter().map(|t| t.size_bytes).sum();
    let marked_bytes: u64 = items
        .iter()
        .filter(|t| state.marked.contains(&t.id))
        .map(|t| t.size_bytes)
        .sum();
    let marked_count = items
        .iter()
        .filter(|t| state.marked.contains(&t.id))
        .count();
    let newest = items.iter().map(|t| t.last_used).max().unwrap_or(now);

    let content_x = inner.x + 1;
    let content_width = (inner.width as usize).saturating_sub(2).max(1);
    let line = |frame: &mut Frame, offset: u16, text: ratatui::text::Line| {
        if offset >= inner.height {
            return;
        }
        frame.render_widget(
            Paragraph::new(text).style(Style::new().bg(bg)),
            Rect {
                x: content_x,
                y: inner.y + offset,
                width: inner.width.saturating_sub(1),
                height: 1,
            },
        );
    };

    let (chip_fg, chip_bg) = theme::agent_chip(agent, state.config.ui.theme, truecolor);
    line(
        frame,
        0,
        Span::styled(
            format!(" {} ", agent.as_str()),
            Style::new()
                .fg(chip_fg)
                .bg(chip_bg)
                .add_modifier(Modifier::BOLD),
        )
        .into(),
    );

    let name_style = if selected {
        Style::new().fg(palette.sel_fg).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(palette.fg).add_modifier(Modifier::BOLD)
    };
    line(
        frame,
        2,
        Span::styled(
            clip(theme::agent_display_name(agent), content_width),
            name_style,
        )
        .into(),
    );

    let size_text = crate::format_bytes(size);
    let mut size_row = RowBuilder::new();
    size_row.push(
        size_text,
        Style::new().fg(chip_fg).add_modifier(Modifier::BOLD),
    );
    size_row.push(
        format!(" · {} paths", items.len()),
        Style::new().fg(palette.dim),
    );
    line(frame, 4, size_row.line());

    let bar_width = content_width;
    let ratio = marked_bytes as f64 / (size.max(1) as f64);
    let filled = ((ratio * bar_width as f64).round() as usize).min(bar_width);
    let bar_color = if marked_count > 0 {
        palette.bad
    } else {
        palette.border
    };
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_width - filled));
    line(
        frame,
        5,
        Span::styled(bar, Style::new().fg(bar_color)).into(),
    );

    line(
        frame,
        6,
        Span::styled(
            format!("last used {} ago", crate::format_age(newest, now)),
            Style::new().fg(palette.dim),
        )
        .into(),
    );

    let (marked_text, marked_style) = if marked_count > 0 {
        (
            format!("⌫ {marked_count} marked"),
            Style::new().fg(palette.bad).add_modifier(Modifier::BOLD),
        )
    } else {
        ("nothing marked".to_string(), Style::new().fg(palette.faint))
    };
    line(frame, 7, Span::styled(marked_text, marked_style).into());
}

fn draw_scrollbar(
    frame: &mut Frame,
    area: Rect,
    offset: usize,
    max_scroll: usize,
    total_rows: usize,
    visible_rows: usize,
    palette: &Palette,
) {
    if area.width == 0 || area.height < 3 {
        return;
    }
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

    let thumb_h = ((track_h as f64 * visible_rows as f64 / total_rows as f64).round() as u16)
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

fn clip(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let head: String = chars[..max.saturating_sub(1)].iter().collect();
    format!("{head}…")
}

fn draw_detail_strip(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    agents: &[AgentId],
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let Some(&agent) = agents.get(state.selection.card_index) else {
        return;
    };
    let items = state.targets_for_agent(agent);

    let title = format!(" {} · what aikill found ", theme::agent_display_name(agent));
    let block = Block::bordered()
        .title(Span::styled(
            title,
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 2 {
        return;
    }
    let inner = Rect {
        y: inner.y + 1,
        height: inner.height - 1,
        ..inner
    };

    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "nothing found for this agent on this machine",
                Style::new().fg(palette.dim),
            )),
            Rect {
                x: inner.x,
                y: inner.y,
                width: inner.width,
                height: 1,
            },
        );
        return;
    }

    // Reserve the bottom row for the action-hint line (mirrors Agent split's Detail block).
    let list_height = inner.height.saturating_sub(1);
    let now = SystemTime::now();
    let count = (list_height as usize).min(items.len());
    for (i, target) in items.iter().take(count).enumerate() {
        let row_area = Rect {
            x: inner.x,
            y: inner.y + i as u16,
            width: inner.width,
            height: 1,
        };
        let selected = i == state.selection.list_index;
        let marked = state.marked.contains(&target.id);

        let age = crate::format_age(target.last_used, now);
        let size = crate::format_bytes(target.size_bytes);
        let risk_glyph = theme::risk_glyph(target.risk);
        let cluster = format!("{age}  {size} {risk_glyph}");
        let cluster_col = (inner.width as usize).saturating_sub(cluster.chars().count());
        // Note gets ~30% of the row, ending 2 cells short of the right-aligned cluster; the path
        // gets whatever's left after the checkbox/glyph prefix. A responsive re-derivation of the
        // mock's fixed columns (path at x+9 clipped to 46, note at a fixed x=58) — later view
        // tickets have consistently used `Layout`/proportional budgets instead of the mock's
        // 132-column-fixed offsets, and this view is no exception.
        let note_col = ((inner.width as usize) * 55 / 100).min(cluster_col.saturating_sub(2));
        let path_budget = note_col.saturating_sub(9).saturating_sub(2).max(4);
        let note_budget = cluster_col.saturating_sub(note_col).saturating_sub(2);

        let mut row = RowBuilder::new();
        if selected {
            row.pad_to(1);
            row.push("▌", Style::new().fg(palette.accent));
        }
        row.pad_to(3);
        let checkbox_style = if marked {
            Style::new().fg(palette.bad).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.faint)
        };
        row.push(if marked { "[✓]" } else { "[ ]" }, checkbox_style);
        row.pad_to(7);
        row.push(
            theme::kind_glyph(target.kind).to_string(),
            Style::new().fg(palette.dim),
        );
        row.pad_to(9);
        let path_style = if marked {
            Style::new().fg(palette.bad)
        } else if selected {
            Style::new().fg(palette.sel_fg).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.fg)
        };
        row.push(
            clip(&target.path.display().to_string(), path_budget),
            path_style,
        );

        if note_budget > 2 {
            row.pad_to(note_col);
            row.push(
                clip(&target.note, note_budget),
                Style::new().fg(palette.dim),
            );
        }

        row.pad_to(cluster_col);
        let age_style = if target
            .last_used
            .elapsed()
            .map(|d| d.as_secs() / 86_400 > 60)
            .unwrap_or(false)
        {
            Style::new().fg(palette.warn)
        } else {
            Style::new().fg(palette.dim)
        };
        row.push(age, age_style);
        row.push("  ", Style::new());
        row.push(
            size,
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        );
        row.push(" ", Style::new());
        row.push(
            risk_glyph.to_string(),
            Style::new().fg(palette.risk_color(target.risk)),
        );

        let row_bg = if selected { palette.sel } else { palette.bg };
        frame.render_widget(
            Paragraph::new(row.line()).style(Style::new().bg(row_bg)),
            row_area,
        );
        hit.register(row_area, HitAction::SelectListIndex(i));
    }

    let hint_y = inner.y + inner.height.saturating_sub(1);
    draw_action_hints(frame, inner, hint_y, palette, hit);
}

/// `[←→] agent   [↑↓] path   [space] mark`, faint, mirroring `Aikill.dc.html`'s literal content
/// for this line (which also draws `[x] mark all safe in this agent` — omitted here since there's
/// no `x` global key and no per-agent "mark all safe" feature in `AppState`; same
/// decorative-hint-has-no-backing-feature precedent as Scanner's `[b]` and Agent split's `[o]`/
/// `[i]`, not silently dropped). `[←→]`/`[↑↓]` describe existing global navigation, not a click
/// target, so only `[space] mark` is registered.
fn draw_action_hints(
    frame: &mut Frame,
    inner: Rect,
    y: u16,
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let segments = [
        ("[←→] agent", None),
        ("   ", None),
        ("[↑↓] path", None),
        ("   ", None),
        ("[space] mark", Some(HitAction::ToggleMarkSelected)),
    ];
    let mut col = inner.x + 3;
    for (text, action) in segments {
        let width = text.chars().count() as u16;
        if col + width > inner.x + inner.width {
            break;
        }
        let seg_area = Rect {
            x: col,
            y,
            width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(text, Style::new().fg(palette.faint))),
            seg_area,
        );
        if let Some(action) = action {
            hit.register(seg_area, action);
        }
        col += width;
    }
}

#[cfg(test)]
mod tests {
    use super::visible_row_offset;

    #[test]
    fn offset_stays_zero_when_everything_fits() {
        // 6 agents (this dev machine's real count per ticket 39) = 2 rows, no overflow.
        assert_eq!(visible_row_offset(0, 2, 2), 0);
        assert_eq!(visible_row_offset(5, 2, 2), 0);
    }

    #[test]
    fn offset_stays_zero_while_selection_is_within_the_first_window() {
        // 20 agents = 5 rows; selecting anything in rows 0-1 needs no scroll.
        assert_eq!(visible_row_offset(0, 5, 2), 0);
        assert_eq!(visible_row_offset(7, 5, 2), 0); // row 1 (index 7 / 4 = 1)
    }

    #[test]
    fn offset_pins_selection_to_the_windows_trailing_edge() {
        // 20 agents = 5 rows (0..=4), visible_rows=2, max_scroll=3.
        assert_eq!(visible_row_offset(8, 5, 2), 1); // row 2 -> offset 1 (shows rows 1-2)
        assert_eq!(visible_row_offset(12, 5, 2), 2); // row 3 -> offset 2 (shows rows 2-3)
        assert_eq!(visible_row_offset(16, 5, 2), 3); // row 4 (last) -> offset clamped to max_scroll
    }

    #[test]
    fn offset_never_exceeds_max_scroll() {
        // Even a card_index past the real range can't push the window past the last row.
        assert_eq!(visible_row_offset(999, 5, 2), 3);
    }
}

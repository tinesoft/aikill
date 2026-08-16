//! Agent split (view 2), per `design/README.md`'s "2. Agent split" section, against the
//! chrome/modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
//! screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md) established —
//! the second of the four remaining views, and the first to use `AppState`'s other selection
//! family (`agent_index`/`move_agent_selection`), which [Triage](../../../.scratch/aikill/issues/42-ratatui-triage.md)
//! also shares.
//!
//! Unlike Scanner/Path tree, this view's per-agent list is deliberately
//! [`crate::app::AppState::targets_for_agent`] — the same unsorted, unfiltered set
//! `move_selection`/`toggle_mark_selected` already navigate for this view — not
//! `visible_targets()` filtered by agent. The sidebar lists every known agent (not found-only,
//! per the design doc's explicit contrast with Triage), so it can't be driven off `targets`
//! alone either.

use aikill_core::{AgentId, Risk, Target};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use super::hittest::{HitAction, HitRegistry};
use super::RowBuilder;
use crate::app::AppState;
use crate::theme::{self, Palette};

/// Sort/filter (`s`/`S`/`/`) are omitted: this view's per-agent list is
/// `AppState::targets_for_agent`, which — like Path tree's tree order omitting `s`/`S` for the
/// same reason — doesn't respond to either, so hinting them here would be misleading. A
/// documented judgment call, not an oversight.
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
    let cols = Layout::new(
        Direction::Horizontal,
        [
            Constraint::Length(34),
            Constraint::Length(1),
            Constraint::Min(0),
        ],
    )
    .split(area);

    draw_sidebar(frame, cols[0], state, palette, truecolor, hit);

    let agent = AppState::all_agent_ids()
        .get(state.selection.agent_index)
        .copied();
    let items = agent
        .map(|a| state.targets_for_agent(a))
        .unwrap_or_default();

    let right_rows = Layout::new(
        Direction::Vertical,
        [Constraint::Percentage(56), Constraint::Min(0)],
    )
    .split(cols[2]);

    draw_item_list(frame, right_rows[0], state, agent, &items, palette, hit);
    draw_detail(frame, right_rows[1], state, &items, palette, hit);
}

fn draw_sidebar(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let block = Block::bordered()
        .title(Span::styled(" Agents ", Style::new().fg(palette.fg)))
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

    let agents = AppState::all_agent_ids();
    let summaries: Vec<(AgentId, usize, u64)> = agents
        .iter()
        .map(|&a| {
            let targets = state.targets_for_agent(a);
            let size: u64 = targets.iter().map(|t| t.size_bytes).sum();
            (a, targets.len(), size)
        })
        .collect();
    let max_size = summaries
        .iter()
        .map(|(_, _, s)| *s)
        .max()
        .unwrap_or(1)
        .max(1);

    // 2 rows per agent. `Aikill.dc.html`'s `sidebarMaxVisible()` hard-caps keyboard navigation at
    // whatever fits (agents past the visible window are simply unreachable by `←`/`→`) — a fixed-
    // grid mock simplification that doesn't hold up in a real, terminal-size-agnostic `AppState`:
    // `move_agent_selection` (added by ticket 38, well before this one) already cycles the full
    // `all_agent_ids()` range with no notion of "visible", and giving it one would mean threading
    // terminal dimensions into the state layer for a UI-only concern. Scrolling the *window*
    // instead — so the current `agent_index` is always inside whatever's rendered — satisfies the
    // design doc's "navigation is bounded to the same visible set" without that: every agent
    // stays reachable, and the invariant (selection ⊆ visible) still holds by construction. A
    // deliberate divergence from the mock's literal behavior, flagged here rather than silently
    // taken. Offset math is `super::scroll::window_offset` (same pin-to-trailing-edge shape
    // Triage/Scanner/Path tree use), just at per-agent granularity; the mouse-interactive
    // scrollbar column (`super::scroll::draw_scrollbar`) replaced the old "+N more" text hint,
    // reclaiming the row it used to reserve — one column instead, matching every other block.
    let total = summaries.len();
    let capacity = ((inner.height / 2) as usize).max(1);
    let scrolls = total > capacity;
    let row_width = if scrolls {
        inner.width.saturating_sub(1)
    } else {
        inner.width
    };
    let sel = state.selection.agent_index.min(total.saturating_sub(1));
    let offset = super::scroll::window_offset(sel, total, capacity);

    for (i, (agent, count, size)) in summaries.iter().enumerate().skip(offset).take(capacity) {
        let y = inner.y + ((i - offset) as u16) * 2;
        let row_area = Rect {
            x: inner.x,
            y,
            width: row_width,
            height: 2,
        };
        let selected = i == state.selection.agent_index;
        let bg = if selected { palette.sel } else { palette.bg };
        frame.render_widget(Block::new().style(Style::new().bg(bg)), row_area);

        let mut line1 = RowBuilder::new();
        if selected {
            line1.pad_to(1);
            line1.push("▌", Style::new().fg(palette.accent));
        }
        line1.pad_to(3);
        let (chip_fg, chip_bg) = theme::agent_chip(*agent, state.config.ui.theme, truecolor);
        line1.push(
            format!(" {} ", agent.as_str()),
            Style::new()
                .fg(chip_fg)
                .bg(chip_bg)
                .add_modifier(Modifier::BOLD),
        );
        let count_text = format!("{count} paths");
        let name_col = line1.width() + 1;
        let name_style = if selected {
            Style::new().fg(palette.sel_fg).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.fg)
        };
        let name_budget = (row_width as usize)
            .saturating_sub(name_col)
            .saturating_sub(count_text.chars().count() + 1);
        line1.pad_to(name_col);
        line1.push(
            clip(theme::agent_display_name(*agent), name_budget.max(1)),
            name_style,
        );
        let count_col = (row_width as usize).saturating_sub(count_text.chars().count());
        line1.pad_to(count_col);
        line1.push(count_text, Style::new().fg(palette.faint));
        frame.render_widget(
            Paragraph::new(line1.line()).style(Style::new().bg(bg)),
            Rect {
                x: inner.x,
                y,
                width: row_width,
                height: 1,
            },
        );

        let mut line2 = RowBuilder::new();
        if selected {
            line2.pad_to(1);
            line2.push("▌", Style::new().fg(palette.accent));
        }
        line2.pad_to(3);
        let bar_width = 14usize;
        let ratio = *size as f64 / max_size as f64;
        let filled = ((ratio * bar_width as f64).round() as usize).min(bar_width);
        line2.push("█".repeat(filled), Style::new().fg(palette.accent));
        line2.push(
            "░".repeat(bar_width - filled),
            Style::new().fg(palette.border),
        );
        let size_text = crate::format_bytes(*size);
        let size_col = (row_width as usize).saturating_sub(size_text.chars().count());
        line2.pad_to(size_col);
        line2.push(
            size_text,
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        );
        frame.render_widget(
            Paragraph::new(line2.line()).style(Style::new().bg(bg)),
            Rect {
                x: inner.x,
                y: y + 1,
                width: row_width,
                height: 1,
            },
        );

        hit.register(row_area, HitAction::SelectAgentIndex(i));
    }

    if scrolls {
        super::scroll::draw_scrollbar(frame, inner, offset, total, capacity, palette);
        register_sidebar_hits(hit, inner, total, capacity);
    }
}

/// Registers the sidebar scrollbar's arrow/track hit regions, matching the glyphs
/// [`super::scroll::draw_scrollbar`] draws over the same `area` — a no-op via
/// [`super::scroll::hit_regions`] when every agent already fits. Not [`super::scroll::register_hits`]:
/// that drives `list_index`, but the sidebar windows by agent against `agent_index` instead. Unlike
/// [`super::triage::register_grid_hits`], no `row_width` grouping is needed — one agent per
/// sidebar row, so a bare [`super::scroll::ScrollTrack`] resolves a row straight to an
/// `agent_index`.
fn register_sidebar_hits(hit: &mut HitRegistry, area: Rect, total: usize, capacity: usize) {
    let Some((up, down, track)) = super::scroll::hit_regions(area, total, capacity) else {
        return;
    };
    hit.register(up, HitAction::NudgeAgentIndex(-1));
    hit.register(down, HitAction::NudgeAgentIndex(1));
    hit.register(
        track,
        HitAction::ScrubAgentIndex(super::scroll::ScrollTrack { track, total }),
    );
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

fn draw_item_list(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    agent: Option<AgentId>,
    items: &[&Target],
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let title = match agent {
        Some(a) => format!(" {} · {} paths ", theme::agent_display_name(a), items.len()),
        None => " (no agent) ".to_string(),
    };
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

    let now = std::time::SystemTime::now();
    let total = items.len();
    let capacity = inner.height as usize;
    let offset = super::scroll::window_offset(state.selection.list_index, total, capacity);
    let scrolls = total > capacity;
    let row_width = if scrolls {
        inner.width.saturating_sub(1)
    } else {
        inner.width
    };
    let count = capacity.min(total.saturating_sub(offset));

    for (row_i, target) in items.iter().skip(offset).take(count).enumerate() {
        let i = offset + row_i;
        let row_area = Rect {
            x: inner.x,
            y: inner.y + row_i as u16,
            width: row_width,
            height: 1,
        };
        let selected = i == state.selection.list_index;
        let marked = state.marked.contains(&target.id);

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

        let age = crate::format_age(target.last_used, now);
        let size = crate::format_bytes(target.size_bytes);
        let risk_glyph = theme::risk_glyph(target.risk);
        let cluster = format!("{age}  {size} {risk_glyph}");
        let path_budget = (row_width as usize)
            .saturating_sub(9)
            .saturating_sub(cluster.chars().count() + 2);
        let path_style = if marked {
            Style::new().fg(palette.bad)
        } else if selected {
            Style::new().fg(palette.sel_fg).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.fg)
        };
        row.push(
            clip(&target.path.display().to_string(), path_budget.max(4)),
            path_style,
        );

        let cluster_col = (row_width as usize).saturating_sub(cluster.chars().count());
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

        let bg = if selected { palette.sel } else { palette.bg };
        frame.render_widget(
            Paragraph::new(row.line()).style(Style::new().bg(bg)),
            row_area,
        );
        hit.register(row_area, HitAction::SelectListIndex(i));
    }

    if scrolls {
        super::scroll::draw_scrollbar(frame, inner, offset, total, capacity, palette);
        super::scroll::register_hits(hit, inner, total, capacity);
    }
}

fn draw_detail(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    items: &[&Target],
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let block = Block::bordered()
        .title(Span::styled(" Detail ", Style::new().fg(palette.fg)))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let Some(target) = items.get(state.selection.list_index) else {
        return;
    };
    if inner.height < 2 {
        return;
    }
    let inner = Rect {
        y: inner.y + 1,
        height: inner.height - 1,
        ..inner
    };

    let mut y = inner.y;
    frame.render_widget(
        Paragraph::new(Span::styled(
            target.path.display().to_string(),
            Style::new().fg(palette.info).add_modifier(Modifier::BOLD),
        )),
        Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        },
    );
    y += 2;

    let verdict_label = match target.risk {
        Risk::Safe => "safe to delete",
        Risk::Review => "review — contains history",
        Risk::Keep => "keep — active config",
    };
    let rows: [(&str, String, bool); 4] = [
        (
            "kind",
            format!(
                "{} {}",
                theme::kind_glyph(target.kind),
                theme::kind_name(target.kind)
            ),
            false,
        ),
        (
            "size",
            format!(
                "{}  ·  {} files",
                crate::format_bytes(target.size_bytes),
                target.file_count
            ),
            false,
        ),
        (
            "last used",
            format!(
                "{} ago",
                crate::format_age(target.last_used, std::time::SystemTime::now())
            ),
            false,
        ),
        ("verdict", verdict_label.to_string(), true),
    ];
    for (label, value, is_verdict) in rows {
        if y >= inner.y + inner.height {
            break;
        }
        let mut row = RowBuilder::new();
        row.pad_to(3);
        row.push(label, Style::new().fg(palette.dim));
        row.pad_to(16);
        let value_style = if is_verdict {
            Style::new()
                .fg(palette.risk_color(target.risk))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.fg)
        };
        row.push(value, value_style);
        frame.render_widget(
            Paragraph::new(row.line()),
            Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 1,
            },
        );
        y += 1;
    }
    y += 1;

    if y < inner.y + inner.height {
        let note_area = Rect {
            x: inner.x + 3,
            y,
            width: inner.width.saturating_sub(6),
            height: (inner.y + inner.height).saturating_sub(y),
        };
        // Reserve the bottom line for the action-hint row rather than letting a long note run
        // into it — matches the design doc's fixed bottom action line, not a scrolling note.
        let note_area = Rect {
            height: note_area.height.saturating_sub(1),
            ..note_area
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                target.note.clone(),
                Style::new().fg(palette.dim),
            ))
            .wrap(Wrap { trim: true }),
            note_area,
        );
    }

    let hint_y = inner.y + inner.height.saturating_sub(1);
    if inner.height > 0 {
        draw_action_hints(frame, inner, hint_y, palette, hit);
    }
}

/// `[space] mark   [d] delete   [o] reveal in $EDITOR   [i] ignore rule`, all `faint` per
/// `design/README.md` (no per-key accent styling here, unlike Path tree's bulk actions — this
/// line's color is explicit in the spec). Only the first two map to a real `AppState` action
/// (`space`/`d` are real global keys); `[o]`/`[i]` have no feature behind them yet, same
/// decorative-hint precedent as Scanner's `[b]` tar-backup hint and Path tree's `[k]` before it
/// was wired — rendered, not registered as clickable.
fn draw_action_hints(
    frame: &mut Frame,
    inner: Rect,
    y: u16,
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let segments = [
        ("[space] mark", Some(HitAction::ToggleMarkSelected)),
        ("   ", None),
        ("[d] delete", Some(HitAction::OpenDeleteConfirm)),
        ("   ", None),
        ("[o] reveal in $EDITOR", None),
        ("   ", None),
        ("[i] ignore rule", None),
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

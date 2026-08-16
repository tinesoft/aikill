//! Overview (view 4), per `design/README.md`'s "4. Overview (dashboard)" section, against the
//! chrome/modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
//! screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md) established. Last
//! of the four remaining views — deliberately built last since it's purely presentational:
//! `AppState::move_selection`'s `View::Overview` arm is already a documented no-op, and this
//! ticket's own text confirms there's no new selection/marking/navigation to add. Every row this
//! module renders absorbs whatever conventions solidified across
//! [Scanner](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md),
//! [Path tree](../../../.scratch/aikill/issues/40-ratatui-path-tree.md),
//! [Agent split](../../../.scratch/aikill/issues/41-ratatui-agent-split.md), and
//! [Triage](../../../.scratch/aikill/issues/42-ratatui-triage.md) rather than invent new ones.
//!
//! No new `AppState` field was added for the `By agent` list's overflow: unlike Triage's card grid
//! (which is genuinely navigable via `card_index`, so its overflow needed a *derived* scroll
//! offset to keep the selection visible), this list has nothing to select at all — it just shows
//! however many agents fit, sorted by size, plus a `+ N more` summary line. There is nothing to
//! scroll *to*, so there is nothing to persist.

use std::time::SystemTime;

use aikill_core::{AgentId, Risk, Target};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use super::hittest::{HitAction, HitRegistry};
use super::RowBuilder;
use crate::app::AppState;
use crate::theme::{self, Palette};

/// Every key here is already global (handled unconditionally in `AppState::handle_key_no_modal`
/// regardless of view) — this view adds nothing of its own, per the ticket's explicit "no
/// selection, no marking, no navigation beyond the shared view-switch/quit/help keys" framing.
pub fn key_hints(_state: &AppState) -> Vec<(String, String)> {
    vec![
        ("1-5".into(), "layout".into()),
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
            Constraint::Percentage(52),
            Constraint::Length(1),
            Constraint::Min(0),
        ],
    )
    .split(area);

    let left = Layout::new(
        Direction::Vertical,
        [Constraint::Length(11), Constraint::Min(0)],
    )
    .split(cols[0]);
    draw_hero(frame, left[0], state, palette);
    if left.len() > 1 && left[1].height > 0 {
        draw_by_agent(frame, left[1], state, palette, truecolor, hit);
    }

    let right = Layout::new(
        Direction::Vertical,
        [Constraint::Length(17), Constraint::Min(0)],
    )
    .split(cols[2]);
    draw_biggest_wins(frame, right[0], state, palette);
    if right.len() > 1 && right[1].height > 0 {
        draw_staleness(frame, right[1], state, palette);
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

fn draw_hero(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let block = Block::bordered()
        .title(Span::styled(
            " Reclaimable ",
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::new().fg(palette.accent));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 {
        return;
    }

    let content_x = inner.x + 2;
    let content_width = (inner.width as usize).saturating_sub(4).max(1);
    let render = |frame: &mut Frame, offset: u16, spans: ratatui::text::Line| {
        if offset >= inner.height {
            return;
        }
        frame.render_widget(
            Paragraph::new(spans),
            Rect {
                x: content_x,
                y: inner.y + offset,
                width: inner.width.saturating_sub(2),
                height: 1,
            },
        );
    };

    let total: u64 = state.targets.iter().map(|t| t.size_bytes).sum();
    let marked_bytes: u64 = state
        .targets
        .iter()
        .filter(|t| state.marked.contains(&t.id))
        .map(|t| t.size_bytes)
        .sum();
    let found_agents = state.agents_with_targets().len();

    render(
        frame,
        1,
        Span::styled("marked for deletion", Style::new().fg(palette.dim)).into(),
    );

    let mut totals = RowBuilder::new();
    let big = crate::format_bytes(marked_bytes);
    totals.push(
        big,
        Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
    );
    let agent_word = if found_agents == 1 { "agent" } else { "agents" };
    totals.push(
        format!(
            " of {} found across {found_agents} {agent_word}",
            crate::format_bytes(total)
        ),
        Style::new().fg(palette.dim),
    );
    render(frame, 3, totals.line());

    let bar_width = content_width;
    let ratio = marked_bytes as f64 / (total.max(1) as f64);
    let filled = ((ratio * bar_width as f64).round() as usize).min(bar_width);
    let mut bar = RowBuilder::new();
    bar.push("█".repeat(filled), Style::new().fg(palette.accent));
    bar.push(
        "░".repeat(bar_width - filled),
        Style::new().fg(palette.border),
    );
    render(frame, 5, bar.line());

    let marked_targets: Vec<&Target> = state
        .targets
        .iter()
        .filter(|t| state.marked.contains(&t.id))
        .collect();
    let safe = marked_targets
        .iter()
        .filter(|t| t.risk == Risk::Safe)
        .count();
    let review = marked_targets
        .iter()
        .filter(|t| t.risk == Risk::Review)
        .count();
    let keep = marked_targets
        .iter()
        .filter(|t| t.risk == Risk::Keep)
        .count();
    let mut breakdown = RowBuilder::new();
    breakdown.push(
        format!("⌫ {} paths", marked_targets.len()),
        Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
    );
    breakdown.push(
        format!("   · ● {safe} safe  ◐ {review} review  ★ {keep} protected"),
        Style::new().fg(palette.dim),
    );
    render(frame, 7, breakdown.line());
}

fn draw_by_agent(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let block = Block::bordered()
        .title(Span::styled(" By agent ", Style::new().fg(palette.fg)))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 4 {
        return;
    }
    let inner = Rect {
        y: inner.y + 1,
        height: inner.height - 1,
        ..inner
    };

    let now = SystemTime::now();
    // Found-only, like Triage's card grid — not `AppState::all_agent_ids()`'s full 20, per
    // `AgentSplit`'s pattern. This is a deliberate deviation from `Aikill.dc.html`'s literal
    // `drawOverview()`, which reuses the same `byAgent()` helper `drawSplit()` (Agent split) uses
    // and therefore lists every agent regardless of whether anything was found — invisible in the
    // original 8-agent demo fixture (all 8 had items), but with 20 possible agents this dashboard
    // would otherwise fill most of its rows with "0 paths · 0 B" noise for whichever agents
    // aren't installed on this machine. A read-only summary has no reason to list what it found
    // nothing for, unlike Agent split's sidebar (a *scoping* list, explicitly documented as
    // intentionally not found-only). Ported back into `design/README.md` and `Aikill.dc.html` per
    // the map's Notes, rather than left as a silent Rust-only deviation.
    let mut agents: Vec<(AgentId, usize, u64, SystemTime)> = state
        .agents_with_targets()
        .into_iter()
        .map(|agent| {
            let items = state.targets_for_agent(agent);
            let size: u64 = items.iter().map(|t| t.size_bytes).sum();
            let oldest = items.iter().map(|t| t.last_used).min().unwrap_or(now);
            (agent, items.len(), size, oldest)
        })
        .collect();
    agents.sort_by_key(|a| std::cmp::Reverse(a.2));

    let max_size = agents.iter().map(|a| a.2).max().unwrap_or(1).max(1);
    let fit_n = ((inner.height / 3) as usize).min(agents.len());
    let (visible, rest) = agents.split_at(fit_n);

    let mut y = inner.y;
    for &(agent, n, size, oldest) in visible {
        if y + 1 >= inner.y + inner.height {
            break;
        }
        let row_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 2,
        };

        let (chip_fg, chip_bg) = theme::agent_chip(agent, state.config.ui.theme, truecolor);
        let meta = format!("{n} paths · {} idle", crate::format_age(oldest, now));
        let size_text = crate::format_bytes(size);
        let right_width = meta.chars().count() + 2 + size_text.chars().count();

        let mut line1 = RowBuilder::new();
        line1.pad_to(1);
        line1.push(
            format!(" {} ", agent.as_str()),
            Style::new()
                .fg(chip_fg)
                .bg(chip_bg)
                .add_modifier(Modifier::BOLD),
        );
        let name_col = line1.width() + 1;
        let name_budget = (inner.width as usize)
            .saturating_sub(name_col)
            .saturating_sub(right_width + 2);
        line1.pad_to(name_col);
        line1.push(
            clip(theme::agent_display_name(agent), name_budget.max(1)),
            Style::new().fg(palette.fg),
        );
        let right_col = (inner.width as usize).saturating_sub(right_width);
        line1.pad_to(right_col);
        line1.push(meta, Style::new().fg(palette.dim));
        line1.push("  ", Style::new());
        line1.push(
            size_text,
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        );
        frame.render_widget(
            Paragraph::new(line1.line()),
            Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 1,
            },
        );

        let bar_width = (inner.width as usize).saturating_sub(2);
        let ratio = size as f64 / max_size as f64;
        let filled = ((ratio * bar_width as f64).round() as usize)
            .max(if size > 0 { 1 } else { 0 })
            .min(bar_width);
        let mut bar = RowBuilder::new();
        bar.pad_to(1);
        bar.push("█".repeat(filled), Style::new().fg(chip_fg));
        bar.push(
            "░".repeat(bar_width - filled),
            Style::new().fg(palette.border),
        );
        frame.render_widget(
            Paragraph::new(bar.line()),
            Rect {
                x: inner.x,
                y: y + 1,
                width: inner.width,
                height: 1,
            },
        );

        hit.register(row_area, HitAction::StatusBarNoop);
        y += 3;
    }

    if !rest.is_empty() && y < inner.y + inner.height {
        let rest_size: u64 = rest.iter().map(|a| a.2).sum();
        let row_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        let mut row = RowBuilder::new();
        row.pad_to(1);
        row.push(
            format!(
                "+ {} more · {}   [↓] scroll",
                rest.len(),
                crate::format_bytes(rest_size)
            ),
            Style::new().fg(palette.faint),
        );
        frame.render_widget(Paragraph::new(row.line()), row_area);
        hit.register(row_area, HitAction::StatusBarNoop);
    }
}

fn draw_biggest_wins(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let block = Block::bordered()
        .title(Span::styled(" Biggest wins ", Style::new().fg(palette.fg)))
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

    let mut sorted: Vec<&Target> = state.targets.iter().collect();
    sorted.sort_by_key(|t| std::cmp::Reverse(t.size_bytes));
    let top = &sorted[..sorted.len().min(7)];

    let mut y = inner.y;
    for (i, target) in top.iter().enumerate() {
        if y >= inner.y + inner.height {
            break;
        }
        let marked = state.marked.contains(&target.id);
        let size_text = crate::format_bytes(target.size_bytes);
        let path_budget = (inner.width as usize)
            .saturating_sub(5)
            .saturating_sub(size_text.chars().count() + 2);

        let mut row = RowBuilder::new();
        row.pad_to(1);
        row.push(format!("{:>2}.", i + 1), Style::new().fg(palette.faint));
        row.pad_to(5);
        let path_style = if marked {
            Style::new().fg(palette.bad)
        } else {
            Style::new().fg(palette.fg)
        };
        row.push(
            clip(&target.path.display().to_string(), path_budget.max(4)),
            path_style,
        );
        let size_col = (inner.width as usize).saturating_sub(size_text.chars().count() + 1);
        row.pad_to(size_col);
        row.push(
            size_text,
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        );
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

        if y < inner.y + inner.height {
            let mut note_row = RowBuilder::new();
            note_row.pad_to(5);
            note_row.push(
                clip(&target.note, (inner.width as usize).saturating_sub(5)),
                Style::new().fg(palette.dim),
            );
            frame.render_widget(
                Paragraph::new(note_row.line()),
                Rect {
                    x: inner.x,
                    y,
                    width: inner.width,
                    height: 1,
                },
            );
            y += 1;
        }
    }
}

const STALENESS_BUCKETS: [(&str, u64, u64); 5] = [
    ("< 7 days", 0, 7),
    ("7-30 days", 7, 30),
    ("1-3 months", 30, 90),
    ("3-12 months", 90, 365),
    ("over a year", 365, u64::MAX),
];

fn draw_staleness(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let block = Block::bordered()
        .title(Span::styled(" Staleness ", Style::new().fg(palette.fg)))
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

    let now = SystemTime::now();
    let day_of = |t: &Target| {
        now.duration_since(t.last_used)
            .unwrap_or_default()
            .as_secs()
            / 86_400
    };
    let sizes: Vec<u64> = STALENESS_BUCKETS
        .iter()
        .map(|(_, lo, hi)| {
            state
                .targets
                .iter()
                .filter(|t| {
                    let d = day_of(t);
                    d >= *lo && d < *hi
                })
                .map(|t| t.size_bytes)
                .sum()
        })
        .collect();
    let max = sizes.iter().copied().max().unwrap_or(1).max(1);

    let mut y = inner.y;
    // Buckets ≥ 3 months render `warn`, per `design/README.md`'s explicit rule — not
    // `Aikill.dc.html`'s own bucket color check, which keys off one arbitrary item's day count
    // (`its[0]&&its[0].days>=90`) rather than the bucket's own identity. That's a mock quirk, not
    // an intentional design decision; the doc's plain-language rule is the one worth porting.
    for (i, ((label, _, _), size)) in STALENESS_BUCKETS.iter().zip(sizes.iter()).enumerate() {
        if y >= inner.y + inner.height {
            break;
        }
        let size_text = crate::format_bytes(*size);
        let bar_start = 14usize;
        let bar_width = (inner.width as usize)
            .saturating_sub(bar_start)
            .saturating_sub(size_text.chars().count() + 2);
        let filled = ((*size as f64 / max as f64) * bar_width as f64).round() as usize;
        let filled = filled.min(bar_width);
        let color = if i >= 3 { palette.warn } else { palette.accent };

        let mut row = RowBuilder::new();
        row.pad_to(1);
        row.push(format!("{label:<12}"), Style::new().fg(palette.dim));
        row.pad_to(bar_start);
        row.push("█".repeat(filled), Style::new().fg(color));
        row.push(
            "░".repeat(bar_width - filled),
            Style::new().fg(palette.border),
        );
        let size_col = (inner.width as usize).saturating_sub(size_text.chars().count() + 1);
        row.pad_to(size_col);
        row.push(size_text, Style::new().fg(palette.fg));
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

    // `[enter] mark everything older than 3 months` in the mock — deliberately left decorative,
    // not wired: this ticket's own text is explicit that Overview has "no selection, no marking"
    // beyond the shared global keys, so `enter` here has nothing to act on (same
    // decorative-hint-with-no-backing-feature precedent as Scanner's `[b]` and Triage's `[x]`).
    if y + 1 < inner.y + inner.height {
        let hint_y = inner.y + inner.height - 1;
        frame.render_widget(
            Paragraph::new(Span::styled(
                "[enter] mark everything older than 3 months",
                Style::new().fg(palette.faint),
            )),
            Rect {
                x: inner.x + 1,
                y: hint_y,
                width: inner.width.saturating_sub(2),
                height: 1,
            },
        );
    }
}

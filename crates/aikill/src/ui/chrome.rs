//! Chrome shared by views 1-5: header, body-area convention, key-hint row, status bar. Built once
//! here per `design/README.md`'s "Chrome shared by views 1-5" section; later view tickets (40-43)
//! render into the body [`Rect`] this hands them and add their own key hints via
//! [`draw_key_hints`].
//!
//! Degrades via ratatui `Layout` constraints rather than the mock's hard-coded 132x40 cell
//! offsets — the design doc is explicit that exact *cell* geometry matters, not the mock's fixed
//! grid's literal coordinates.

use ratatui::layout::{Alignment, Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::{AppState, View};
use crate::theme::Palette;

/// The four chrome regions plus the body a view renders into.
pub struct Regions {
    pub header: Rect,
    pub body: Rect,
    pub key_hints: Rect,
    pub status: Rect,
}

pub fn split(area: Rect) -> Regions {
    let rows = Layout::new(
        Direction::Vertical,
        [
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ],
    )
    .split(area);
    // design/README.md's Chrome section specs the body as `x=1, y=2, w=130, h=34` against the
    // mock's 132-col frame — a 1-row gap below the header and a 1-col margin each side, not the
    // full-bleed rect a plain `Layout` split would hand back.
    let body = rows[2].inner(Margin {
        horizontal: 1,
        vertical: 0,
    });
    Regions {
        header: rows[0],
        body,
        key_hints: rows[3],
        status: rows[5],
    }
}

fn view_number(view: View) -> u8 {
    match view {
        View::Splash => 0,
        View::Scanner => 1,
        View::AgentSplit => 2,
        View::PathTree => 3,
        View::Overview => 4,
        View::Triage => 5,
    }
}

fn view_name(view: View) -> &'static str {
    match view {
        View::Splash => "Splash",
        View::Scanner => "Scanner",
        View::AgentSplit => "Agent split",
        View::PathTree => "Path tree",
        View::Overview => "Overview",
        View::Triage => "Triage",
    }
}

pub fn draw_header(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    frame.render_widget(Block::new().style(Style::new().bg(palette.header_bg)), area);

    let cols = Layout::new(
        Direction::Horizontal,
        [Constraint::Min(0), Constraint::Length(40)],
    )
    .split(area);

    let home = crate::display_home(state.home());
    let scanned = if state.scan.finished {
        format!(
            "scanned {home} · {:.1}s · {} targets",
            state.scan.elapsed.as_secs_f32(),
            state.targets.len()
        )
    } else {
        format!("scanning {home}…")
    };

    let left = Line::from(vec![
        Span::raw("  "),
        Span::styled("(", Style::new().fg(palette.faint)),
        Span::styled(
            "◎",
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(")", Style::new().fg(palette.faint)),
        Span::raw("  "),
        Span::styled(
            "aikill",
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled("›", Style::new().fg(palette.faint)),
        Span::raw(" "),
        Span::styled("npx aikill@1.0", Style::new().fg(palette.dim)),
        Span::raw("   "),
        Span::styled(scanned, Style::new().fg(palette.faint)),
    ]);
    frame.render_widget(
        Paragraph::new(left).style(Style::new().bg(palette.header_bg).fg(palette.fg)),
        cols[0],
    );

    let theme_glyph = match state.config.ui.theme {
        crate::config::Theme::Dark => "◖ dark",
        crate::config::Theme::Light => "◖ light",
    };
    let right = Line::from(vec![
        Span::styled(
            format!(
                "{}/5  {}   ",
                view_number(state.view),
                view_name(state.view)
            ),
            Style::new().fg(palette.dim),
        ),
        Span::styled(theme_glyph, Style::new().fg(palette.dim)),
        Span::raw("  "),
        Span::styled("◆ ", Style::new().fg(palette.accent)),
        Span::styled(
            crate::theme::accent_name(state.config.ui.accent),
            Style::new().fg(palette.dim),
        ),
        Span::raw("  "),
    ]);
    frame.render_widget(
        Paragraph::new(right)
            .alignment(Alignment::Right)
            .style(Style::new().bg(palette.header_bg).fg(palette.fg)),
        cols[1],
    );
}

/// Context-sensitive key hints, `key`(accent bold) + ` label`(dim) pairs joined by `  ·  `
/// (faint). The current view supplies its own hints (see `scanner::key_hints`); this only draws
/// them.
pub fn draw_key_hints(
    frame: &mut Frame,
    area: Rect,
    hints: &[(String, String)],
    palette: &Palette,
) {
    let mut spans = vec![Span::raw(" ")];
    for (i, (key, label)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ·  ", Style::new().fg(palette.faint)));
        }
        spans.push(Span::styled(
            key.clone(),
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {label}"),
            Style::new().fg(palette.dim),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(palette.bg)),
        area,
    );
}

pub fn draw_status_bar(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    hit: &mut super::hittest::HitRegistry,
) {
    use super::hittest::HitAction;

    frame.render_widget(Block::new().style(Style::new().bg(palette.panel)), area);

    let total_bytes: u64 = state.targets.iter().map(|t| t.size_bytes).sum();
    let marked_bytes: u64 = state
        .targets
        .iter()
        .filter(|t| state.marked.contains(&t.id))
        .map(|t| t.size_bytes)
        .sum();
    let pct_marked = if total_bytes == 0 {
        0.0
    } else {
        (marked_bytes as f64 / total_bytes as f64) * 100.0
    };

    // Column widths, not absolute x-offsets: the stats section's length varies with target/
    // marked counts, so a fixed `x = area.x + 64` (the mock's literal column) would run into it
    // on a real scan. `Layout` guarantees no overlap regardless of how long the stats text gets.
    let cols = Layout::new(
        Direction::Horizontal,
        [
            Constraint::Min(20),
            Constraint::Length(24),
            Constraint::Length(13),
            Constraint::Length(30),
        ],
    )
    .split(area);
    let (stats_area, bar_area, pct_area, trash_area) = (cols[0], cols[1], cols[2], cols[3]);

    let stats = Line::from(vec![
        Span::raw(" "),
        Span::styled("◎ ", Style::new().fg(palette.accent)),
        Span::styled(
            format!("{} ", state.targets.len()),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled("targets   ", Style::new().fg(palette.dim)),
        Span::styled("✓ ", Style::new().fg(palette.accent)),
        Span::styled(
            format!("{} ", state.marked.len()),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled("marked   ", Style::new().fg(palette.dim)),
        Span::styled("⌫ ", Style::new().fg(palette.accent)),
        Span::styled(
            format!("{} ", crate::format_bytes(marked_bytes)),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled("reclaimable   ", Style::new().fg(palette.dim)),
        Span::styled("⌂ ", Style::new().fg(palette.accent)),
        Span::styled(
            format!("{} ", crate::format_bytes(total_bytes)),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled("total found", Style::new().fg(palette.dim)),
    ]);
    frame.render_widget(
        Paragraph::new(stats).style(Style::new().bg(palette.panel).fg(palette.fg)),
        stats_area,
    );

    if bar_area.width > 2 {
        let width = bar_area.width - 1;
        let filled = ((pct_marked / 100.0) * width as f64).round() as u16;
        let bar: String = "█".repeat(filled as usize) + &"░".repeat((width - filled) as usize);
        frame.render_widget(
            Paragraph::new(Span::styled(bar, Style::new().fg(palette.accent))),
            bar_area,
        );
        hit.register(bar_area, HitAction::StatusBarNoop);
    }

    frame.render_widget(
        Paragraph::new(Span::styled(
            format!("{pct_marked:.0}% marked"),
            Style::new().fg(palette.dim),
        )),
        pct_area,
    );
    hit.register(pct_area, HitAction::StatusBarNoop);

    let trash_label = format!(
        "trash: {}/.aikill/trash ",
        crate::display_home(state.home())
    );
    frame.render_widget(
        Paragraph::new(Span::styled(trash_label, Style::new().fg(palette.faint)))
            .alignment(Alignment::Right),
        trash_area,
    );
}

//! Scan splash (view 0), per `design/README.md`'s "0. Scan splash" section. Drives entirely off
//! `AppState::poll_scan`'s `scan.pct`/`scan.log`/`scan.finished` — already streaming since
//! [Model layer: AppState + event loop
//! skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md); this only renders it.

use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::AppState;
use crate::theme::Palette;

const LOGO: [&str; 4] = [
    "      ╭───────────╮",
    " ─────┤  ◉  ▲  ◉  ├─────",
    "      │   ▁▁▁▁▁   │",
    "      ╰─────┬─────╯",
];

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    frame.render_widget(
        ratatui::widgets::Block::new().style(Style::new().bg(palette.bg)),
        area,
    );

    let rows = Layout::new(
        Direction::Vertical,
        [
            Constraint::Min(1), // top margin (absorbs slack instead of a fixed row-8 offset)
            Constraint::Length(4), // logo
            Constraint::Length(1),
            Constraint::Length(1), // wordmark
            Constraint::Length(1),
            Constraint::Length(1), // tagline
            Constraint::Length(2),
            Constraint::Length(1), // progress bar
            Constraint::Length(1),
            Constraint::Min(3),    // scan log
            Constraint::Length(1), // footer
        ],
    )
    .split(area);

    for (i, line) in LOGO.iter().enumerate() {
        let style = if i == 1 {
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.dim)
        };
        frame.render_widget(
            Paragraph::new(Span::styled(*line, style)).alignment(Alignment::Center),
            centered_row(rows[1], i as u16),
        );
    }

    let wordmark = "a i k i l l";
    frame.render_widget(
        Paragraph::new(Span::styled(
            wordmark,
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ))
        .alignment(Alignment::Center),
        rows[3],
    );

    let tagline = "find & kill the config, cache and session folders your AI agents left behind";
    frame.render_widget(
        Paragraph::new(Span::styled(tagline, Style::new().fg(palette.dim)))
            .alignment(Alignment::Center),
        rows[5],
    );

    let bar_width = 64usize;
    let pct = state.scan.pct.min(100) as usize;
    let filled = bar_width * pct / 100;
    let bar = "█".repeat(filled) + &"░".repeat(bar_width - filled);
    let progress = Line::from(vec![
        Span::styled(bar, Style::new().fg(palette.accent)),
        Span::raw(" "),
        Span::styled(
            format!("{pct:>3}%"),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(progress).alignment(Alignment::Center),
        rows[7],
    );

    let log_area = rows[9];
    let visible = log_area.height as usize;
    let start = state.scan.log.len().saturating_sub(visible);
    let log_lines: Vec<Line> = state.scan.log[start..]
        .iter()
        .enumerate()
        .map(|(i, (path, agent))| {
            let absolute_index = start + i;
            let is_last = absolute_index + 1 == state.scan.log.len();
            let active = is_last && !state.scan.finished;
            let (marker, marker_style) = if active {
                ("⏵", Style::new().fg(palette.warn))
            } else {
                ("✓", Style::new().fg(palette.good))
            };
            let text_style = if active {
                Style::new().fg(palette.fg)
            } else {
                Style::new().fg(palette.dim)
            };
            Line::from(vec![
                Span::styled(marker, marker_style),
                Span::raw(" "),
                Span::styled(
                    format!(" {} ", agent.as_str()),
                    Style::new().fg(palette.dim),
                ),
                Span::raw(" "),
                Span::styled(path.display().to_string(), text_style),
            ])
        })
        .collect();
    // Centering each line individually (`Alignment::Center` on a multi-line `Paragraph`) would
    // stagger every row to its own width instead of sharing a left edge — center a fixed-width
    // block instead, and left-align the lines inside it.
    frame.render_widget(Paragraph::new(log_lines), centered_cols(log_area, 90));

    frame.render_widget(
        Paragraph::new(Span::styled(
            "esc skip scan",
            Style::new().fg(palette.faint),
        ))
        .alignment(Alignment::Center),
        rows[10],
    );
}

fn centered_row(area: Rect, offset: u16) -> Rect {
    Rect {
        x: area.x,
        y: (area.y + offset).min(area.y + area.height.saturating_sub(1)),
        width: area.width,
        height: 1,
    }
}

fn centered_cols(area: Rect, width: u16) -> Rect {
    let width = width.min(area.width);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y,
        width,
        height: area.height,
    }
}

//! The 4 modals (`design/README.md`'s Modals section): Confirm delete, Deleting, Help, Quit.
//! Dimmed backdrop + `Clear` + a bordered `panel`-filled, `accent`-bordered box, per the design
//! doc's "simply render the underlying frame with `Modifier::DIM`" option — the simpler of its
//! two suggested mechanisms, and accurate enough since a TUI has no real alpha blending anyway.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use ratatui::Frame;

use crate::app::{AppState, Modal};
use crate::theme::{Palette, SPINNER_FRAMES};

pub fn draw(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    dim_backdrop(frame, area);
    match &state.modal {
        Modal::None => {}
        Modal::Confirm => draw_confirm(frame, area, state, palette),
        Modal::Deleting {
            lines,
            done,
            freed_bytes,
            deleted_count,
            error_count,
        } => draw_deleting(
            frame,
            area,
            lines,
            *done,
            *freed_bytes,
            *deleted_count,
            *error_count,
            palette,
        ),
        Modal::Help => draw_help(frame, area, palette),
        Modal::Quit => draw_quit(frame, area, palette),
    }
}

fn dim_backdrop(frame: &mut Frame, area: Rect) {
    let buf = frame.buffer_mut();
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.modifier.insert(Modifier::DIM);
            }
        }
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.max(1));
    let height = height.min(area.height.max(1));
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Draws the box (`Clear` + bordered `panel` fill + `accent` border + title), returning its inner
/// content `Rect` inset by 1 row/column on every side — a 1-line padding ring between the border
/// and whatever the caller renders.
fn modal_box(frame: &mut Frame, rect: Rect, title: &str, palette: &Palette) -> Rect {
    frame.render_widget(Clear, rect);
    let block = Block::bordered()
        .title(Span::styled(
            format!(" {title} "),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::new().fg(palette.accent))
        .style(Style::new().bg(palette.panel).fg(palette.fg));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    Rect {
        x: inner.x + 1,
        y: inner.y + 1,
        width: inner.width.saturating_sub(2),
        height: inner.height.saturating_sub(2),
    }
}

fn key_label(key: &str, label: &str, palette: &Palette) -> Vec<Span<'static>> {
    vec![
        Span::styled(
            key.to_string(),
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {label}   "), Style::new().fg(palette.dim)),
    ]
}

fn draw_confirm(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let marked: Vec<&aikill_core::Target> = state
        .targets
        .iter()
        .filter(|t| state.marked.contains(&t.id))
        .collect();
    let total: u64 = marked.iter().map(|t| t.size_bytes).sum();

    let rect = centered(
        area,
        78,
        (marked.len() as u16).saturating_add(10).min(area.height),
    );
    let inner = modal_box(
        frame,
        rect,
        &format!("Delete {} paths?", marked.len()),
        palette,
    );

    let mut lines = vec![Line::from(Span::styled(
        "aikill will remove:",
        Style::new().fg(palette.dim),
    ))];
    let list_limit = (inner.height as usize).saturating_sub(4);
    for target in marked.iter().take(list_limit) {
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {} ", target.agent.as_str()),
                Style::new().fg(palette.dim),
            ),
            Span::raw(" "),
            Span::styled(
                target.path.display().to_string(),
                Style::new().fg(palette.fg),
            ),
            Span::raw("  "),
            Span::styled(
                crate::format_bytes(target.size_bytes),
                Style::new().fg(palette.dim),
            ),
        ]));
    }
    if marked.len() > list_limit {
        lines.push(Line::from(Span::styled(
            format!("… + {} more", marked.len() - list_limit),
            Style::new().fg(palette.faint),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(
            "Total {} · moved to ~/.aikill/trash, restorable for 7 days",
            crate::format_bytes(total)
        ),
        Style::new().fg(palette.dim),
    )));
    let mut footer = key_label("[enter]", "delete", palette);
    // `[b] tar backup first` is shown in the mock's copy but has no `AppState` method behind it
    // yet — this ticket renders the hint only, as a no-op, per its own note that wiring a real
    // tar-backup feature (or deciding not to) is a separate call.
    footer.extend(key_label("[b]", "tar backup first", palette));
    footer.extend(key_label("[esc]", "cancel", palette));
    lines.push(Line::from(footer));

    frame.render_widget(Paragraph::new(lines), inner);
}

#[allow(clippy::too_many_arguments)]
fn draw_deleting(
    frame: &mut Frame,
    area: Rect,
    report_lines: &[String],
    done: bool,
    freed_bytes: u64,
    deleted_count: u64,
    error_count: u64,
    palette: &Palette,
) {
    let rect = centered(area, 78, 20);
    let inner = modal_box(frame, rect, "Deleting", palette);

    let mut lines = vec![Line::from(Span::styled(
        "$ aikill --yes --trash",
        Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
    ))];
    // `AppState::confirm_delete` runs synchronously and reports the whole batch as already
    // `done` — there's no real incremental state to stream, so this renders `lines` as the final
    // report rather than faking a ~220ms per-line animation over data that isn't actually
    // arriving incrementally (flagged per this ticket's note: chose not to add fake streaming
    // state to `AppState` for a cosmetic-only effect).
    for line in report_lines {
        lines.push(Line::from(Span::styled(
            line.clone(),
            Style::new().fg(palette.good),
        )));
    }
    lines.push(Line::from(""));
    if done {
        lines.push(Line::from(vec![
            Span::styled(
                format!(
                    "✓ freed {} · {error_count} errors   ",
                    crate::format_bytes(freed_bytes)
                ),
                Style::new().fg(palette.good),
            ),
            Span::styled(
                "[esc]",
                Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" close", Style::new().fg(palette.dim)),
        ]));
    } else {
        let frame_char = SPINNER_FRAMES[0];
        lines.push(Line::from(Span::styled(
            format!("{frame_char} deleting…"),
            Style::new().fg(palette.warn),
        )));
    }
    let _ = deleted_count;

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_help(frame: &mut Frame, area: Rect, palette: &Palette) {
    let rect = centered(area, 72, 24);
    let inner = modal_box(frame, rect, "Help", palette);

    let groups: [(&str, &[(&str, &str)]); 3] = [
        (
            "Layouts",
            &[
                ("1-5", "switch layout"),
                ("r", "rescan"),
                ("t", "toggle theme"),
                ("T", "cycle accent"),
            ],
        ),
        (
            "Selection",
            &[
                ("↑↓ / kj", "move selection"),
                ("←→ / hl", "previous / next agent"),
                ("space", "mark / unmark"),
                ("a", "mark all safe"),
                ("n", "clear all marks"),
            ],
        ),
        (
            "Other",
            &[
                ("s", "cycle sort field"),
                ("S", "flip sort direction"),
                ("/", "inline filter"),
                ("d", "delete confirmation"),
                ("?", "this help"),
                ("q", "quit"),
            ],
        ),
    ];

    let mut lines = Vec::new();
    for (name, entries) in groups {
        lines.push(Line::from(Span::styled(
            format!("▍ {name}"),
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        )));
        for (key, desc) in entries {
            lines.push(Line::from(vec![
                Span::raw("     "),
                Span::styled(
                    format!("{key:<10}"),
                    Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
                ),
                Span::styled(*desc, Style::new().fg(palette.dim)),
            ]));
        }
        lines.push(Line::from(""));
    }

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_quit(frame: &mut Frame, area: Rect, palette: &Palette) {
    let rect = centered(area, 48, 9);
    let inner = modal_box(frame, rect, "Quit", palette);

    let mut footer = key_label("[q]", "quit", palette);
    footer.extend(key_label("[esc]", "stay", palette));

    let lines = vec![
        Line::from(Span::styled(
            "Nothing has been deleted yet.",
            Style::new().fg(palette.dim),
        )),
        Line::from(""),
        Line::from(footer),
    ];

    frame.render_widget(Paragraph::new(lines), inner);
}

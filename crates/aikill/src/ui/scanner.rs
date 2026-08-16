//! Scanner (view 1, the recommended default), per `design/README.md`'s "1. Scanner" section — the
//! npkill-style flat list: one row per target, biggest first, mark and delete.

use std::time::SystemTime;

use aikill_core::{Kind, Risk, Target};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use super::hittest::{HitAction, HitRegistry};
use super::RowBuilder;
use crate::app::{AppState, SortDir, SortField};
use crate::theme::{self, Palette};

pub fn key_hints(state: &AppState) -> Vec<(String, String)> {
    let dir_arrow = match state.sort.dir {
        SortDir::Desc => "↓",
        SortDir::Asc => "↑",
    };
    let field = sort_field_name(state.sort.field);
    vec![
        ("1-5".into(), "layout".into()),
        ("↑↓".into(), "move".into()),
        ("space".into(), "mark".into()),
        ("a".into(), "safe".into()),
        ("n".into(), "clear".into()),
        ("d".into(), "delete".into()),
        ("s".into(), format!("sort {field} {dir_arrow}")),
        ("S".into(), "flip dir".into()),
        ("/".into(), "filter".into()),
        ("r".into(), "rescan".into()),
        ("t".into(), "theme".into()),
        ("T".into(), "accent".into()),
        ("?".into(), "help".into()),
        ("q".into(), "quit".into()),
    ]
}

fn sort_field_name(field: SortField) -> &'static str {
    match field {
        SortField::Size => "size",
        SortField::Age => "age",
        SortField::Agent => "agent",
    }
}

pub fn draw(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let visible = state.visible_targets();
    let available = area.height.max(1);
    // `min(34, rows + 7)` per the design spec, further clamped to whatever height actually
    // exists so the lower band (rendered into whatever's left) never gets a negative Rect.
    let block_height = (visible.len() as u16)
        .saturating_add(7)
        .min(34)
        .min(available);

    let rows = Layout::new(
        Direction::Vertical,
        [Constraint::Length(block_height), Constraint::Min(0)],
    )
    .split(area);

    draw_targets_block(frame, rows[0], state, &visible, palette, truecolor, hit);
    if rows.len() > 1 {
        draw_lower_band(frame, rows[1], state, palette);
    }
}

fn draw_targets_block(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    visible: &[&Target],
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let dir_arrow = match state.sort.dir {
        SortDir::Desc => "↓",
        SortDir::Asc => "↑",
    };
    let mut title = format!(
        " Targets · sorted by {} {dir_arrow} ",
        sort_field_name(state.sort.field)
    );
    if state.filter.active && !state.filter.query.is_empty() {
        title = format!(
            " Targets · sorted by {} {dir_arrow} · /{} ",
            sort_field_name(state.sort.field),
            state.filter.query
        );
    }

    let block = Block::bordered()
        .title(Span::styled(
            title,
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 3 {
        return;
    }

    let sections = Layout::new(
        Direction::Vertical,
        [
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(2.min(inner.height.saturating_sub(3))),
        ],
    )
    .split(inner);

    draw_column_header(frame, sections[0], state, palette);
    draw_rows(frame, sections[2], state, visible, palette, truecolor, hit);
    frame.render_widget(
        Block::new()
            .borders(Borders::TOP)
            .border_style(Style::new().fg(palette.border)),
        sections[3],
    );
    if sections[4].height > 0 {
        draw_detail_strip(frame, sections[4], state, visible, palette);
    }
}

fn draw_column_header(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let mut row = RowBuilder::new();
    row.pad_to(5);
    push_sortable_header(
        &mut row,
        "agent",
        state.sort.field == SortField::Agent,
        state.sort.dir,
        palette,
    );
    row.pad_to(21);
    row.push("path", Style::new().fg(palette.dim));
    row.pad_to(70);
    row.push("kind", Style::new().fg(palette.dim));
    row.pad_to(81);
    push_sortable_header(
        &mut row,
        "last use",
        state.sort.field == SortField::Age,
        state.sort.dir,
        palette,
    );
    row.pad_to(92);
    push_sortable_header(
        &mut row,
        "size",
        state.sort.field == SortField::Size,
        state.sort.dir,
        palette,
    );
    row.pad_to(101);
    row.push("share of reclaimable", Style::new().fg(palette.dim));
    frame.render_widget(
        Paragraph::new(row.line()).style(Style::new().bg(palette.panel_alt)),
        area,
    );
}

fn push_sortable_header(
    row: &mut RowBuilder,
    label: &str,
    active: bool,
    dir: SortDir,
    palette: &Palette,
) {
    if active {
        let arrow = match dir {
            SortDir::Desc => "↓",
            SortDir::Asc => "↑",
        };
        row.push(
            format!("{label} {arrow}"),
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        );
    } else {
        row.push(label.to_string(), Style::new().fg(palette.dim));
    }
}

fn clip_path(path: &str, max: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max {
        return path.to_string();
    }
    let tail: String = chars[chars.len() - (max - 1)..].iter().collect();
    format!("…{tail}")
}

fn draw_rows(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    visible: &[&Target],
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let now = SystemTime::now();
    let max_size = visible
        .iter()
        .map(|t| t.size_bytes)
        .max()
        .unwrap_or(1)
        .max(1);

    let total = visible.len();
    let capacity = area.height as usize;
    let offset = super::scroll::window_offset(state.selection.list_index, total, capacity);
    let scrolls = total > capacity;
    let row_width = if scrolls {
        area.width.saturating_sub(1)
    } else {
        area.width
    };
    let count = capacity.min(total.saturating_sub(offset));

    for (row_i, target) in visible.iter().skip(offset).take(count).enumerate() {
        let i = offset + row_i;
        let row_area = Rect {
            x: area.x,
            y: area.y + row_i as u16,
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
        let (chip_fg, chip_bg) = theme::agent_chip(target.agent, state.config.ui.theme, truecolor);
        row.push(
            format!(" {} ", target.agent.as_str()),
            Style::new()
                .fg(chip_fg)
                .bg(chip_bg)
                .add_modifier(Modifier::BOLD),
        );

        row.pad_to(21);
        let path_style = if marked {
            Style::new().fg(palette.bad)
        } else if selected {
            Style::new().fg(palette.sel_fg).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(palette.fg)
        };
        row.push(
            clip_path(&target.path.display().to_string(), 47),
            path_style,
        );

        row.pad_to(70);
        row.push(
            theme::kind_glyph(target.kind).to_string(),
            Style::new().fg(palette.dim),
        );
        row.pad_to(72);
        row.push(theme::kind_name(target.kind), Style::new().fg(palette.dim));

        row.pad_to(81);
        let age_secs = now
            .duration_since(target.last_used)
            .unwrap_or_default()
            .as_secs();
        let age_style = if age_secs / 86_400 > 60 {
            Style::new().fg(palette.warn)
        } else {
            Style::new().fg(palette.dim)
        };
        row.push(crate::format_age(target.last_used, now), age_style);

        row.pad_to(90);
        row.push(
            format!("{:>7}", crate::format_bytes(target.size_bytes)),
            Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
        );

        row.pad_to(101);
        let bar_width = 24usize;
        let ratio = target.size_bytes as f64 / max_size as f64;
        let filled = ((ratio * bar_width as f64).round() as usize).min(bar_width);
        let fill_color = if marked { palette.bad } else { palette.accent };
        row.push("█".repeat(filled), Style::new().fg(fill_color));
        row.push(
            "░".repeat(bar_width - filled),
            Style::new().fg(palette.border),
        );

        let bg = if selected { palette.sel } else { palette.bg };
        frame.render_widget(
            Paragraph::new(row.line()).style(Style::new().bg(bg)),
            row_area,
        );
        hit.register(row_area, HitAction::SelectListIndex(i));
    }

    if scrolls {
        super::scroll::draw_scrollbar(frame, area, offset, total, capacity, palette);
        super::scroll::register_hits(hit, area, total, capacity);
    }
}

fn draw_detail_strip(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    visible: &[&Target],
    palette: &Palette,
) {
    let Some(target) = visible.get(state.selection.list_index) else {
        return;
    };
    let mut row = RowBuilder::new();
    row.push("▍ ", Style::new().fg(palette.accent));
    row.push(
        target.path.display().to_string(),
        Style::new().fg(palette.info),
    );
    row.push(
        format!(
            "   {} files · {} · {}",
            target.file_count,
            crate::format_bytes(target.size_bytes),
            target.note
        ),
        Style::new().fg(palette.dim),
    );

    let verdict_label = match target.risk {
        Risk::Safe => "safe to delete",
        Risk::Review => "review — contains history",
        Risk::Keep => "keep — active config",
    };
    let verdict_text = format!("{} {verdict_label}", theme::risk_glyph(target.risk));
    let verdict_color = palette.risk_color(target.risk);
    // Split into two `Rect`s rather than rendering both into the same one — a long note would
    // otherwise run straight into the right-aligned verdict text instead of being clipped, since
    // ratatui only clips a `Paragraph` to its own area, not to where a second widget starts.
    // +3 for a gap between the two columns — otherwise a long note runs right up against the
    // verdict with no visual separation, since adjacent `Rect`s share a border with no margin.
    let verdict_width = (verdict_text.chars().count() as u16 + 3).min(area.width);
    let split = Layout::new(
        Direction::Horizontal,
        [Constraint::Min(0), Constraint::Length(verdict_width)],
    )
    .split(Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    });

    frame.render_widget(Paragraph::new(row.line()), split[0]);
    frame.render_widget(
        Paragraph::new(Span::styled(verdict_text, Style::new().fg(verdict_color)))
            .alignment(ratatui::layout::Alignment::Right),
        split[1],
    );
}

fn draw_lower_band(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let cols = Layout::new(
        Direction::Horizontal,
        [
            Constraint::Ratio(1, 3),
            Constraint::Length(1),
            Constraint::Ratio(1, 3),
            Constraint::Length(1),
            Constraint::Ratio(1, 3),
        ],
    )
    .split(area);
    draw_by_kind(frame, cols[0], state, palette);
    draw_scan_scope(frame, cols[2], state, palette);
    draw_headless_hint(frame, cols[4], palette);
}

const KINDS: [Kind; 5] = [
    Kind::Sessions,
    Kind::Cache,
    Kind::Logs,
    Kind::Config,
    Kind::Rules,
];

fn size_for_kind(state: &AppState, kind: Kind) -> u64 {
    state
        .targets
        .iter()
        .filter(|t| t.kind == kind)
        .map(|t| t.size_bytes)
        .sum()
}

fn draw_by_kind(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let block = Block::bordered()
        .title(Span::styled(" By kind ", Style::new().fg(palette.fg)))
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

    let max = KINDS
        .iter()
        .map(|k| size_for_kind(state, *k))
        .max()
        .unwrap_or(1)
        .max(1);
    for (i, kind) in KINDS.iter().enumerate() {
        if i as u16 >= inner.height {
            break;
        }
        let size = size_for_kind(state, *kind);
        let mut row = RowBuilder::new();
        row.push(
            theme::kind_glyph(*kind).to_string(),
            Style::new().fg(palette.dim),
        );
        row.pad_to(2);
        row.push(theme::kind_name(*kind), Style::new().fg(palette.fg));
        row.pad_to(15);
        let bar_w = 10usize;
        let filled = ((size as f64 / max as f64) * bar_w as f64).round() as usize;
        row.push("█".repeat(filled), Style::new().fg(palette.accent));
        row.push("░".repeat(bar_w - filled), Style::new().fg(palette.border));
        row.pad_to(15 + bar_w + 2);
        row.push(crate::format_bytes(size), Style::new().fg(palette.dim));

        let r = Rect {
            x: inner.x,
            y: inner.y + i as u16,
            width: inner.width,
            height: 1,
        };
        frame.render_widget(Paragraph::new(row.line()), r);
    }
}

fn draw_scan_scope(frame: &mut Frame, area: Rect, state: &AppState, palette: &Palette) {
    let block = Block::bordered()
        .title(Span::styled(" Scan scope ", Style::new().fg(palette.fg)))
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

    let adapters = aikill_core::all_adapters().len();
    let lines = [
        format!("roots {}", crate::display_home(state.home())),
        format!("adapters {adapters} built-in · 0 custom"),
        format!(
            "keep-list {} patterns protected ★",
            state.config.keep_list.len()
        ),
        format!("elapsed {:.2}s", state.scan.elapsed.as_secs_f32()),
    ];
    for (i, line) in lines.iter().enumerate() {
        if i as u16 >= inner.height {
            break;
        }
        let r = Rect {
            x: inner.x,
            y: inner.y + i as u16,
            width: inner.width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(line.clone(), Style::new().fg(palette.dim))),
            r,
        );
    }
}

fn draw_headless_hint(frame: &mut Frame, area: Rect, palette: &Palette) {
    let block = Block::bordered()
        .title(Span::styled(
            " Same thing, headless ",
            Style::new().fg(palette.fg),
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

    let entries = [
        (
            "$ aikill --safe --yes",
            "moves every Risk::Safe target to trash",
        ),
        (
            "$ aikill --older-than 90d --json",
            "dry-run plan as JSON, filtered by age",
        ),
    ];
    let mut y = inner.y;
    for (cmd, explain) in entries {
        if y >= inner.y + inner.height {
            break;
        }
        frame.render_widget(
            Paragraph::new(Span::styled(
                cmd,
                Style::new().fg(palette.good).add_modifier(Modifier::BOLD),
            )),
            Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 1,
            },
        );
        y += 1;
        if y < inner.y + inner.height {
            frame.render_widget(
                Paragraph::new(Span::styled(explain, Style::new().fg(palette.dim))),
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

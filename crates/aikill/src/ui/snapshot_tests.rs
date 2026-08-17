//! `TestBackend` snapshot tests: one populated-state render per view/modal, catching rendering
//! regressions (a `Layout` split breaking, a color mapping drifting) that `AppState`'s own
//! transition-function unit tests can't see. Deliberately not exhaustive over every interaction
//! state — see [Testing strategy](../../../.scratch/aikill/issues/44-testing-strategy.md)'s Q2:
//! one clean populated render per screen is the unit of value here, not a full state matrix.
//!
//! Snapshots compare plain text (cell symbols) only, never color/style — `truecolor` only ever
//! changes `Color::Rgb` values (see `theme::agent_chip`/`Palette::new`'s callers), never any
//! glyph, so text-only comparison is fully deterministic across machines/CI regardless of
//! `COLORTERM`. Reference terminal size (132x40) matches `design/README.md`'s "Grid: 132 columns
//! × 40 rows".

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use aikill_core::{AgentId, Kind, OrphanStatus, Risk, Target};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;

use crate::app::{AppState, Modal, View};
use crate::test_fixtures::{fixture_home, populated_state};
use crate::theme::Palette;

const WIDTH: u16 = 132;
const HEIGHT: u16 = 40;

/// A short terminal (20 rows, well under `design/README.md`'s 40-row reference) paired with
/// `overflow_targets` forces every list-backed block past its visible height, so these tests
/// exercise the scrolled path the 132x40 `state_with_marks` fixture above never reaches.
const OVERFLOW_HEIGHT: u16 = 20;

/// More targets than any block fits at [`OVERFLOW_HEIGHT`], so Scanner's Targets block and Path
/// tree's Filesystem block both scroll.
fn overflow_targets() -> Vec<Target> {
    (0..60)
        .map(|i| {
            Target::new(
                AgentId::Claude,
                PathBuf::from(format!("/home/dev/.claude/target-{i:02}")),
                Kind::Cache,
                1_000 * (i as u64 + 1),
                1,
                SystemTime::now() - Duration::from_secs(86_400),
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "scratch",
            )
        })
        .collect()
}

/// One target each from 9 distinct agents, so Triage's found-only card grid (`CARDS_PER_ROW` = 4)
/// spans 3 rows — past the 2-row `VISIBLE_ROWS` cap — unlike `overflow_targets`, which is all one
/// agent and so is only ever one card.
fn nine_agent_card_grid_targets() -> Vec<Target> {
    [
        AgentId::Claude,
        AgentId::Codex,
        AgentId::Copilot,
        AgentId::Cursor,
        AgentId::Gemini,
        AgentId::Aider,
        AgentId::Continue,
        AgentId::Windsurf,
        AgentId::Amp,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, agent)| {
        Target::new(
            agent,
            PathBuf::from(format!("/home/dev/agent-{i:02}/target")),
            Kind::Cache,
            1_000 * (i as u64 + 1),
            1,
            SystemTime::now() - Duration::from_secs(86_400),
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "scratch",
        )
    })
    .collect()
}

fn render_at(state: &AppState, height: u16) -> String {
    let palette = Palette::new(state.config.ui.theme, state.config.ui.accent);
    let mut hit = super::hittest::HitRegistry::default();
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, height)).unwrap();
    terminal
        .draw(|frame| super::draw(frame, state, &palette, true, &mut hit))
        .unwrap();
    buffer_to_text(terminal.backend().buffer())
}

fn render(state: &AppState) -> String {
    let palette = Palette::new(state.config.ui.theme, state.config.ui.accent);
    let mut hit = super::hittest::HitRegistry::default();
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();
    terminal
        .draw(|frame| super::draw(frame, state, &palette, true, &mut hit))
        .unwrap();
    buffer_to_text(terminal.backend().buffer())
}

fn buffer_to_text(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::with_capacity((area.width as usize + 1) * area.height as usize);
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

/// A [`populated_state`] with 2 of `sample_targets`'s `Risk::Safe` targets marked, giving the
/// Confirm/Deleting modals and the status bar's marked-share something real to render.
fn state_with_marks() -> AppState {
    let mut state = populated_state(&fixture_home());
    let ids: Vec<String> = state
        .targets
        .iter()
        .filter(|t| t.risk == Risk::Safe)
        .take(2)
        .map(|t| t.id.clone())
        .collect();
    state.marked = ids.into_iter().collect();
    state
}

#[test]
fn splash_mid_scan() {
    let mut state = populated_state(&fixture_home());
    state.view = View::Splash;
    state.scan.pct = 42;
    state.scan.elapsed = Duration::from_millis(1500);
    state.scan.log = vec![
        (
            PathBuf::from("/home/dev/.claude/shell-snapshots"),
            AgentId::Claude,
        ),
        (
            PathBuf::from("/home/dev/.codeium/windsurf/ws-browser"),
            AgentId::Windsurf,
        ),
    ];
    insta::assert_snapshot!(render(&state));
}

#[test]
fn scanner_populated() {
    let mut state = state_with_marks();
    state.view = View::Scanner;
    insta::assert_snapshot!(render(&state));
}

#[test]
fn path_tree_populated() {
    let mut state = state_with_marks();
    state.view = View::PathTree;
    insta::assert_snapshot!(render(&state));
}

/// Regression coverage for the Targets block previously always rendering from row 0 and silently
/// truncating anything past its height, with no scrollbar and no way to tell the list had
/// overflowed — the selection could scroll off-screen with zero visual feedback.
#[test]
fn scanner_overflow_shows_scrollbar() {
    let mut state = populated_state(&fixture_home());
    state.targets = overflow_targets();
    state.view = View::Scanner;
    state.selection.list_index = 45;
    insta::assert_snapshot!(render_at(&state, OVERFLOW_HEIGHT));
}

/// Same regression as `scanner_overflow_shows_scrollbar`, for the Filesystem block.
#[test]
fn path_tree_overflow_shows_scrollbar() {
    let mut state = populated_state(&fixture_home());
    state.targets = overflow_targets();
    state.view = View::PathTree;
    state.selection.list_index = 45;
    insta::assert_snapshot!(render_at(&state, OVERFLOW_HEIGHT));
}

/// Same regression as `scanner_overflow_shows_scrollbar`, for Agent split's per-agent item list —
/// `overflow_targets` are all `AgentId::Claude`, so they overflow that block specifically (the
/// default `agent_index` is Claude's) without touching the sidebar's own, separate scroll window.
#[test]
fn agent_split_item_list_overflow_shows_scrollbar() {
    let mut state = populated_state(&fixture_home());
    state.targets = overflow_targets();
    state.view = View::AgentSplit;
    state.selection.list_index = 45;
    insta::assert_snapshot!(render_at(&state, OVERFLOW_HEIGHT));
}

/// Same regression as `scanner_overflow_shows_scrollbar`, for Triage's per-agent detail strip —
/// `overflow_targets` are all `AgentId::Claude`, the only agent `agents_with_targets()` finds in
/// this fixture, so `card_index` 0 (the default) selects it and the strip overflows on its own,
/// without needing a short terminal (the fixed 22-row card grid leaves no room for one).
#[test]
fn triage_detail_strip_overflow_shows_scrollbar() {
    let mut state = populated_state(&fixture_home());
    state.targets = overflow_targets();
    state.view = View::Triage;
    state.selection.list_index = 45;
    insta::assert_snapshot!(render(&state));
}

/// Same regression as `scanner_overflow_shows_scrollbar`, for Triage's own card grid — 9 found
/// agents span 3 grid rows, past the 2-row `VISIBLE_ROWS` cap, so the grid itself (not just the
/// detail strip below it) needs its edge scrollbar.
#[test]
fn triage_card_grid_overflow_shows_scrollbar() {
    let mut state = populated_state(&fixture_home());
    state.targets = nine_agent_card_grid_targets();
    state.view = View::Triage;
    state.selection.card_index = 8;
    insta::assert_snapshot!(render(&state));
}

/// Regression coverage for [Path tree's Protected block
/// windowing](../../../.scratch/aikill/issues/53-path-tree-protected-windowing.md): the Protected
/// block has no scrollbar (keep-list patterns have no selection concept to derive one from), but
/// it must still show a `+N more` line and keep `+ add pattern` reachable rather than silently
/// truncating the list, as it did before this ticket.
#[test]
fn path_tree_protected_overflow_shows_more_line() {
    let mut state = populated_state(&fixture_home());
    state.config.keep_list = (0..30).map(|i| format!("pattern-{i:02}/**")).collect();
    state.view = View::PathTree;
    insta::assert_snapshot!(render_at(&state, 26));
}

#[test]
fn agent_split_populated() {
    let mut state = state_with_marks();
    state.view = View::AgentSplit;
    insta::assert_snapshot!(render(&state));
}

#[test]
fn triage_populated() {
    let mut state = state_with_marks();
    state.view = View::Triage;
    insta::assert_snapshot!(render(&state));
}

#[test]
fn overview_populated() {
    let mut state = state_with_marks();
    state.view = View::Overview;
    insta::assert_snapshot!(render(&state));
}

#[test]
fn modal_confirm() {
    let mut state = state_with_marks();
    state.view = View::Scanner;
    state.open_delete_confirm();
    insta::assert_snapshot!(render(&state));
}

#[test]
fn modal_deleting() {
    let mut state = state_with_marks();
    state.view = View::Scanner;
    state.modal = Modal::Deleting {
        lines: vec![
            "moved shell-snapshots to trash".to_string(),
            "moved ws-browser to trash".to_string(),
        ],
        done: true,
        freed_bytes: 341_000_000,
        deleted_count: 2,
        error_count: 0,
    };
    insta::assert_snapshot!(render(&state));
}

#[test]
fn modal_help() {
    let mut state = state_with_marks();
    state.view = View::Scanner;
    state.open_help();
    insta::assert_snapshot!(render(&state));
}

#[test]
fn modal_quit() {
    let mut state = state_with_marks();
    state.view = View::Scanner;
    state.open_quit_confirm();
    insta::assert_snapshot!(render(&state));
}

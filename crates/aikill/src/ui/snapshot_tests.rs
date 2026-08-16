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
use std::time::Duration;

use aikill_core::{AgentId, Risk};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::Terminal;

use crate::app::{AppState, Modal, View};
use crate::test_fixtures::{fixture_home, populated_state};
use crate::theme::Palette;

const WIDTH: u16 = 132;
const HEIGHT: u16 = 40;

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

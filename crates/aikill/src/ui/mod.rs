//! Rendering + mouse hit-testing for `design/README.md`'s screens. `app::AppState` owns every
//! transition; this module only draws it and translates clicks into `AppState` calls.
//!
//! [Shared chrome + Splash + Scanner reference
//! screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md) builds the chrome
//! (header/key-hints/status bar/body convention), the Splash and Scanner views, the 4 modals, and
//! this hit-test mechanism — the reference every later view ticket (40-43) draws against.

pub mod agent_split;
pub mod chrome;
pub mod hittest;
pub mod modals;
pub mod overview;
pub mod path_tree;
pub mod scanner;
pub mod scroll;
#[cfg(test)]
mod snapshot_tests;
pub mod splash;
pub mod triage;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{AppState, View};
use crate::theme::Palette;
use hittest::HitRegistry;

/// One frame: dispatch on the current view, then overlay a modal if one is open. Rebuilds `hit`
/// from scratch — the registry only reflects what's on screen *this* frame, per the design doc's
/// "rebuilt each frame" hit-test model.
pub fn draw(
    frame: &mut Frame,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    hit.clear();

    if state.view == View::Splash {
        splash::draw(frame, frame.area(), state, palette);
        return;
    }

    let regions = chrome::split(frame.area());
    chrome::draw_header(frame, regions.header, state, palette);

    match state.view {
        View::Scanner => {
            scanner::draw(frame, regions.body, state, palette, truecolor, hit);
            chrome::draw_key_hints(
                frame,
                regions.key_hints,
                &scanner::key_hints(state),
                palette,
            );
        }
        View::PathTree => {
            path_tree::draw(frame, regions.body, state, palette, truecolor, hit);
            chrome::draw_key_hints(
                frame,
                regions.key_hints,
                &path_tree::key_hints(state),
                palette,
            );
        }
        View::AgentSplit => {
            agent_split::draw(frame, regions.body, state, palette, truecolor, hit);
            chrome::draw_key_hints(
                frame,
                regions.key_hints,
                &agent_split::key_hints(state),
                palette,
            );
        }
        View::Triage => {
            triage::draw(frame, regions.body, state, palette, truecolor, hit);
            chrome::draw_key_hints(frame, regions.key_hints, &triage::key_hints(state), palette);
        }
        View::Overview => {
            overview::draw(frame, regions.body, state, palette, truecolor, hit);
            chrome::draw_key_hints(
                frame,
                regions.key_hints,
                &overview::key_hints(state),
                palette,
            );
        }
        View::Splash => unreachable!("handled above"),
    }

    chrome::draw_status_bar(frame, regions.status, state, palette, hit);

    if !matches!(state.modal, crate::app::Modal::None) {
        modals::draw(frame, frame.area(), state, palette);
    }
}

/// Builds one row of mixed-style text left-to-right, padding to explicit column targets — the
/// Rust equivalent of the mock's fixed-column row drawing, done via space padding inside a single
/// `Line` rather than per-cell `Rect`s (simpler, and ratatui clips the line naturally on narrow
/// terminals instead of panicking on out-of-bounds rects). Shared by the Scanner reference
/// screen; later view tickets (40-43) are expected to reuse it for their own tabular rows.
pub struct RowBuilder<'a> {
    spans: Vec<Span<'a>>,
    col: usize,
}

impl<'a> RowBuilder<'a> {
    pub fn new() -> Self {
        RowBuilder {
            spans: Vec::new(),
            col: 0,
        }
    }

    /// Pads with spaces up to character column `target` (a no-op if already past it).
    pub fn pad_to(&mut self, target: usize) -> &mut Self {
        if target > self.col {
            self.spans.push(Span::raw(" ".repeat(target - self.col)));
            self.col = target;
        }
        self
    }

    pub fn push(&mut self, text: impl Into<String>, style: Style) -> &mut Self {
        let text = text.into();
        self.col += text.chars().count();
        self.spans.push(Span::styled(text, style));
        self
    }

    /// The running character column — how much width has already been spent, so a caller can
    /// budget what's left for whatever comes next (Path tree's leaf rows need this to fit a
    /// filename between the already-pushed prefix and a fixed-width right-aligned cluster).
    pub fn width(&self) -> usize {
        self.col
    }

    pub fn line(self) -> Line<'a> {
        Line::from(self.spans)
    }
}

impl<'a> Default for RowBuilder<'a> {
    fn default() -> Self {
        Self::new()
    }
}

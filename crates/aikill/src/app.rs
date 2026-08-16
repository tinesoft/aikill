//! The interactive model layer: `AppState` and the plain, unit-testable functions that mutate it
//! in response to key input, scan progress, and delete/restore actions.
//!
//! This module owns state and transitions only — no ratatui widget drawing. That's the job of the
//! ratatui screen tickets (`design/README.md`'s five layouts + splash + modals), still fog until
//! this lands. See [Model layer: AppState + event loop
//! skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md).

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use aikill_core::{AgentId, Kind, OrphanStatus, Risk, Target};
use crossterm::event::KeyCode;

use crate::config::{Accent, Config, Theme};
use crate::trash::{self, TrashIndex};

/// The five main layouts plus the scan splash, per `design/README.md`'s Screens/Views section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Splash,
    Scanner,
    AgentSplit,
    PathTree,
    Overview,
    Triage,
}

impl View {
    /// Maps the `1`-`5` layout-switch keys onto a view. `0` (splash) isn't reachable this way —
    /// only `r` (rescan) and startup put the app there.
    fn from_digit(n: u8) -> Option<View> {
        match n {
            1 => Some(View::Scanner),
            2 => Some(View::AgentSplit),
            3 => Some(View::PathTree),
            4 => Some(View::Overview),
            5 => Some(View::Triage),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Size,
    Age,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Desc,
    Asc,
}

#[derive(Debug, Clone, Copy)]
pub struct Sort {
    pub field: SortField,
    pub dir: SortDir,
}

impl Default for Sort {
    fn default() -> Self {
        // Matches the Scanner view's default ("Targets · sorted by size ↓").
        Sort {
            field: SortField::Size,
            dir: SortDir::Desc,
        }
    }
}

impl Sort {
    /// `s`: size → age → agent → size.
    pub fn cycle_field(&mut self) {
        self.field = match self.field {
            SortField::Size => SortField::Age,
            SortField::Age => SortField::Agent,
            SortField::Agent => SortField::Size,
        };
    }

    /// `S`: flip desc/asc.
    pub fn flip_dir(&mut self) {
        self.dir = match self.dir {
            SortDir::Desc => SortDir::Asc,
            SortDir::Asc => SortDir::Desc,
        };
    }
}

/// The inline `/` filter. `editing` tracks whether keystrokes are currently being captured into
/// `query`; `active` is whether the filter is currently applied to the visible list. Both are
/// cleared together by `esc`, but `enter` only stops editing — the query stays applied.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub active: bool,
    pub editing: bool,
    pub query: String,
}

impl Filter {
    /// Case-insensitive match against path + agent + kind + note, per `design/README.md`'s
    /// Interactions & Behavior section.
    pub fn matches(&self, target: &Target) -> bool {
        if !self.active || self.query.is_empty() {
            return true;
        }
        let query = self.query.to_lowercase();
        target
            .path
            .to_string_lossy()
            .to_lowercase()
            .contains(&query)
            || target.agent.as_str().contains(&query)
            || kind_str(target.kind).to_lowercase().contains(&query)
            || target.note.to_lowercase().contains(&query)
    }

    fn start_editing(&mut self) {
        self.editing = true;
        self.active = true;
    }

    fn push_char(&mut self, c: char) {
        self.query.push(c);
    }

    fn backspace(&mut self) {
        self.query.pop();
    }

    /// `enter`: keeps the query, stops capturing keystrokes.
    fn commit(&mut self) {
        self.editing = false;
    }

    /// `esc`: clears the query and turns the filter off entirely.
    fn clear(&mut self) {
        self.editing = false;
        self.active = false;
        self.query.clear();
    }
}

fn kind_str(kind: aikill_core::Kind) -> &'static str {
    match kind {
        aikill_core::Kind::Sessions => "sessions",
        aikill_core::Kind::Cache => "cache",
        aikill_core::Kind::Logs => "logs",
        aikill_core::Kind::Config => "config",
        aikill_core::Kind::Rules => "rules",
    }
}

/// Per-view selection cursors, bounded to that view's item count by [`AppState::clamp_selection`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Selection {
    pub list_index: usize,
    pub agent_index: usize,
    pub tree_index: usize,
    pub card_index: usize,
}

#[derive(Debug, Clone, Default)]
pub enum Modal {
    #[default]
    None,
    Confirm,
    // `lines` isn't read yet — the future modal-rendering ticket will stream it into the
    // Deleting modal shown in `design/README.md`; only its presence/length is exercised by tests
    // today.
    Deleting {
        lines: Vec<String>,
        done: bool,
        /// Final totals, added alongside the modal-rendering ticket so the Deleting modal's
        /// completion footer (`✓ freed 2.31 GB · 0 errors`) can render straight from `AppState`
        /// rather than re-parsing `lines`. `confirm_delete` already computes a [`DeleteOutcome`]
        /// with the same numbers for its caller; this duplicates them onto the modal itself.
        freed_bytes: u64,
        deleted_count: u64,
        error_count: u64,
    },
    Help,
    Quit,
}

/// Streamed scan state driving the splash view. `pct` is a heuristic over the number of targets
/// found so far (the true total is unknown until the scan finishes, since `AgentAdapter`s stream
/// rather than report a count upfront) — flagged as a simplification the splash-screen ticket may
/// want to refine once it exists.
#[derive(Debug, Clone, Default)]
pub struct ScanProgress {
    pub pct: u8,
    pub log: Vec<(PathBuf, AgentId)>,
    pub finished: bool,
    /// Wall-clock time since the scan started, updated on every [`AppState::poll_scan`] call.
    /// Added by [Shared chrome + Splash + Scanner reference
    /// screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md) — the
    /// header's `scanned ~/ · 3.4s · N targets` summary needs an elapsed time and nothing tracked
    /// one yet.
    pub elapsed: std::time::Duration,
}

/// What a completed delete pass did, for the caller (status bar / headless log) to report.
#[derive(Debug, Default)]
pub struct DeleteOutcome {
    pub freed_bytes: u64,
    pub deleted_count: u64,
    pub error_count: u64,
}

/// The interactive model layer. Owns the scanned targets, every piece of UI state
/// `design/README.md`'s State Management section specifies, and the config/trash handles needed
/// to actually act on them. Deliberately has no rendering method — see the module docs.
pub struct AppState {
    pub view: View,
    pub selection: Selection,
    pub marked: HashSet<String>,
    pub sort: Sort,
    pub filter: Filter,
    pub modal: Modal,
    pub scan: ScanProgress,
    pub targets: Vec<Target>,
    pub should_quit: bool,

    pub config: Config,
    config_path: PathBuf,

    pub trash_index: TrashIndex,
    trash_dir: PathBuf,
    index_path: PathBuf,

    home: PathBuf,
    scan_rx: Option<Receiver<Target>>,
    scan_started: Option<std::time::Instant>,
}

impl AppState {
    pub fn new(
        home: PathBuf,
        config: Config,
        config_path: PathBuf,
        trash_index: TrashIndex,
        trash_dir: PathBuf,
        index_path: PathBuf,
    ) -> Self {
        AppState {
            view: View::Splash,
            selection: Selection::default(),
            marked: HashSet::new(),
            sort: Sort::default(),
            filter: Filter::default(),
            modal: Modal::None,
            scan: ScanProgress::default(),
            targets: Vec::new(),
            should_quit: false,
            config,
            config_path,
            trash_index,
            trash_dir,
            index_path,
            home,
            scan_rx: None,
            scan_started: None,
        }
    }

    /// The `$HOME`-equivalent base every adapter's fixed paths hang off, for display (the
    /// header's `scanned ~/ · ...` summary).
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Where `config.toml` lives, for the Path tree view's "open in `$EDITOR`" action, which
    /// needs the path itself (to hand to the editor) and reloads through [`Self::reload_config`]
    /// afterward rather than assuming the on-disk file didn't change underneath it.
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// Re-reads `config.toml` from disk (called after the Path tree view's "open in `$EDITOR`"
    /// action returns, since the user may have just hand-edited the keep-list) and re-applies it
    /// to already-scanned `targets` — otherwise a newly added keep-list pattern wouldn't take
    /// effect until the next full rescan. Returns a notice to surface if the reload hit a problem
    /// (mirrors [`crate::config::LoadResult`]'s convention: every failure mode degrades rather
    /// than erroring).
    pub fn reload_config(&mut self) -> Option<String> {
        let load = crate::config::load_or_init(&self.config_path);
        self.config = load.config;
        self.targets = crate::config::apply_keep_list(
            std::mem::take(&mut self.targets),
            &self.home,
            &self.config.keep_list,
        );
        self.clamp_selection();
        load.notice
    }

    // ---- scanning ----------------------------------------------------------------------------

    /// Kicks off a background scan (or rescan) across every built-in adapter, resetting scan
    /// state and returning to the splash view. Streamed results arrive via [`Self::poll_scan`].
    pub fn start_scan(&mut self) {
        self.view = View::Splash;
        self.targets.clear();
        self.marked.clear();
        self.scan = ScanProgress::default();
        self.scan_started = Some(std::time::Instant::now());
        let outcome = aikill_core::scan(aikill_core::all_adapters(), self.home.clone());
        self.scan_rx = Some(outcome.targets);
    }

    /// Drains whatever targets have arrived since the last poll (non-blocking), updating
    /// `scan.log`/`scan.pct`/`targets`. Auto-transitions off the splash once the scan completes
    /// the moment this notices the channel has closed (the design's ~500ms lingering-progress-bar
    /// delay is a rendering-loop timing concern for the future splash-screen ticket, not state).
    /// Returns whether anything changed, so a caller polling every frame knows whether to redraw.
    pub fn poll_scan(&mut self) -> bool {
        let Some(rx) = &self.scan_rx else {
            return false;
        };
        if let Some(started) = self.scan_started {
            self.scan.elapsed = started.elapsed();
        }
        let mut changed = false;
        loop {
            match rx.try_recv() {
                Ok(target) => {
                    self.scan.log.push((target.path.clone(), target.agent));
                    // Heuristic: approach 99% as more targets stream in, never claiming 100%
                    // until the channel actually closes (the true total is unknown upfront).
                    self.scan.pct = ((self.scan.log.len() as u32) * 3).min(99) as u8;
                    self.targets.push(target);
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.scan.finished = true;
                    self.scan.pct = 100;
                    if let Some(started) = self.scan_started {
                        self.scan.elapsed = started.elapsed();
                    }
                    self.scan_rx = None;
                    self.targets =
                        aikill_core::model::dedup_rules_files(std::mem::take(&mut self.targets));
                    self.targets = crate::config::apply_keep_list(
                        std::mem::take(&mut self.targets),
                        &self.home,
                        &self.config.keep_list,
                    );
                    // Only auto-navigate off the splash, per `design/README.md`'s "auto-
                    // transitions off the splash once the scan completes" — not off whatever view
                    // the user may have already switched to while the scan was still streaming in
                    // the background (`switch_view` doesn't gate on scan completion, so that's a
                    // reachable state). A real bug this ticket's own pty verification exposed:
                    // switching to Triage mid-scan snapped straight back to Scanner the instant
                    // the scan finished, discarding the user's navigation.
                    if self.view == View::Splash {
                        self.view = View::Scanner;
                    }
                    self.clamp_selection();
                    changed = true;
                    break;
                }
            }
        }
        changed
    }

    // ---- derived views over `targets` --------------------------------------------------------

    /// `targets` filtered and sorted per current state — what the flat-list views (Scanner, Path
    /// tree in v1) actually render/navigate.
    pub fn visible_targets(&self) -> Vec<&Target> {
        let mut visible: Vec<&Target> = self
            .targets
            .iter()
            .filter(|target| self.filter.matches(target))
            .collect();
        visible.sort_by(|a, b| {
            let ordering = match self.sort.field {
                SortField::Size => a.size_bytes.cmp(&b.size_bytes),
                SortField::Age => a.last_used.cmp(&b.last_used),
                SortField::Agent => a.agent.as_str().cmp(b.agent.as_str()),
            };
            match self.sort.dir {
                SortDir::Desc => ordering.reverse(),
                SortDir::Asc => ordering,
            }
        });
        visible
    }

    /// Every agent that found at least one target, in `AgentId`'s declared order — Triage's
    /// found-only card grid.
    pub fn agents_with_targets(&self) -> Vec<AgentId> {
        let mut seen = Vec::new();
        for agent in Self::all_agent_ids() {
            if self.targets.iter().any(|t| t.agent == agent) {
                seen.push(agent);
            }
        }
        seen
    }

    /// Every known agent in declared order — Agent split's sidebar, which (unlike Triage) lists
    /// every agent, not just found-only.
    pub fn all_agent_ids() -> Vec<AgentId> {
        aikill_core::all_adapters()
            .iter()
            .map(|adapter| adapter.agent_id())
            .collect()
    }

    /// `pub(crate)` rather than private: [Agent split](../../../.scratch/aikill/issues/41-ratatui-agent-split.md)
    /// renders straight off this (its per-agent list is deliberately this, not
    /// [`Self::visible_targets`] filtered by agent — unsorted, unfiltered, matching what
    /// [`Self::move_selection`]/[`Self::toggle_mark_selected`] already navigate).
    pub(crate) fn targets_for_agent(&self, agent: AgentId) -> Vec<&Target> {
        self.targets.iter().filter(|t| t.agent == agent).collect()
    }

    // ---- selection / navigation ---------------------------------------------------------------

    /// `1`-`5`: switch layout. No-op for a digit outside that range (there's no key that reaches
    /// the splash directly).
    pub fn switch_view(&mut self, digit: u8) {
        if let Some(view) = View::from_digit(digit) {
            self.view = view;
            self.clamp_selection();
        }
    }

    /// `↑`/`↓` (`k`/`j`): move the selection cursor for whichever list the current view shows.
    /// Bounded to that list's item count; a no-op on an empty list or on Overview, which has no
    /// selectable list.
    pub fn move_selection(&mut self, delta: isize) {
        match self.view {
            View::Scanner | View::PathTree => {
                let len = self.visible_targets().len();
                self.selection.list_index = move_bounded(self.selection.list_index, delta, len);
            }
            View::AgentSplit => {
                let agent = Self::all_agent_ids()
                    .get(self.selection.agent_index)
                    .copied();
                let len = agent.map(|a| self.targets_for_agent(a).len()).unwrap_or(0);
                self.selection.list_index = move_bounded(self.selection.list_index, delta, len);
            }
            View::Triage => {
                let agent = self
                    .agents_with_targets()
                    .get(self.selection.card_index)
                    .copied();
                let len = agent.map(|a| self.targets_for_agent(a).len()).unwrap_or(0);
                self.selection.list_index = move_bounded(self.selection.list_index, delta, len);
            }
            View::Splash | View::Overview => {}
        }
    }

    /// `←`/`→` (`h`/`l`): previous/next agent, only meaningful on Agent split and Triage.
    pub fn move_agent_selection(&mut self, delta: isize) {
        match self.view {
            View::AgentSplit => {
                let len = Self::all_agent_ids().len();
                self.selection.agent_index = move_bounded(self.selection.agent_index, delta, len);
                self.selection.list_index = 0;
            }
            View::Triage => {
                let len = self.agents_with_targets().len();
                self.selection.card_index = move_bounded(self.selection.card_index, delta, len);
                self.selection.list_index = 0;
            }
            _ => {}
        }
    }

    /// Mouse click support (the ratatui screen tickets' hit-test registry): sets the current
    /// view's list selection directly to a clicked row, clamped to whatever that view's list
    /// actually is — [`Self::visible_targets`] for Scanner/Path tree, but Agent split's own
    /// per-agent list (see [`Self::move_selection`]) for Agent split, matching
    /// [Agent split](../../../.scratch/aikill/issues/41-ratatui-agent-split.md)'s click-to-select
    /// list rows. `AppState` had no absolute-index setter before [Shared chrome + Splash +
    /// Scanner reference screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md)
    /// added this — [`Self::move_selection`] is relative-only.
    pub fn select_list_index(&mut self, index: usize) {
        let len = match self.view {
            View::AgentSplit => {
                let agent = Self::all_agent_ids()
                    .get(self.selection.agent_index)
                    .copied();
                agent.map(|a| self.targets_for_agent(a).len()).unwrap_or(0)
            }
            View::Triage => {
                let agent = self
                    .agents_with_targets()
                    .get(self.selection.card_index)
                    .copied();
                agent.map(|a| self.targets_for_agent(a).len()).unwrap_or(0)
            }
            _ => self.visible_targets().len(),
        };
        self.selection.list_index = clamp_index(index, len);
    }

    /// Agent split's sidebar click: selects an agent directly by its position in
    /// [`Self::all_agent_ids`] (mirrors [`Self::move_agent_selection`]'s `AgentSplit` arm,
    /// including its reset of `list_index` back to the top of the newly-selected agent's list).
    pub fn select_agent_index(&mut self, index: usize) {
        let len = Self::all_agent_ids().len();
        self.selection.agent_index = clamp_index(index, len);
        self.selection.list_index = 0;
    }

    /// Triage's card click: selects a card directly by its position in
    /// [`Self::agents_with_targets`] (found-only, unlike [`Self::select_agent_index`]'s full
    /// agent list) — mirrors [`Self::move_agent_selection`]'s `Triage` arm, including its reset
    /// of `list_index` back to the top of the newly-selected card's detail-strip list.
    pub fn select_card_index(&mut self, index: usize) {
        let len = self.agents_with_targets().len();
        self.selection.card_index = clamp_index(index, len);
        self.selection.list_index = 0;
    }

    /// Triage's card grid scrollbar track/thumb: jumps to the first (leftmost) card of grid `row`
    /// (`row_width` cards wide), per the mouse-scrollbar map's grouped-row rule — a drag/click
    /// landing on a row selects the first item in it. Delegates to
    /// [`Self::select_card_index`] for the clamp (a trailing partial row still resolves to the
    /// last real card) and the `list_index` reset.
    pub fn select_card_row(&mut self, row: usize, row_width: usize) {
        if row_width == 0 {
            return;
        }
        self.select_card_index(row * row_width);
    }

    /// Triage's card grid scrollbar arrows and wheel scroll: nudges the selection by one grid row
    /// (`row_width` cards), landing on that row's first (leftmost) card — matches the scrollbar's
    /// own row-windowed geometry (`total_rows`/`visible_rows` in `ui::scroll::window_offset`
    /// are rows, not cards), so a single nudge advances the window by one row the same way
    /// [`Self::move_selection`]'s `NudgeListIndex` advances a flat list by one item.
    pub fn nudge_card_row(&mut self, delta: isize, row_width: usize) {
        if row_width == 0 {
            return;
        }
        let len = self.agents_with_targets().len();
        let total_rows = len.div_ceil(row_width).max(1);
        let current_row = self.selection.card_index / row_width;
        let next_row = move_bounded(current_row, delta, total_rows);
        self.select_card_row(next_row, row_width);
    }

    /// Re-clamps every selection cursor to its view's current item count. Called after anything
    /// that can shrink a list: a view switch, a filter change, or a delete.
    fn clamp_selection(&mut self) {
        let visible_len = self.visible_targets().len();
        self.selection.list_index = clamp_index(self.selection.list_index, visible_len);
        self.selection.tree_index = clamp_index(self.selection.tree_index, visible_len);

        let agent_len = Self::all_agent_ids().len();
        self.selection.agent_index = clamp_index(self.selection.agent_index, agent_len);

        let card_len = self.agents_with_targets().len();
        self.selection.card_index = clamp_index(self.selection.card_index, card_len);
    }

    // ---- marking ------------------------------------------------------------------------------

    /// `space`: mark/unmark the selected path (Scanner/Path tree's `list_index`/`tree_index`, or
    /// Agent split's per-agent `list_index`).
    pub fn toggle_mark_selected(&mut self) {
        let id = match self.view {
            View::Scanner | View::PathTree => self
                .visible_targets()
                .get(self.selection.list_index)
                .map(|t| t.id.clone()),
            View::AgentSplit => {
                let agent = Self::all_agent_ids()
                    .get(self.selection.agent_index)
                    .copied();
                agent.and_then(|a| {
                    self.targets_for_agent(a)
                        .get(self.selection.list_index)
                        .map(|t| t.id.clone())
                })
            }
            View::Triage => {
                let agent = self
                    .agents_with_targets()
                    .get(self.selection.card_index)
                    .copied();
                agent.and_then(|a| {
                    self.targets_for_agent(a)
                        .get(self.selection.list_index)
                        .map(|t| t.id.clone())
                })
            }
            View::Splash | View::Overview => None,
        };
        if let Some(id) = id {
            if !self.marked.remove(&id) {
                self.marked.insert(id);
            }
        }
    }

    /// `a`: mark every currently visible (filtered) path tagged `Risk::Safe`.
    pub fn mark_all_safe(&mut self) {
        let ids: Vec<String> = self
            .visible_targets()
            .into_iter()
            .filter(|target| target.risk == Risk::Safe)
            .map(|target| target.id.clone())
            .collect();
        self.marked.extend(ids);
    }

    /// Path tree's `[C]`/`[S]` bulk actions: mark every currently visible path of a given `Kind`
    /// (caches/indexes = `Kind::Cache`, session transcripts = `Kind::Sessions`), regardless of
    /// `Risk` — mirrors [`Self::mark_all_safe`]'s pattern but by kind instead of risk. Not
    /// risk-gated because marking is never itself destructive; `confirm_delete` is what enforces
    /// protection.
    pub fn mark_all_by_kind(&mut self, kind: Kind) {
        let ids: Vec<String> = self
            .visible_targets()
            .into_iter()
            .filter(|target| target.kind == kind)
            .map(|target| target.id.clone())
            .collect();
        self.marked.extend(ids);
    }

    /// Path tree's `[O]` bulk action: mark every currently visible path whose owning project is
    /// confirmed or inferred orphaned (repo gone), at any [`aikill_core::Confidence`].
    pub fn mark_all_orphaned(&mut self) {
        let ids: Vec<String> = self
            .visible_targets()
            .into_iter()
            .filter(|target| matches!(target.orphaned, OrphanStatus::Orphaned { .. }))
            .map(|target| target.id.clone())
            .collect();
        self.marked.extend(ids);
    }

    /// `n`: clear every mark.
    pub fn clear_marks(&mut self) {
        self.marked.clear();
    }

    // ---- theme / accent -------------------------------------------------------------------------

    /// `t`: toggle dark/light, persisting immediately per `design/README.md`'s Interactions table.
    pub fn toggle_theme(&mut self) -> io::Result<()> {
        self.config.ui.theme = match self.config.ui.theme {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        };
        self.config.save(&self.config_path)
    }

    /// `T`: cycle indigo → teal → amber, persisting immediately.
    pub fn cycle_accent(&mut self) -> io::Result<()> {
        self.config.ui.accent = match self.config.ui.accent {
            Accent::Indigo => Accent::Teal,
            Accent::Teal => Accent::Amber,
            Accent::Amber => Accent::Indigo,
        };
        self.config.save(&self.config_path)
    }

    // ---- delete / modal flow -------------------------------------------------------------------

    /// `d`: open the delete confirmation. A no-op when nothing is marked, per
    /// `design/README.md`'s Interactions table.
    pub fn open_delete_confirm(&mut self) {
        if !self.marked.is_empty() {
            self.modal = Modal::Confirm;
        }
    }

    /// `?`: open the help modal.
    pub fn open_help(&mut self) {
        self.modal = Modal::Help;
    }

    /// `q` with no modal open: open the quit-confirmation modal.
    pub fn open_quit_confirm(&mut self) {
        self.modal = Modal::Quit;
    }

    /// `esc`: closes whatever modal is open (a no-op with no modal). Also cancels filter-editing.
    pub fn close_modal(&mut self) {
        self.modal = Modal::None;
    }

    /// `enter` on the confirm-delete modal: moves every deletable marked target to the trash,
    /// mirroring the headless CLI's default (non-`--force`) protection — `Risk::Keep` and
    /// `Risk::Review` both stay protected; only `Risk::Safe` marks actually move. Deleted targets
    /// are removed from `targets`/`marked`; the `TrashIndex` is updated and persisted. Populates
    /// the `Deleting` modal with the final line-by-line report — the ~220ms streaming animation
    /// the mock shows is a rendering-loop concern for the future modal-rendering ticket, not
    /// state, so this reports the whole batch as already `done`.
    pub fn confirm_delete(&mut self) -> DeleteOutcome {
        let mut outcome = DeleteOutcome::default();
        let mut lines = Vec::new();
        let marked_ids: Vec<String> = self.marked.iter().cloned().collect();
        let mut deleted_ids = Vec::new();

        for id in &marked_ids {
            let Some(target) = self.targets.iter().find(|t| &t.id == id) else {
                continue;
            };
            if matches!(target.risk, Risk::Keep | Risk::Review) {
                continue;
            }
            match trash::move_to_trash(target, &self.trash_dir, &self.trash_index.items) {
                Ok(item) => {
                    lines.push(format!(
                        "trashed {} ({} bytes)",
                        item.original_path.display(),
                        item.size_bytes
                    ));
                    outcome.freed_bytes += item.size_bytes;
                    outcome.deleted_count += 1;
                    self.trash_index.items.push(item);
                    deleted_ids.push(id.clone());
                }
                Err(err) => {
                    lines.push(format!("failed {}: {err}", target.path.display()));
                    outcome.error_count += 1;
                }
            }
        }

        for id in &deleted_ids {
            self.targets.retain(|t| &t.id != id);
            self.marked.remove(id);
        }

        let index_notice = self
            .trash_index
            .save(&self.index_path)
            .err()
            .map(|err| format!("could not save trash index: {err}"));
        if let Some(notice) = index_notice {
            lines.push(notice);
        } else {
            lines.push("index updated".to_string());
        }

        self.clamp_selection();
        self.modal = Modal::Deleting {
            lines,
            done: true,
            freed_bytes: outcome.freed_bytes,
            deleted_count: outcome.deleted_count,
            error_count: outcome.error_count,
        };
        outcome
    }

    // ---- filter ---------------------------------------------------------------------------------

    /// `/`: enter filter-editing mode.
    pub fn start_filter_edit(&mut self) {
        self.filter.start_editing();
    }

    pub fn filter_push_char(&mut self, c: char) {
        if self.filter.editing {
            self.filter.push_char(c);
            self.clamp_selection();
        }
    }

    pub fn filter_backspace(&mut self) {
        if self.filter.editing {
            self.filter.backspace();
            self.clamp_selection();
        }
    }

    /// `enter` while editing the filter: keep the query, stop capturing keystrokes.
    pub fn filter_commit(&mut self) {
        self.filter.commit();
    }

    /// `esc` while editing the filter: clear it entirely.
    pub fn filter_clear(&mut self) {
        self.filter.clear();
        self.clamp_selection();
    }

    // ---- top-level key dispatch -----------------------------------------------------------------

    /// Routes one key event per `design/README.md`'s Interactions & Behavior table. This is the
    /// single entry point the real (rendering) event loop calls; every other method above is
    /// exposed individually so tests can exercise transitions directly without going through key
    /// codes. Returns an `io::Result` since theme/accent toggles and deletes can fail to persist —
    /// callers should surface `Err` as a notice, not treat it as fatal.
    pub fn handle_key(&mut self, key: KeyCode) -> io::Result<()> {
        if self.filter.editing {
            match key {
                KeyCode::Enter => self.filter_commit(),
                KeyCode::Esc => self.filter_clear(),
                KeyCode::Backspace => self.filter_backspace(),
                KeyCode::Char(c) => self.filter_push_char(c),
                _ => {}
            }
            return Ok(());
        }

        match &self.modal {
            Modal::None => self.handle_key_no_modal(key)?,
            Modal::Confirm => match key {
                KeyCode::Enter => {
                    self.confirm_delete();
                }
                KeyCode::Esc => self.close_modal(),
                _ => {}
            },
            Modal::Deleting { done, .. } => {
                if *done && key == KeyCode::Esc {
                    self.close_modal();
                }
            }
            Modal::Help => {
                if matches!(key, KeyCode::Esc | KeyCode::Char('q')) {
                    self.close_modal();
                }
            }
            Modal::Quit => match key {
                KeyCode::Char('q') => self.should_quit = true,
                KeyCode::Esc => self.close_modal(),
                _ => {}
            },
        }
        Ok(())
    }

    fn handle_key_no_modal(&mut self, key: KeyCode) -> io::Result<()> {
        match key {
            KeyCode::Char(c @ '1'..='5') => self.switch_view(c as u8 - b'0'),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Left | KeyCode::Char('h') => self.move_agent_selection(-1),
            KeyCode::Right | KeyCode::Char('l') => self.move_agent_selection(1),
            KeyCode::Char(' ') => self.toggle_mark_selected(),
            KeyCode::Char('a') => self.mark_all_safe(),
            KeyCode::Char('n') => self.clear_marks(),
            KeyCode::Char('d') => self.open_delete_confirm(),
            KeyCode::Char('s') => self.sort.cycle_field(),
            KeyCode::Char('S') => self.sort.flip_dir(),
            KeyCode::Char('/') => self.start_filter_edit(),
            KeyCode::Char('r') => self.start_scan(),
            KeyCode::Char('t') => self.toggle_theme()?,
            KeyCode::Char('T') => self.cycle_accent()?,
            KeyCode::Char('?') => self.open_help(),
            KeyCode::Char('q') => self.open_quit_confirm(),
            _ => {}
        }
        Ok(())
    }
}

fn clamp_index(index: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        index.min(len - 1)
    }
}

fn move_bounded(index: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let next = index as isize + delta;
    next.clamp(0, len as isize - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use aikill_core::{Kind, OrphanStatus};
    use std::fs;
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::SystemTime;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("aikill-app-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn target(agent: AgentId, path: &str, risk: Risk, size_bytes: u64) -> Target {
        Target::new(
            agent,
            PathBuf::from(path),
            Kind::Cache,
            size_bytes,
            1,
            SystemTime::now(),
            risk,
            OrphanStatus::NotApplicable,
            "test fixture",
        )
    }

    fn fixture_state(dir: &Path) -> AppState {
        AppState::new(
            dir.to_path_buf(),
            Config::default(),
            dir.join("config.toml"),
            TrashIndex::default(),
            dir.join("trash"),
            dir.join("index.json"),
        )
    }

    #[test]
    fn toggle_mark_selected_marks_then_unmarks() {
        let dir = unique_temp_dir("mark-toggle");
        let mut state = fixture_state(&dir);
        state.targets = vec![target(AgentId::Claude, "/a", Risk::Safe, 10)];
        state.view = View::Scanner;

        state.toggle_mark_selected();
        assert_eq!(state.marked.len(), 1);

        state.toggle_mark_selected();
        assert!(state.marked.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mark_all_safe_only_marks_safe_and_respects_filter() {
        let dir = unique_temp_dir("mark-all-safe");
        let mut state = fixture_state(&dir);
        state.targets = vec![
            target(AgentId::Claude, "/safe-a", Risk::Safe, 10),
            target(AgentId::Claude, "/review-a", Risk::Review, 10),
            target(AgentId::Codex, "/safe-codex", Risk::Safe, 10),
        ];
        state.filter = Filter {
            active: true,
            editing: false,
            query: "claude".to_string(),
        };

        state.mark_all_safe();

        assert_eq!(state.marked.len(), 1);
        let id = &state.targets[0].id;
        assert!(state.marked.contains(id));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mark_all_by_kind_marks_only_matching_kind() {
        let dir = unique_temp_dir("mark-all-kind");
        let mut state = fixture_state(&dir);
        let cache = Target::new(
            AgentId::Claude,
            PathBuf::from("/cache"),
            Kind::Cache,
            10,
            1,
            SystemTime::now(),
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "test",
        );
        let sessions = Target::new(
            AgentId::Claude,
            PathBuf::from("/sessions"),
            Kind::Sessions,
            10,
            1,
            SystemTime::now(),
            Risk::Review,
            OrphanStatus::NotApplicable,
            "test",
        );
        let cache_id = cache.id.clone();
        state.targets = vec![cache, sessions];

        state.mark_all_by_kind(Kind::Cache);

        assert_eq!(state.marked.len(), 1);
        assert!(state.marked.contains(&cache_id));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mark_all_orphaned_marks_only_orphaned_targets() {
        let dir = unique_temp_dir("mark-all-orphaned");
        let mut state = fixture_state(&dir);
        let orphaned = Target::new(
            AgentId::Claude,
            PathBuf::from("/orphaned"),
            Kind::Sessions,
            10,
            1,
            SystemTime::now(),
            Risk::Review,
            OrphanStatus::Orphaned {
                confidence: aikill_core::Confidence::Confirmed,
            },
            "test",
        );
        let not_orphaned = Target::new(
            AgentId::Claude,
            PathBuf::from("/not-orphaned"),
            Kind::Sessions,
            10,
            1,
            SystemTime::now(),
            Risk::Review,
            OrphanStatus::NotOrphaned,
            "test",
        );
        let unknown = Target::new(
            AgentId::Claude,
            PathBuf::from("/unknown"),
            Kind::Sessions,
            10,
            1,
            SystemTime::now(),
            Risk::Review,
            OrphanStatus::Unknown,
            "test",
        );
        let orphaned_id = orphaned.id.clone();
        state.targets = vec![orphaned, not_orphaned, unknown];

        state.mark_all_orphaned();

        assert_eq!(state.marked.len(), 1);
        assert!(state.marked.contains(&orphaned_id));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reload_config_reapplies_keep_list_to_existing_targets() {
        let dir = unique_temp_dir("reload-config");
        let mut state = fixture_state(&dir);
        let t = target(
            AgentId::Claude,
            dir.join("secret").to_str().unwrap(),
            Risk::Safe,
            10,
        );
        state.targets = vec![t];

        let config = Config {
            keep_list: vec!["secret".to_string()],
            ..Config::default()
        };
        config.save(&state.config_path).unwrap();

        let notice = state.reload_config();

        assert!(notice.is_none());
        assert_eq!(state.config.keep_list, vec!["secret".to_string()]);
        assert_eq!(state.targets[0].risk, Risk::Keep);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_path_matches_constructor_argument() {
        let dir = unique_temp_dir("config-path-getter");
        let state = fixture_state(&dir);

        assert_eq!(state.config_path(), dir.join("config.toml"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_marks_empties_the_set() {
        let dir = unique_temp_dir("clear-marks");
        let mut state = fixture_state(&dir);
        state.marked.insert("x".to_string());
        state.marked.insert("y".to_string());

        state.clear_marks();

        assert!(state.marked.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sort_cycle_field_wraps_size_age_agent() {
        let mut sort = Sort::default();
        assert_eq!(sort.field, SortField::Size);
        sort.cycle_field();
        assert_eq!(sort.field, SortField::Age);
        sort.cycle_field();
        assert_eq!(sort.field, SortField::Agent);
        sort.cycle_field();
        assert_eq!(sort.field, SortField::Size);
    }

    #[test]
    fn sort_flip_dir_toggles() {
        let mut sort = Sort::default();
        assert_eq!(sort.dir, SortDir::Desc);
        sort.flip_dir();
        assert_eq!(sort.dir, SortDir::Asc);
        sort.flip_dir();
        assert_eq!(sort.dir, SortDir::Desc);
    }

    #[test]
    fn visible_targets_sorts_by_size_desc_by_default() {
        let dir = unique_temp_dir("sort-size");
        let mut state = fixture_state(&dir);
        state.targets = vec![
            target(AgentId::Claude, "/small", Risk::Safe, 10),
            target(AgentId::Claude, "/big", Risk::Safe, 1000),
        ];

        let visible = state.visible_targets();

        assert_eq!(visible[0].path, PathBuf::from("/big"));
        assert_eq!(visible[1].path, PathBuf::from("/small"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn filter_matches_case_insensitively_across_fields() {
        let filter = Filter {
            active: true,
            editing: false,
            query: "CLAUDE".to_string(),
        };
        let t = target(AgentId::Claude, "/x/cache", Risk::Safe, 10);
        assert!(filter.matches(&t));

        let filter = Filter {
            active: true,
            editing: false,
            query: "nonexistent".to_string(),
        };
        assert!(!filter.matches(&t));
    }

    #[test]
    fn filter_inactive_matches_everything() {
        let filter = Filter::default();
        let t = target(AgentId::Claude, "/x/cache", Risk::Safe, 10);
        assert!(filter.matches(&t));
    }

    #[test]
    fn filter_edit_flow_start_type_commit() {
        let dir = unique_temp_dir("filter-flow");
        let mut state = fixture_state(&dir);

        state.handle_key(KeyCode::Char('/')).unwrap();
        assert!(state.filter.editing);
        assert!(state.filter.active);

        state.handle_key(KeyCode::Char('c')).unwrap();
        state.handle_key(KeyCode::Char('l')).unwrap();
        assert_eq!(state.filter.query, "cl");

        state.handle_key(KeyCode::Enter).unwrap();
        assert!(!state.filter.editing);
        assert!(state.filter.active);
        assert_eq!(state.filter.query, "cl");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn filter_edit_esc_clears_everything() {
        let dir = unique_temp_dir("filter-esc");
        let mut state = fixture_state(&dir);

        state.handle_key(KeyCode::Char('/')).unwrap();
        state.handle_key(KeyCode::Char('x')).unwrap();
        state.handle_key(KeyCode::Esc).unwrap();

        assert!(!state.filter.editing);
        assert!(!state.filter.active);
        assert!(state.filter.query.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn switch_view_changes_view_and_clamps_selection() {
        let dir = unique_temp_dir("switch-view");
        let mut state = fixture_state(&dir);
        state.targets = vec![target(AgentId::Claude, "/a", Risk::Safe, 10)];
        state.selection.list_index = 5;

        state.switch_view(1);

        assert_eq!(state.view, View::Scanner);
        assert_eq!(state.selection.list_index, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn switch_view_ignores_out_of_range_digits() {
        let dir = unique_temp_dir("switch-view-oob");
        let mut state = fixture_state(&dir);
        state.view = View::Scanner;

        state.switch_view(9);

        assert_eq!(state.view, View::Scanner);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_selection_bounded_on_scanner_view() {
        let dir = unique_temp_dir("move-sel-scanner");
        let mut state = fixture_state(&dir);
        state.view = View::Scanner;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Claude, "/b", Risk::Safe, 20),
        ];

        state.move_selection(1);
        assert_eq!(state.selection.list_index, 1);
        state.move_selection(1);
        assert_eq!(state.selection.list_index, 1, "must not exceed last index");
        state.move_selection(-5);
        assert_eq!(state.selection.list_index, 0, "must not go below zero");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_selection_noop_on_overview() {
        let dir = unique_temp_dir("move-sel-overview");
        let mut state = fixture_state(&dir);
        state.view = View::Overview;
        state.targets = vec![target(AgentId::Claude, "/a", Risk::Safe, 10)];

        state.move_selection(1);

        assert_eq!(state.selection.list_index, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_agent_selection_bounded_on_agent_split() {
        let dir = unique_temp_dir("move-agent-sel");
        let mut state = fixture_state(&dir);
        state.view = View::AgentSplit;
        let total_agents = AppState::all_agent_ids().len();

        state.move_agent_selection(-1);
        assert_eq!(state.selection.agent_index, 0, "must not go below zero");

        state.move_agent_selection(1);
        assert_eq!(state.selection.agent_index, 1);

        for _ in 0..total_agents + 5 {
            state.move_agent_selection(1);
        }
        assert_eq!(state.selection.agent_index, total_agents - 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_agent_selection_bounded_on_triage_found_only() {
        let dir = unique_temp_dir("move-agent-sel-triage");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Codex, "/b", Risk::Safe, 10),
        ];

        state.move_agent_selection(1);
        assert_eq!(state.selection.card_index, 1);
        state.move_agent_selection(1);
        assert_eq!(state.selection.card_index, 1, "only 2 agents found");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_selection_bounded_on_triage_view() {
        let dir = unique_temp_dir("move-sel-triage");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Claude, "/b", Risk::Safe, 20),
            target(AgentId::Codex, "/c", Risk::Safe, 10),
        ];
        state.selection.card_index = 0; // Claude, 2 targets

        state.move_selection(1);
        assert_eq!(state.selection.list_index, 1);
        state.move_selection(1);
        assert_eq!(
            state.selection.list_index, 1,
            "must not exceed Claude's 2 targets"
        );

        state.selection.card_index = 1; // Codex, 1 target
        state.selection.list_index = 0;
        state.move_selection(1);
        assert_eq!(
            state.selection.list_index, 0,
            "must not exceed Codex's 1 target"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn select_card_index_resets_list_index() {
        let dir = unique_temp_dir("select-card-index");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Codex, "/b", Risk::Safe, 10),
        ];
        state.selection.list_index = 1;

        state.select_card_index(1);

        assert_eq!(state.selection.card_index, 1);
        assert_eq!(state.selection.list_index, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn select_card_index_clamps_to_found_agents_len() {
        let dir = unique_temp_dir("select-card-index-clamp");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![target(AgentId::Claude, "/a", Risk::Safe, 10)];

        state.select_card_index(9);

        assert_eq!(state.selection.card_index, 0, "only 1 agent found");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn select_card_row_selects_the_rows_first_card() {
        let dir = unique_temp_dir("select-card-row");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Codex, "/b", Risk::Safe, 10),
            target(AgentId::Copilot, "/c", Risk::Safe, 10),
            target(AgentId::Cursor, "/d", Risk::Safe, 10),
            target(AgentId::Gemini, "/e", Risk::Safe, 10),
        ];
        state.selection.list_index = 3; // any stale value — must reset

        state.select_card_row(1, 2); // row 1 of a 2-wide grid: cards [2, 3]

        assert_eq!(state.selection.card_index, 2);
        assert_eq!(state.selection.list_index, 0);

        state.select_card_row(2, 2); // row 2 is the partial trailing row: card [4] only

        assert_eq!(
            state.selection.card_index, 4,
            "row*row_width past the last card clamps to it"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nudge_card_row_moves_by_one_row_and_clamps_at_the_edges() {
        let dir = unique_temp_dir("nudge-card-row");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Codex, "/b", Risk::Safe, 10),
            target(AgentId::Copilot, "/c", Risk::Safe, 10),
            target(AgentId::Cursor, "/d", Risk::Safe, 10),
            target(AgentId::Gemini, "/e", Risk::Safe, 10),
        ];
        state.selection.card_index = 0; // row 0

        state.nudge_card_row(1, 2);
        assert_eq!(state.selection.card_index, 2, "row 0 -> row 1's first card");

        state.nudge_card_row(1, 2);
        assert_eq!(
            state.selection.card_index, 4,
            "row 1 -> row 2 (the partial trailing row)"
        );

        state.nudge_card_row(1, 2);
        assert_eq!(state.selection.card_index, 4, "already at the last row");

        state.nudge_card_row(-5, 2);
        assert_eq!(state.selection.card_index, 0, "clamps at the first row");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_mark_selected_on_triage_view() {
        let dir = unique_temp_dir("mark-toggle-triage");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        let a = target(AgentId::Claude, "/a", Risk::Safe, 10);
        let b = target(AgentId::Codex, "/b", Risk::Safe, 10);
        let a_id = a.id.clone();
        state.targets = vec![a, b];
        state.selection.card_index = 1; // Codex
        state.selection.list_index = 0;

        state.toggle_mark_selected();

        assert_eq!(state.marked.len(), 1);
        assert!(!state.marked.contains(&a_id), "must mark Codex, not Claude");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_agent_selection_resets_list_index_on_triage() {
        let dir = unique_temp_dir("move-agent-sel-triage-reset");
        let mut state = fixture_state(&dir);
        state.view = View::Triage;
        state.targets = vec![
            target(AgentId::Claude, "/a", Risk::Safe, 10),
            target(AgentId::Codex, "/b", Risk::Safe, 10),
        ];
        state.selection.list_index = 1;

        state.move_agent_selection(1);

        assert_eq!(state.selection.card_index, 1);
        assert_eq!(state.selection.list_index, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_theme_persists_immediately() {
        let dir = unique_temp_dir("toggle-theme");
        let mut state = fixture_state(&dir);
        assert_eq!(state.config.ui.theme, Theme::Dark);

        state.toggle_theme().unwrap();

        assert_eq!(state.config.ui.theme, Theme::Light);
        let saved = fs::read_to_string(dir.join("config.toml")).unwrap();
        assert!(saved.contains("light"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cycle_accent_persists_and_wraps() {
        let dir = unique_temp_dir("cycle-accent");
        let mut state = fixture_state(&dir);

        state.cycle_accent().unwrap();
        assert_eq!(state.config.ui.accent, Accent::Teal);
        state.cycle_accent().unwrap();
        assert_eq!(state.config.ui.accent, Accent::Amber);
        state.cycle_accent().unwrap();
        assert_eq!(state.config.ui.accent, Accent::Indigo);

        let saved = fs::read_to_string(dir.join("config.toml")).unwrap();
        assert!(saved.contains("indigo"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_delete_confirm_noop_when_nothing_marked() {
        let dir = unique_temp_dir("delete-noop");
        let mut state = fixture_state(&dir);

        state.open_delete_confirm();

        assert!(matches!(state.modal, Modal::None));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn confirm_delete_moves_safe_targets_and_updates_trash_index() {
        let dir = unique_temp_dir("delete-safe");
        let source = dir.join("cache-dir");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("f.txt"), b"data").unwrap();

        let mut state = fixture_state(&dir);
        let t = target(AgentId::Claude, source.to_str().unwrap(), Risk::Safe, 1024);
        let id = t.id.clone();
        state.targets = vec![t];
        state.marked.insert(id.clone());

        state.open_delete_confirm();
        assert!(matches!(state.modal, Modal::Confirm));

        let outcome = state.confirm_delete();

        assert_eq!(outcome.deleted_count, 1);
        assert_eq!(outcome.error_count, 0);
        assert!(!source.exists());
        assert!(state.targets.is_empty());
        assert!(state.marked.is_empty());
        assert_eq!(state.trash_index.items.len(), 1);
        assert!(matches!(state.modal, Modal::Deleting { done: true, .. }));

        let saved_index = fs::read_to_string(dir.join("index.json")).unwrap();
        assert!(saved_index.contains(&id.split('-').next().unwrap().to_string()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn confirm_delete_leaves_review_and_keep_targets_alone() {
        let dir = unique_temp_dir("delete-protected");
        let mut state = fixture_state(&dir);
        let review = target(AgentId::Claude, "/review-path", Risk::Review, 10);
        let keep = target(AgentId::Claude, "/keep-path", Risk::Keep, 10);
        state.marked.insert(review.id.clone());
        state.marked.insert(keep.id.clone());
        state.targets = vec![review, keep];

        let outcome = state.confirm_delete();

        assert_eq!(outcome.deleted_count, 0);
        assert_eq!(state.targets.len(), 2, "protected targets are untouched");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn confirm_delete_via_confirm_modal_enter_key() {
        let dir = unique_temp_dir("delete-via-key");
        let source = dir.join("cache-dir");
        fs::create_dir_all(&source).unwrap();

        let mut state = fixture_state(&dir);
        let t = target(AgentId::Claude, source.to_str().unwrap(), Risk::Safe, 10);
        state.targets = vec![t.clone()];
        state.marked.insert(t.id.clone());
        state.modal = Modal::Confirm;

        state.handle_key(KeyCode::Enter).unwrap();

        assert!(matches!(state.modal, Modal::Deleting { done: true, .. }));
        assert!(!source.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn confirm_modal_esc_cancels_without_deleting() {
        let dir = unique_temp_dir("delete-cancel");
        let mut state = fixture_state(&dir);
        let t = target(AgentId::Claude, "/x", Risk::Safe, 10);
        state.targets = vec![t.clone()];
        state.marked.insert(t.id.clone());
        state.modal = Modal::Confirm;

        state.handle_key(KeyCode::Esc).unwrap();

        assert!(matches!(state.modal, Modal::None));
        assert_eq!(state.targets.len(), 1, "nothing deleted on cancel");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn quit_modal_flow_open_then_confirm() {
        let dir = unique_temp_dir("quit-flow");
        let mut state = fixture_state(&dir);

        state.handle_key(KeyCode::Char('q')).unwrap();
        assert!(matches!(state.modal, Modal::Quit));
        assert!(!state.should_quit);

        state.handle_key(KeyCode::Char('q')).unwrap();
        assert!(state.should_quit);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn quit_modal_esc_stays() {
        let dir = unique_temp_dir("quit-stay");
        let mut state = fixture_state(&dir);
        state.modal = Modal::Quit;

        state.handle_key(KeyCode::Esc).unwrap();

        assert!(matches!(state.modal, Modal::None));
        assert!(!state.should_quit);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn help_modal_opens_and_any_close_key_closes_it() {
        let dir = unique_temp_dir("help-modal");
        let mut state = fixture_state(&dir);

        state.handle_key(KeyCode::Char('?')).unwrap();
        assert!(matches!(state.modal, Modal::Help));

        state.handle_key(KeyCode::Esc).unwrap();
        assert!(matches!(state.modal, Modal::None));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn poll_scan_streams_targets_and_finishes_on_disconnect() {
        let dir = unique_temp_dir("poll-scan");
        let mut state = fixture_state(&dir);
        let (tx, rx) = mpsc::channel();
        state.scan_rx = Some(rx);
        state.view = View::Splash;

        tx.send(target(AgentId::Claude, "/a", Risk::Safe, 10))
            .unwrap();
        tx.send(target(AgentId::Codex, "/b", Risk::Safe, 10))
            .unwrap();

        let changed = state.poll_scan();
        assert!(changed);
        assert_eq!(state.targets.len(), 2);
        assert_eq!(state.scan.log.len(), 2);
        assert!(!state.scan.finished);
        assert_eq!(state.view, View::Splash);

        drop(tx);
        let changed = state.poll_scan();
        assert!(changed);
        assert!(state.scan.finished);
        assert_eq!(state.scan.pct, 100);
        assert_eq!(state.view, View::Scanner);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn poll_scan_finishing_does_not_clobber_a_view_the_user_already_switched_to() {
        let dir = unique_temp_dir("poll-scan-preserves-view");
        let mut state = fixture_state(&dir);
        let (tx, rx) = mpsc::channel();
        state.scan_rx = Some(rx);
        state.view = View::Splash;

        tx.send(target(AgentId::Claude, "/a", Risk::Safe, 10))
            .unwrap();
        state.poll_scan();

        // The user switches to Triage while the scan is still streaming in the background —
        // `switch_view` doesn't gate on scan completion, so this is reachable.
        state.switch_view(5);
        assert_eq!(state.view, View::Triage);

        drop(tx);
        state.poll_scan();

        assert!(state.scan.finished);
        assert_eq!(
            state.view,
            View::Triage,
            "scan completion must not override navigation away from the splash"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn poll_scan_returns_false_when_no_scan_running() {
        let dir = unique_temp_dir("poll-scan-idle");
        let mut state = fixture_state(&dir);

        let changed = state.poll_scan();

        assert!(!changed);
        let _ = fs::remove_dir_all(&dir);
    }
}

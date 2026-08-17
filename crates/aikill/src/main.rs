use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use aikill_core::{AgentId, Risk, Target};
use clap::{Args, Parser, Subcommand};
use serde::Serialize;
use time::OffsetDateTime;

mod app;
mod config;
#[cfg(test)]
mod test_fixtures;
mod theme;
mod trash;
mod ui;

/// Scan, size, triage, and safely delete leftover state from AI coding agents.
#[derive(Parser)]
#[command(name = "aikill", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Override the $HOME-equivalent base every adapter's fixed paths hang off, plus where
    /// ~/.aikill/config.toml, ~/.aikill/trash and ~/.aikill/index.json live. Advanced/testing use
    /// (fixture home dirs, another user's home on a shared machine) — not a free-form scan root.
    /// Global: works before or after `restore`.
    #[arg(long, value_name = "PATH", global = true)]
    root: Option<PathBuf>,

    #[command(flatten)]
    scan: ScanOpts,
}

#[derive(Subcommand)]
enum Command {
    /// Restore items from ~/.aikill/trash.
    Restore(RestoreArgs),
}

/// Selection, action, and output flags shared by the root command's headless scan/delete path.
///
/// Presence of any of `safe`/`yes`/`older_than`/`json`/`agent`/`force`/`purge` triggers headless
/// mode (TTY-independent); `root`/`config` are option-modifiers only and never trigger it on
/// their own, per [CLI & headless surface](../../../.scratch/aikill/issues/10-cli-headless-surface.md).
#[derive(Args, Default)]
struct ScanOpts {
    /// Restrict candidates to Risk::Safe.
    #[arg(long)]
    safe: bool,

    /// Only include targets last used more than this long ago (e.g. 30d, 4w, 1y).
    #[arg(long, value_name = "Nd|Nw|Ny")]
    older_than: Option<String>,

    /// Restrict to these agents (repeatable: --agent claude --agent codex, or comma-separated:
    /// --agent claude,codex).
    #[arg(long, value_delimiter = ',', value_parser = parse_agent_id)]
    agent: Vec<AgentId>,

    /// Alternate config.toml path.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Actually execute the plan. Without it, headless mode prints the plan and exits 0 — an
    /// implicit dry run, not an error.
    #[arg(long)]
    yes: bool,

    /// Bypass the trash (permanent delete) and widen headless deletion to Risk::Review targets.
    /// Risk::Keep stays undeletable regardless.
    #[arg(long)]
    force: bool,

    /// Alias for --force — bypasses the trash and widens deletion to Risk::Review targets.
    #[arg(long)]
    purge: bool,

    /// Dump JSON instead of human-formatted output.
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct RestoreArgs {
    /// Trash item id to restore. Omit with --all to restore everything, or omit both to open the
    /// interactive picker (not implemented outside a TTY UI yet).
    id: Option<String>,

    /// Restore every item currently in the trash.
    #[arg(long)]
    all: bool,

    /// List trash contents (id, original path, trashed-at, size, days-remaining) instead of
    /// restoring.
    #[arg(long)]
    list: bool,

    /// Dump JSON instead of human-formatted output.
    #[arg(long)]
    json: bool,

    /// Actually restore. Without it, an id/--all restore prints a dry-run plan and exits 0.
    #[arg(long)]
    yes: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Restore(args)) => run_restore(args, cli.root),
        None => run_scan(cli.scan, cli.root),
    }
}

fn is_headless(opts: &ScanOpts) -> bool {
    opts.safe
        || opts.yes
        || opts.older_than.is_some()
        || opts.json
        || !opts.agent.is_empty()
        || opts.force
        || opts.purge
}

fn run_scan(opts: ScanOpts, root: Option<PathBuf>) -> ExitCode {
    if !is_headless(&opts) {
        return run_interactive(root);
    }

    let older_than = match opts.older_than.as_deref().map(parse_older_than).transpose() {
        Ok(duration) => duration,
        Err(err) => {
            eprintln!("aikill: {err}");
            return ExitCode::from(1);
        }
    };

    let home = root.unwrap_or_else(home_dir);
    let config_path = opts
        .config
        .clone()
        .unwrap_or_else(|| config::default_path(&home));
    let config_load = config::load_or_init(&config_path);
    if let Some(notice) = config_load.notice {
        eprintln!("{notice}");
    }
    let cfg = config_load.config;

    let mut index = run_retention_sweep(&home);

    let outcome = aikill_core::scan(aikill_core::all_adapters(), home.clone());
    let targets: Vec<Target> = outcome.targets.iter().collect();
    let scan_errors = outcome.errors();
    for (agent, err) in &scan_errors {
        eprintln!("aikill: {agent} scan failed: {err}");
    }

    let targets = aikill_core::model::dedup_rules_files(targets);
    let targets = config::apply_keep_list(targets, &home, &cfg.keep_list);
    let now = SystemTime::now();
    let candidates = filter_targets(targets, &opts, older_than, now);

    if !opts.yes {
        print_plan(&candidates, opts.json);
        return if scan_errors.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }

    let bypass = opts.force || opts.purge;
    let trash_dir = trash::default_trash_dir(&home);
    let index_path = trash::default_index_path(&home);
    let mut executed = Vec::with_capacity(candidates.len());
    let mut freed_bytes = 0u64;
    let mut deleted_count = 0u64;
    let mut error_count = 0u64;

    for target in candidates {
        let protected = target.risk == Risk::Keep || (target.risk == Risk::Review && !bypass);
        let (deleted, error) = if protected {
            (false, None)
        } else if bypass {
            match delete_permanently(&target.path) {
                Ok(()) => (true, None),
                Err(err) => (false, Some(err.to_string())),
            }
        } else {
            match trash::move_to_trash(&target, &trash_dir, &index.items) {
                Ok(item) => {
                    index.items.push(item);
                    (true, None)
                }
                Err(err) => (false, Some(err.to_string())),
            }
        };
        if deleted {
            freed_bytes += target.size_bytes;
            deleted_count += 1;
        }
        if error.is_some() {
            error_count += 1;
        }
        executed.push(ExecutedTarget {
            target,
            deleted,
            error,
        });
    }

    if let Err(err) = index.save(&index_path) {
        eprintln!("aikill: could not save trash index after delete: {err}");
    }

    print_executed(executed, freed_bytes, deleted_count, error_count, opts.json);

    if !scan_errors.is_empty() {
        ExitCode::from(2)
    } else if error_count > 0 {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    }
}

/// Interactive entry point: loads config, runs the Retention Sweep, starts the first scan, then
/// drives [`app::AppState`] through a real terminal event loop. The loop itself is a skeleton — it
/// renders one placeholder status line, not any of `design/README.md`'s five layouts/splash/modals
/// (those are the ratatui screen tickets, still fog); its job is to prove `AppState`'s
/// event-handling wiring end to end (scan streaming, key dispatch, theme/accent persistence,
/// delete-to-trash) with a real terminal, not to be the finished UI.
fn run_interactive(root: Option<PathBuf>) -> ExitCode {
    let home = root.unwrap_or_else(home_dir);
    let config_path = config::default_path(&home);
    let config_load = config::load_or_init(&config_path);
    if let Some(notice) = config_load.notice {
        eprintln!("{notice}");
    }

    let index = run_retention_sweep(&home);
    let trash_dir = trash::default_trash_dir(&home);
    let index_path = trash::default_index_path(&home);

    let mut state = app::AppState::new(
        home,
        config_load.config,
        config_path,
        index,
        trash_dir,
        index_path,
    );
    state.start_scan();

    match run_event_loop(&mut state) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("aikill: {err}");
            ExitCode::from(2)
        }
    }
}

fn run_event_loop(state: &mut app::AppState) -> io::Result<()> {
    crossterm::terminal::enable_raw_mode()?;
    crossterm::execute!(
        io::stdout(),
        crossterm::terminal::EnterAlternateScreen,
        crossterm::event::EnableMouseCapture
    )?;
    let mut terminal =
        ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))?;

    let result = drive_event_loop(state, &mut terminal);

    let _ = crossterm::execute!(io::stdout(), crossterm::event::DisableMouseCapture);
    let _ = crossterm::terminal::disable_raw_mode();
    let _ = crossterm::execute!(io::stdout(), crossterm::terminal::LeaveAlternateScreen);
    result
}

/// Which scrollbar shape a held drag is scrubbing — `List` covers every `list_index`-driven block
/// (Scanner and, per later tickets, Agent split's item list and Triage's detail strip); `PathTree`
/// carries its own row→leaf mapping since a dragged-over row may be a `Dir` with no `list_index`;
/// `CardGrid` is Triage's card grid, which windows by row-of-cards against `card_index` instead;
/// `AgentSidebar` is Agent split's sidebar, which windows by agent against `agent_index` — no
/// row-of-N grouping needed (one agent per row), so it carries a bare `ScrollTrack` like `List`.
enum ActiveDrag {
    List(ui::scroll::ScrollTrack),
    PathTree(ui::path_tree::PathTreeTrack),
    CardGrid(ui::triage::CardGridTrack),
    AgentSidebar(ui::scroll::ScrollTrack),
}

fn drive_event_loop(
    state: &mut app::AppState,
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>,
) -> io::Result<()> {
    let truecolor = theme::truecolor_supported();
    let mut hit = ui::hittest::HitRegistry::default();
    // Which scrollbar (if any) a held left-button drag is currently scrubbing — local to the
    // event loop, not `AppState`, per the mouse-scrollbar map's Notes. `None` outside a drag that
    // started on a track/thumb; arrow clicks and plain row clicks never populate it.
    let mut drag: Option<ActiveDrag> = None;

    while !state.should_quit {
        state.poll_scan();

        let palette = theme::Palette::new(state.config.ui.theme, state.config.ui.accent);
        terminal.draw(|frame| {
            ui::draw(frame, state, &palette, truecolor, &mut hit);
        })?;

        if crossterm::event::poll(Duration::from_millis(80))? {
            match crossterm::event::read()? {
                crossterm::event::Event::Key(key) => {
                    if key.kind == crossterm::event::KeyEventKind::Press {
                        state.handle_key(key.code)?;
                    }
                }
                crossterm::event::Event::Mouse(mouse)
                    if mouse.kind
                        == crossterm::event::MouseEventKind::Down(
                            crossterm::event::MouseButton::Left,
                        ) =>
                {
                    match hit.hit(mouse.column, mouse.row) {
                        Some(ui::hittest::HitAction::OpenKeepListEditor) => {
                            open_keep_list_editor(state, terminal)?;
                        }
                        Some(ui::hittest::HitAction::ScrubListIndex(track)) => {
                            scrub_to_row(state, &track, mouse.row);
                            drag = Some(ActiveDrag::List(track));
                        }
                        Some(ui::hittest::HitAction::ScrubPathTree(track)) => {
                            state.select_list_index(track.list_index_for_row(mouse.row));
                            drag = Some(ActiveDrag::PathTree(track));
                        }
                        Some(ui::hittest::HitAction::ScrubCardRow(track)) => {
                            scrub_to_card_row(state, &track, mouse.row);
                            drag = Some(ActiveDrag::CardGrid(track));
                        }
                        Some(ui::hittest::HitAction::ScrubAgentIndex(track)) => {
                            scrub_to_agent_index(state, &track, mouse.row);
                            drag = Some(ActiveDrag::AgentSidebar(track));
                        }
                        other => handle_click(state, other),
                    }
                }
                crossterm::event::Event::Mouse(mouse)
                    if mouse.kind
                        == crossterm::event::MouseEventKind::Drag(
                            crossterm::event::MouseButton::Left,
                        ) =>
                {
                    match &drag {
                        Some(ActiveDrag::List(track)) => scrub_to_row(state, track, mouse.row),
                        Some(ActiveDrag::PathTree(track)) => {
                            state.select_list_index(track.list_index_for_row(mouse.row));
                        }
                        Some(ActiveDrag::CardGrid(track)) => {
                            scrub_to_card_row(state, track, mouse.row)
                        }
                        Some(ActiveDrag::AgentSidebar(track)) => {
                            scrub_to_agent_index(state, track, mouse.row)
                        }
                        None => {}
                    }
                }
                crossterm::event::Event::Mouse(mouse)
                    if mouse.kind
                        == crossterm::event::MouseEventKind::Up(
                            crossterm::event::MouseButton::Left,
                        ) =>
                {
                    drag = None;
                }
                crossterm::event::Event::Mouse(mouse)
                    if mouse.kind == crossterm::event::MouseEventKind::ScrollUp =>
                {
                    wheel_scroll(state, -1);
                }
                crossterm::event::Event::Mouse(mouse)
                    if mouse.kind == crossterm::event::MouseEventKind::ScrollDown =>
                {
                    wheel_scroll(state, 1);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Maps `row` back to an item index via [`ui::scroll::row_to_index`] and applies it — shared by a
/// track/thumb's initial `Down` (which also arms `drag`) and every `Drag` event that follows it.
fn scrub_to_row(state: &mut app::AppState, track: &ui::scroll::ScrollTrack, row: u16) {
    let index = ui::scroll::row_to_index(track.row_in_track(row), track.track.height, track.total);
    state.select_list_index(index);
}

/// [`scrub_to_row`]'s counterpart for Triage's card grid: maps `row` to a grid row via
/// [`ui::triage::CardGridTrack::row_for`] and selects that row's first card.
fn scrub_to_card_row(state: &mut app::AppState, track: &ui::triage::CardGridTrack, row: u16) {
    state.select_card_row(track.row_for(row), track.row_width);
}

/// [`scrub_to_row`]'s counterpart for Agent split's sidebar: maps `row` straight to an
/// `agent_index` via [`ui::scroll::row_to_index`] — no grid-row grouping needed, unlike
/// [`scrub_to_card_row`].
fn scrub_to_agent_index(state: &mut app::AppState, track: &ui::scroll::ScrollTrack, row: u16) {
    let index = ui::scroll::row_to_index(track.row_in_track(row), track.track.height, track.total);
    state.select_agent_index(index);
}

/// Mouse-wheel scroll: nudges whatever this view's primary scrollable selection is by one step.
/// Most views nudge `list_index` via [`app::AppState::move_selection`] (already view-aware, and a
/// no-op on Splash/Overview). Triage and Agent split each have more than one scrollable block on
/// screen; per the mouse-scrollbar map's Notes each view claims wheel for one block rather than
/// routing by cursor position (no precedent for that in this codebase — every other wheel/click
/// path here is either global or hit-registry-driven).
///
/// Agent split keeps wheel on the sidebar even after [Agent split's item
/// list](../../../.scratch/mouse-scrollbar/issues/06-agent-split-item-list.md) gained its own
/// scroll window: choosing an agent is the sidebar's job and stays the more frequent action, and
/// the item list already has full arrow/track/drag mouse support from that same ticket — only
/// wheel is sidebar-exclusive. [Triage's detail
/// strip](../../../.scratch/mouse-scrollbar/issues/07-triage-detail-strip.md) inherited the
/// identical question for the card-grid-vs-detail-strip split and landed on the same answer: wheel
/// stays on the card grid unconditionally, since picking a card is the more frequent action and
/// the detail strip already has full arrow/track/drag support from that same ticket.
fn wheel_scroll(state: &mut app::AppState, delta: isize) {
    match state.view {
        app::View::Triage => state.nudge_card_row(delta, ui::triage::CARDS_PER_ROW),
        app::View::AgentSplit => state.move_agent_selection(delta),
        _ => state.move_selection(delta),
    }
}

/// Resolves one left-click against whatever the hit-test registry captured on the frame just
/// drawn, translating it into the matching `AppState` call. New [`ui::hittest::HitAction`]
/// variants (added by later view tickets) get their own arm here.
/// [`ui::hittest::HitAction::OpenKeepListEditor`] is handled by the caller instead, since it
/// needs the live `terminal` handle this function doesn't have.
fn handle_click(state: &mut app::AppState, action: Option<ui::hittest::HitAction>) {
    match action {
        Some(ui::hittest::HitAction::SelectListIndex(index)) => state.select_list_index(index),
        Some(ui::hittest::HitAction::MarkAllSafe) => state.mark_all_safe(),
        Some(ui::hittest::HitAction::MarkAllKind(kind)) => state.mark_all_by_kind(kind),
        Some(ui::hittest::HitAction::MarkAllOrphaned) => state.mark_all_orphaned(),
        Some(ui::hittest::HitAction::ClearMarks) => state.clear_marks(),
        Some(ui::hittest::HitAction::SelectAgentIndex(index)) => state.select_agent_index(index),
        Some(ui::hittest::HitAction::SelectCardIndex(index)) => state.select_card_index(index),
        Some(ui::hittest::HitAction::ToggleMarkSelected) => state.toggle_mark_selected(),
        Some(ui::hittest::HitAction::OpenDeleteConfirm) => state.open_delete_confirm(),
        Some(ui::hittest::HitAction::NudgeListIndex(delta)) => state.move_selection(delta),
        Some(ui::hittest::HitAction::NudgeCardRow(delta)) => {
            state.nudge_card_row(delta, ui::triage::CARDS_PER_ROW)
        }
        Some(ui::hittest::HitAction::NudgeAgentIndex(delta)) => state.move_agent_selection(delta),
        Some(ui::hittest::HitAction::StatusBarNoop)
        | Some(ui::hittest::HitAction::OpenKeepListEditor)
        | Some(ui::hittest::HitAction::ScrubListIndex(_))
        | Some(ui::hittest::HitAction::ScrubPathTree(_))
        | Some(ui::hittest::HitAction::ScrubCardRow(_))
        | Some(ui::hittest::HitAction::ScrubAgentIndex(_))
        | None => {}
    }
}

/// Path tree's "+ add pattern `[k]`" action: suspends the alternate screen, shells out to
/// `$EDITOR` (falling back to a per-platform default, same convention as [`home_dir`]) on
/// `config.toml`, then restores the terminal and reloads the config so a newly hand-edited
/// keep-list pattern takes effect without a full rescan. `terminal.clear()` forces a full redraw
/// afterward — whatever the editor left on the real screen would otherwise linger until the next
/// state change.
fn open_keep_list_editor(
    state: &mut app::AppState,
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>,
) -> io::Result<()> {
    crossterm::execute!(
        io::stdout(),
        crossterm::event::DisableMouseCapture,
        crossterm::terminal::LeaveAlternateScreen
    )?;
    crossterm::terminal::disable_raw_mode()?;

    let editor = std::env::var("EDITOR").unwrap_or_else(|_| default_editor().to_string());
    let _ = std::process::Command::new(&editor)
        .arg(state.config_path())
        .status();

    crossterm::terminal::enable_raw_mode()?;
    crossterm::execute!(
        io::stdout(),
        crossterm::terminal::EnterAlternateScreen,
        crossterm::event::EnableMouseCapture
    )?;
    terminal.clear()?;

    if let Some(notice) = state.reload_config() {
        eprintln!("{notice}");
    }
    Ok(())
}

#[cfg(windows)]
fn default_editor() -> &'static str {
    "notepad"
}

#[cfg(not(windows))]
fn default_editor() -> &'static str {
    "vi"
}

fn run_restore(args: RestoreArgs, root: Option<PathBuf>) -> ExitCode {
    if args.list && (args.all || args.id.is_some()) {
        eprintln!("aikill: --list can't be combined with an id or --all");
        return ExitCode::from(1);
    }
    if args.all && args.id.is_some() {
        eprintln!("aikill: pass either an id or --all, not both");
        return ExitCode::from(1);
    }

    let home = root.unwrap_or_else(home_dir);
    let mut index = run_retention_sweep(&home);
    let index_path = trash::default_index_path(&home);

    if args.list {
        print_restore_list(&index, args.json);
        return ExitCode::SUCCESS;
    }

    let ids: Vec<String> = if args.all {
        index.items.iter().map(|item| item.id.clone()).collect()
    } else if let Some(id) = &args.id {
        vec![id.clone()]
    } else {
        eprintln!(
            "aikill: interactive restore picker isn't implemented yet — use `aikill restore --list`, `aikill restore <id> --yes`, or `aikill restore --all --yes`."
        );
        return ExitCode::SUCCESS;
    };

    if ids.is_empty() {
        println!("aikill: nothing in the trash to restore.");
        return ExitCode::SUCCESS;
    }

    if !args.yes {
        print_restore_plan(&index, &ids, args.json);
        return ExitCode::SUCCESS;
    }

    let mut results = Vec::with_capacity(ids.len());
    let mut error_count = 0u64;
    for id in &ids {
        match trash::restore(&mut index, id) {
            Ok(item) => results.push(RestoreResult {
                id: id.clone(),
                restored_to: Some(item.original_path),
                error: None,
            }),
            Err(err) => {
                error_count += 1;
                results.push(RestoreResult {
                    id: id.clone(),
                    restored_to: None,
                    error: Some(err.to_string()),
                });
            }
        }
    }

    if let Err(err) = index.save(&index_path) {
        eprintln!("aikill: could not save trash index after restore: {err}");
    }

    print_restore_results(&results, args.json);

    if error_count > 0 {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    }
}

/// Runs the Retention Sweep at the start of every invocation (TUI and headless alike, per
/// [Trash/restore mechanics](../../../.scratch/aikill/issues/12-trash-restore-mechanics.md)),
/// surfacing its notice to stderr and persisting the result. Returns the swept index so callers
/// don't have to reload it.
fn run_retention_sweep(home: &Path) -> trash::TrashIndex {
    let index_path = trash::default_index_path(home);
    let load = trash::load_or_init(&index_path);
    if let Some(notice) = load.notice {
        eprintln!("{notice}");
    }
    let mut index = load.index;
    let outcome = trash::retention_sweep(&mut index, OffsetDateTime::now_utc());
    if !outcome.purged.is_empty() || !outcome.failed.is_empty() {
        let failed_suffix = if outcome.failed.is_empty() {
            String::new()
        } else {
            format!(", {} failed to purge", outcome.failed.len())
        };
        eprintln!(
            "aikill: retention sweep purged {} expired trash item(s){failed_suffix}",
            outcome.purged.len()
        );
    }
    if let Err(err) = index.save(&index_path) {
        eprintln!("aikill: could not save trash index after retention sweep: {err}");
    }
    index
}

fn filter_targets(
    targets: Vec<Target>,
    opts: &ScanOpts,
    older_than: Option<Duration>,
    now: SystemTime,
) -> Vec<Target> {
    targets
        .into_iter()
        .filter(|target| {
            if opts.safe && target.risk != Risk::Safe {
                return false;
            }
            if let Some(threshold) = older_than {
                let age = now.duration_since(target.last_used).unwrap_or_default();
                if age < threshold {
                    return false;
                }
            }
            if !opts.agent.is_empty() && !opts.agent.contains(&target.agent) {
                return false;
            }
            true
        })
        .collect()
}

fn delete_permanently(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn parse_agent_id(s: &str) -> Result<AgentId, String> {
    let known: Vec<AgentId> = aikill_core::all_adapters()
        .iter()
        .map(|adapter| adapter.agent_id())
        .collect();
    known
        .iter()
        .copied()
        .find(|id| id.as_str() == s)
        .ok_or_else(|| {
            format!(
                "unknown agent '{s}' (expected one of: {})",
                known
                    .iter()
                    .map(|id| id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

fn parse_older_than(s: &str) -> Result<Duration, String> {
    if s.is_empty() {
        return Err("empty --older-than value (expected e.g. 30d, 4w, 1y)".to_string());
    }
    let (num_part, unit) = s.split_at(s.len() - 1);
    let n: u64 = num_part
        .parse()
        .map_err(|_| format!("invalid --older-than value '{s}' (expected e.g. 30d, 4w, 1y)"))?;
    let secs_per_unit: u64 = match unit {
        "d" => 86_400,
        "w" => 7 * 86_400,
        "y" => 365 * 86_400,
        other => {
            return Err(format!(
                "invalid --older-than unit '{other}' in '{s}' (expected d, w, or y)"
            ));
        }
    };
    Ok(Duration::from_secs(n.saturating_mul(secs_per_unit)))
}

#[derive(Serialize)]
struct ExecutedTarget {
    #[serde(flatten)]
    target: Target,
    deleted: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct ExecutedSummary {
    freed_bytes: u64,
    count: u64,
    errors: u64,
}

#[derive(Serialize)]
struct ExecutedOutput {
    targets: Vec<ExecutedTarget>,
    summary: ExecutedSummary,
}

#[derive(Serialize)]
struct RestoreListItem {
    id: String,
    original_path: PathBuf,
    trashed_at: String,
    size_bytes: u64,
    days_remaining: i64,
}

#[derive(Serialize)]
struct RestoreResult {
    id: String,
    restored_to: Option<PathBuf>,
    error: Option<String>,
}

fn print_plan(targets: &[Target], json: bool) {
    if json {
        match serde_json::to_string_pretty(targets) {
            Ok(s) => println!("{s}"),
            Err(err) => eprintln!("aikill: failed to serialize plan: {err}"),
        }
        return;
    }
    if targets.is_empty() {
        println!("aikill: nothing matched.");
        return;
    }
    let mut total = 0u64;
    for target in targets {
        total += target.size_bytes;
        println!(
            "{:<7} {:<10} {:<8} {:>10}  {}",
            debug_lower(&target.risk),
            target.agent,
            debug_lower(&target.kind),
            format_bytes(target.size_bytes),
            target.path.display()
        );
    }
    println!(
        "\n{} target(s), {} total (dry run — pass --yes to execute)",
        targets.len(),
        format_bytes(total)
    );
}

fn print_executed(
    executed: Vec<ExecutedTarget>,
    freed_bytes: u64,
    count: u64,
    errors: u64,
    json: bool,
) {
    if json {
        let output = ExecutedOutput {
            targets: executed,
            summary: ExecutedSummary {
                freed_bytes,
                count,
                errors,
            },
        };
        match serde_json::to_string_pretty(&output) {
            Ok(s) => println!("{s}"),
            Err(err) => eprintln!("aikill: failed to serialize executed run: {err}"),
        }
        return;
    }
    for item in &executed {
        match &item.error {
            None if item.deleted => println!("deleted {}", item.target.path.display()),
            None => println!("skipped {} (protected)", item.target.path.display()),
            Some(err) => println!("failed {}: {err}", item.target.path.display()),
        }
    }
    println!(
        "\n{count} deleted, {} freed, {errors} error(s)",
        format_bytes(freed_bytes)
    );
}

fn restore_list_items(index: &trash::TrashIndex) -> Vec<RestoreListItem> {
    let now = OffsetDateTime::now_utc();
    index
        .items
        .iter()
        .map(|item| RestoreListItem {
            id: item.id.clone(),
            original_path: item.original_path.clone(),
            trashed_at: item.trashed_at.clone(),
            size_bytes: item.size_bytes,
            days_remaining: item.days_remaining(now),
        })
        .collect()
}

fn print_restore_list(index: &trash::TrashIndex, json: bool) {
    let items = restore_list_items(index);
    if json {
        match serde_json::to_string_pretty(&items) {
            Ok(s) => println!("{s}"),
            Err(err) => eprintln!("aikill: failed to serialize trash list: {err}"),
        }
        return;
    }
    if items.is_empty() {
        println!("aikill: trash is empty.");
        return;
    }
    for item in items {
        println!(
            "{:<10} {:>10}  {}d left  {}",
            item.id,
            format_bytes(item.size_bytes),
            item.days_remaining,
            item.original_path.display()
        );
    }
}

fn print_restore_plan(index: &trash::TrashIndex, ids: &[String], json: bool) {
    let found: Vec<&trash::TrashItem> = ids
        .iter()
        .filter_map(|id| index.items.iter().find(|item| &item.id == id))
        .collect();
    if json {
        match serde_json::to_string_pretty(&found) {
            Ok(s) => println!("{s}"),
            Err(err) => eprintln!("aikill: failed to serialize restore plan: {err}"),
        }
        return;
    }
    if found.is_empty() {
        println!("aikill: no matching trash item(s) found.");
        return;
    }
    for item in &found {
        println!(
            "would restore {} -> {}",
            item.id,
            item.original_path.display()
        );
    }
    println!(
        "\n{} item(s) (dry run — pass --yes to execute)",
        found.len()
    );
}

fn print_restore_results(results: &[RestoreResult], json: bool) {
    if json {
        match serde_json::to_string_pretty(results) {
            Ok(s) => println!("{s}"),
            Err(err) => eprintln!("aikill: failed to serialize restore results: {err}"),
        }
        return;
    }
    for result in results {
        match (&result.restored_to, &result.error) {
            (Some(path), _) => println!("restored {} -> {}", result.id, path.display()),
            (None, Some(err)) => println!("failed to restore {}: {err}", result.id),
            (None, None) => unreachable!("a restore result always has a path or an error"),
        }
    }
}

fn debug_lower(value: &impl std::fmt::Debug) -> String {
    format!("{value:?}").to_lowercase()
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

/// Shortens `path` to `~` when it equals the real OS home dir, for header/status-bar display —
/// `--root` can point `AppState`'s home elsewhere, in which case the full path is shown instead.
fn display_home(path: &Path) -> String {
    if home_dir() == path {
        "~".to_string()
    } else {
        path.display().to_string()
    }
}

/// `today` / `4d` / `3mo` / `1.4y`, per `design/README.md`'s Scanner row spec.
fn format_age(last_used: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(last_used).unwrap_or_default().as_secs();
    let days = secs / 86_400;
    if days < 1 {
        "today".to_string()
    } else if days < 30 {
        format!("{days}d")
    } else if days < 365 {
        format!("{}mo", days / 30)
    } else {
        format!("{:.1}y", days as f64 / 365.0)
    }
}

#[cfg(windows)]
fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aikill_core::{Kind, OrphanStatus};
    use ratatui::layout::Rect;

    fn fixture_target(agent: AgentId, risk: Risk, last_used: SystemTime) -> Target {
        Target::new(
            agent,
            PathBuf::from("/tmp/does-not-exist"),
            Kind::Cache,
            1024,
            1,
            last_used,
            risk,
            OrphanStatus::NotApplicable,
            "test fixture",
        )
    }

    #[test]
    fn is_headless_true_for_any_trigger_flag() {
        let mut opts = ScanOpts::default();
        assert!(!is_headless(&opts));

        opts.safe = true;
        assert!(is_headless(&opts));
    }

    #[test]
    fn is_headless_false_for_config_alone() {
        let opts = ScanOpts {
            config: Some(PathBuf::from("/tmp/fixture-config.toml")),
            ..ScanOpts::default()
        };
        assert!(!is_headless(&opts));
    }

    #[test]
    fn parse_older_than_accepts_days_weeks_years() {
        assert_eq!(
            parse_older_than("30d").unwrap(),
            Duration::from_secs(30 * 86_400)
        );
        assert_eq!(
            parse_older_than("4w").unwrap(),
            Duration::from_secs(4 * 7 * 86_400)
        );
        assert_eq!(
            parse_older_than("1y").unwrap(),
            Duration::from_secs(365 * 86_400)
        );
    }

    #[test]
    fn parse_older_than_rejects_unknown_units_and_garbage() {
        assert!(parse_older_than("30h").is_err());
        assert!(parse_older_than("30m").is_err());
        assert!(parse_older_than("abc").is_err());
        assert!(parse_older_than("").is_err());
    }

    #[test]
    fn parse_agent_id_accepts_known_agents_and_rejects_unknown() {
        assert_eq!(parse_agent_id("claude"), Ok(AgentId::Claude));
        assert!(parse_agent_id("not-a-real-agent").is_err());
    }

    #[test]
    fn filter_targets_by_safe_only_keeps_safe_risk() {
        let now = SystemTime::now();
        let targets = vec![
            fixture_target(AgentId::Claude, Risk::Safe, now),
            fixture_target(AgentId::Claude, Risk::Review, now),
        ];
        let opts = ScanOpts {
            safe: true,
            ..ScanOpts::default()
        };
        let filtered = filter_targets(targets, &opts, None, now);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].risk, Risk::Safe);
    }

    #[test]
    fn filter_targets_by_older_than_excludes_recently_used() {
        let now = SystemTime::now();
        let old = now - Duration::from_secs(40 * 86_400);
        let recent = now - Duration::from_secs(86_400);
        let targets = vec![
            fixture_target(AgentId::Claude, Risk::Safe, old),
            fixture_target(AgentId::Claude, Risk::Safe, recent),
        ];
        let opts = ScanOpts::default();
        let filtered = filter_targets(targets, &opts, Some(Duration::from_secs(30 * 86_400)), now);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].last_used, old);
    }

    #[test]
    fn filter_targets_by_agent_restricts_to_listed_agents() {
        let now = SystemTime::now();
        let targets = vec![
            fixture_target(AgentId::Claude, Risk::Safe, now),
            fixture_target(AgentId::Codex, Risk::Safe, now),
        ];
        let opts = ScanOpts {
            agent: vec![AgentId::Codex],
            ..ScanOpts::default()
        };
        let filtered = filter_targets(targets, &opts, None, now);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].agent, AgentId::Codex);
    }

    #[test]
    fn format_bytes_scales_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    // ---- mouse-scrollbar drag-handling glue --------------------------------------------------
    //
    // `scrub_to_row`/`scrub_to_card_row`/`scrub_to_agent_index`/`wheel_scroll` are the plumbing
    // between a hit-tested row and an `AppState` selection setter — thin, but this is exactly the
    // layer where this map's real bugs have lived (Detail reading `items.first()` instead of the
    // selection, `--root` binding to the wrong flag). Direct-call tests here give the same
    // confidence as a pty drag sequence at a fraction of the cost, per [Mouse-interactive
    // scrollbar: test coverage](../../.scratch/aikill/issues/50-mouse-scrollbar-test-coverage.md)'s
    // resolution — the row→index math itself already has unit tests in `ui::scroll`.

    fn all_claude_targets(count: usize) -> Vec<Target> {
        let now = SystemTime::now();
        (0..count)
            .map(|_| fixture_target(AgentId::Claude, Risk::Safe, now))
            .collect()
    }

    /// One target each from 9 distinct agents — enough for `agents_with_targets()` to span 3
    /// Triage grid rows (`CARDS_PER_ROW` = 4).
    fn nine_agent_targets() -> Vec<Target> {
        let now = SystemTime::now();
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
        .map(|agent| fixture_target(agent, Risk::Safe, now))
        .collect()
    }

    #[test]
    fn scrub_to_row_maps_a_track_row_to_the_matching_list_index() {
        let mut state = test_fixtures::populated_state(&test_fixtures::fixture_home());
        state.view = app::View::Scanner;
        state.targets = all_claude_targets(100);
        let track = ui::scroll::ScrollTrack {
            track: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 10,
            },
            total: 100,
        };

        scrub_to_row(&mut state, &track, 9);

        assert_eq!(
            state.selection.list_index, 99,
            "bottom track row → last item"
        );
    }

    #[test]
    fn scrub_to_card_row_selects_the_rows_first_card() {
        let mut state = test_fixtures::populated_state(&test_fixtures::fixture_home());
        state.view = app::View::Triage;
        state.targets = nine_agent_targets();
        let track = ui::triage::CardGridTrack {
            scroll: ui::scroll::ScrollTrack {
                track: Rect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 3,
                },
                total: 3, // 9 agents / 4 per row, rounded up
            },
            row_width: ui::triage::CARDS_PER_ROW,
        };

        scrub_to_card_row(&mut state, &track, 2);

        assert_eq!(
            state.selection.card_index, 8,
            "bottom track row → row 2's first card (index 8 of 9)"
        );
        assert_eq!(
            state.selection.list_index, 0,
            "card selection resets the detail strip"
        );
    }

    #[test]
    fn scrub_to_agent_index_maps_a_track_row_to_the_matching_agent() {
        let mut state = test_fixtures::populated_state(&test_fixtures::fixture_home());
        state.view = app::View::AgentSplit;
        let track = ui::scroll::ScrollTrack {
            track: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 10,
            },
            total: 20, // all_agent_ids().len()
        };

        scrub_to_agent_index(&mut state, &track, 9);

        assert_eq!(
            state.selection.agent_index, 19,
            "bottom track row → the last agent"
        );
    }

    #[test]
    fn wheel_scroll_routes_by_view() {
        let mut triage = test_fixtures::populated_state(&test_fixtures::fixture_home());
        triage.view = app::View::Triage;
        triage.targets = nine_agent_targets();
        wheel_scroll(&mut triage, 1);
        assert_eq!(
            triage.selection.card_index, 4,
            "Triage wheel nudges the card grid by one row, not one card"
        );

        let mut agent_split = test_fixtures::populated_state(&test_fixtures::fixture_home());
        agent_split.view = app::View::AgentSplit;
        wheel_scroll(&mut agent_split, 1);
        assert_eq!(
            agent_split.selection.agent_index, 1,
            "Agent split wheel nudges the sidebar's agent selection"
        );

        let mut scanner = test_fixtures::populated_state(&test_fixtures::fixture_home());
        scanner.view = app::View::Scanner;
        wheel_scroll(&mut scanner, 1);
        assert_eq!(
            scanner.selection.list_index, 1,
            "every other view's wheel nudges the flat list_index"
        );
    }
}

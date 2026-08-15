Type: task
Status: resolved
Blocked by: 35, 36

## Question

Build the interactive model layer (`AppState`) in the `aikill` binary crate — the piece the map's
"Not yet specified" flagged as blocking every ratatui screen ticket. Shape is already sketched in
`design/README.md`'s State Management section:

```
theme: Dark | Light
accent: Indigo | Teal | Amber
view: 0..=5
selection: { list_index, agent_index, tree_index, card_index }
marked: HashSet<TargetId>
sort: { field: Size | Age | Agent, dir: Desc | Asc }
filter: { active: bool, query: String }
modal: None | Confirm | Deleting { lines, done } | Help | Quit
scan: { pct: u8, log: Vec<(path, agent)> }
```

Open questions this ticket needs to settle (not fully decided by the design doc, which specifies
the *shape* but not the wiring):

- How `AppState` receives scan results from `aikill_core::scan`'s channel-streaming
  `AgentAdapter`s (per [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md))
  without blocking the ratatui event loop — likely a background thread feeding an `mpsc` the
  render loop polls each frame, updating `scan.pct`/`scan.log` as targets arrive (the splash
  screen, per `design/README.md`'s view 0, needs this streaming to animate).
- How `t`/`T` theme/accent toggles persist immediately via [Config persistence](35-config-persistence.md)
  (`design/README.md`'s Interactions & Behavior table).
- How `d` (open delete confirmation) → confirm modal → execute wires into
  [Trash & restore mechanics](36-trash-restore-execution.md)'s `move_to_trash`, including the
  `Deleting` modal's streaming per-item progress lines and the Retention Sweep notice on startup.
- Sort/filter/mark/selection transitions per view (`design/README.md`'s Interactions & Behavior
  table: `s`/`S` sort, `/` filter, `space`/`a`/`n` marking, `↑↓`/`←→` selection bounded per view's
  item count) as plain, unit-testable functions over `AppState`, decoupled from ratatui rendering
  so `TestBackend` snapshot tests (still fog — see the map's Not yet specified) can drive them
  later without a real terminal.
- Whether `AppState` reuses [CLI headless surface](37-cli-headless-execution.md)'s plan-filtering
  logic (`--safe`/`--older-than`/`--agent` equivalents don't exist interactively, but the
  keep-list `Risk::Keep` override does, and should not be duplicated) or the two stay independent
  — resolve by inspecting whatever ticket 37 lands on first, if it's already resolved.

Out of scope for this ticket: actually drawing any ratatui widget. This produces `AppState` plus
the event-handling functions that mutate it — a headless, testable core the ratatui screen tickets
(still fog, one per screen/modal) will render against once they graduate.

Verify with unit tests exercising the transition functions (mark/unmark, sort cycling, filter
match, view switching with bounded selection, delete flow mutating `marked`/`modal`/trash state)
plus `cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace. No visual
verification possible yet (no rendering) — flag that clearly rather than claiming it.

## Answer

`crates/aikill/src/app.rs` implements `AppState` and every piece of `design/README.md`'s State
Management shape (`view`, `selection`, `marked`, `sort`, `filter`, `modal`, `scan`) as plain,
unit-testable transition functions, decoupled from any rendering:

- **Scan streaming**: `start_scan`/`poll_scan` wrap `aikill_core::scan`'s `Receiver<Target>`
  directly (no extra thread needed — the core scan already runs on one) — `poll_scan` drains it
  non-blockingly each tick, appends to `scan.log`/`targets`, and auto-transitions off the splash
  the moment the channel disconnects, applying `dedup_rules_files`/`apply_keep_list` at that point
  (mirroring the headless path). `scan.pct` is a documented heuristic (`min(99, log.len()*3)`)
  since the true total is unknown until the scan finishes — flagged for the future splash-screen
  ticket to refine if it matters.
- **Theme/accent**: `toggle_theme`/`cycle_accent` mutate `Config.ui` and call
  `Config::save` immediately, returning `io::Result` so a failure surfaces as a notice rather than
  panicking — resolves the "how does `t`/`T` persist" open question.
- **Delete flow**: `open_delete_confirm` → `Modal::Confirm` → `confirm_delete` calls
  `trash::move_to_trash` per marked target and updates/persists the `TrashIndex`, exactly
  mirroring the headless CLI's default (non-`--force`) protection — `Risk::Keep` *and*
  `Risk::Review` both stay protected, only `Risk::Safe` marks actually move (no `--force`
  equivalent exists interactively, resolving the "reuse or duplicate the CLI's plan-filtering
  logic" open question: the protection rule is small enough to restate rather than share, but it's
  now provably identical). The `Deleting { lines, done }` modal is populated with the whole
  batch's report at once and marked `done: true` — the mock's ~220ms streaming animation is a
  rendering-loop timing concern for the future modal-rendering ticket, not state, so this reports
  the outcome immediately rather than faking incremental delivery.
- **Sort/filter/mark/selection**: `visible_targets()` applies filter+sort together (what the
  Scanner/Path-tree views would actually render); `move_selection`/`move_agent_selection` are
  bounded per-view (Scanner & Path tree share `list_index` over the flat visible list pending the
  real tree-row ticket; Agent split bounds `agent_index` against every known agent — sidebar
  overflow-clipping to "+N more" is a rendering-height concern, not a state bound; Triage bounds
  `card_index` against found-only agents, matching the design's found-only grid); `clamp_selection`
  re-bounds everything after any mutation that can shrink a list (view switch, filter edit, delete).
  All exercised by unit tests with no real terminal.

**Event loop skeleton**: `main.rs` gained `run_interactive`/`run_event_loop`/`drive_event_loop` —
real `crossterm` raw-mode + alternate-screen terminal management, a per-tick `poll_scan` +
`ratatui::Terminal::draw` + bounded `crossterm::event::poll`/`read` → `AppState::handle_key`
dispatch loop, exiting cleanly on `should_quit`. Deliberately renders one placeholder status line
(`"aikill — Scanner view · N targets · N marked · scan N%  (screens not implemented yet)"`), not
any of the five designed layouts/splash/modals — those stay ratatui-screen fog. `main.rs`'s
previous "interactive mode isn't implemented yet" stub is gone; `aikill` (no headless flags) now
actually runs the loop.

Added `crossterm = "0.29"` and `ratatui = "0.30"` to `crates/aikill/Cargo.toml` (neither was a
dependency yet, despite being in the crate's `keywords`).

**Verified end-to-end** with a real pty (`script`), since this is the first ticket with an actual
terminal loop to exercise: raw mode + alternate screen enter exactly once, the loop redraws each
~80ms poll tick without busy-spinning, and sending `q` then `q` (open the quit modal, then confirm)
exits cleanly with alternate screen left exactly once and the cursor restored (exit code 0) — no
panics, no leaked raw-mode terminal. No visual verification of any actual screen content was
possible or attempted (correctly, since none exists yet) — only the loop's lifecycle and key
dispatch were checked against a real terminal.

29 new unit tests in `app.rs` (58 total in the `aikill` binary crate, up from 29) covering mark/
unmark, `mark_all_safe` respecting the active filter, sort field-cycling and dir-flip, filter
match/edit-mode/commit/clear, view switching with selection clamping, bounded selection movement
per view (including the Overview no-op and Triage found-only bound), theme/accent persistence
round-tripping through a real temp config file, the full delete flow (Safe deletes, Review/Keep
stay protected, cancel via `esc` deletes nothing) both directly and via `handle_key`, quit/help
modal flows, and scan streaming + auto-finish via a real `mpsc` channel. `cargo build/test/clippy
-D warnings/fmt --check` and the full Nx workspace (`build`/`test`/`lint`/`fmt`) all pass.

Nothing committed — left for the user to review.

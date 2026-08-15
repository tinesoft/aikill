Type: task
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

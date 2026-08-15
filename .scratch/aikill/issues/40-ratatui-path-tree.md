Type: task
Status: resolved
Blocked by: 39

## Question

Build the Path tree view (view 3) per `design/README.md`'s "3. Path tree" section, against the
chrome/modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
screen](39-ratatui-chrome-splash-scanner.md) establishes. Part of the "ratatui screen
implementation" fog's graduation — ticketed first among the 4 remaining views because it shares
`AppState`'s flat-list `move_selection`/`list_index` pattern with Scanner (the most mechanical
repeat of the two selection families `AppState` actually has).

Left block (62% width): `Filesystem · ~/ (N roots, N targets)`, tree rows indented `depth × 3`
(directory rows: `▾` + bold name + agent chip + aggregate size; leaf rows: `├─` + checkbox + kind
glyph + filename + size + age + risk dot). Right column: `Bulk actions` (height 14 — `[A]` safe,
`[C]` caches/indexes, `[S]` sessions, `[O]` orphans, `[N]` clear, each with a count/size sub-line)
and `Protected` (keep-list patterns prefixed `★`, `+ add pattern [k]`).

Note: `AppState` has no tree-specific state (no directory-aggregation structure, no per-bucket bulk
selectors) — `move_selection`'s `View::PathTree` arm currently just reuses `visible_targets()`
flatly, same as Scanner. Building a real tree (directory aggregation, expand/collapse) may need new
`AppState` additions; if so this ticket owns that, scoped to what the view needs — note any
additions made. The `[k]` keep-list edit action already exists
([Config schema](11-config-schema.md): shells to `$EDITOR`) — wire the keypress if not already
bound.

Register this view's rows/bulk-action buttons/protected-pattern rows in the shared mouse hit-test
registry from ticket 39. Add this view's key hints to the shared key-hint row.

Out of scope: `TestBackend` snapshot tests (deferred to the map's "Testing strategy" fog, per this
ticket's grilling session — verify via pty run instead, same as ticket 39).

Verify with a real pty run against this dev machine's real installs (or a fixture with nested
directories, if the real installs don't exercise deep nesting) showing tree indentation, bulk
actions actually marking the right sets, and keep-list patterns rendering. `cargo build/test/
clippy -D warnings/fmt --check` and the full Nx workspace must stay green.

## Answer

Built `crates/aikill/src/ui/path_tree.rs`, wired into `ui/mod.rs`'s dispatcher, plus small
additions to `app.rs`, `hittest.rs`, and `main.rs`.

**Tree building**: `AppState` gained no tree-specific state, as anticipated — the tree is built
fresh every frame from `visible_targets()` (paired with each target's own flat index, the same
index `list_index`/marking/hit-testing already use). A two-pass approach: `build_tree`/`finalize`
group targets into a `Node::Dir`/`Node::Leaf` tree keyed by path components relative to `home`,
aggregating each directory's size bottom-up and inferring a single agent chip only when every leaf
underneath shares one agent (falls back to no chip on a mixed subtree — never observed in practice
against real data, since each agent's state lives under its own dot-directory); `flatten` then
walks it depth-first into render rows. No expand/collapse state either — the design doc shows `▾`
(never `▸`) on every directory row and the mock's own key handler never toggles it, so this
renders fully expanded always, consistent with there being no collapse key anywhere in the
Interactions table.

**Selection stayed exactly as the ticket described it**: `↑`/`↓` still move `list_index` through
`visible_targets()`'s current sort order (unchanged from `move_selection`'s existing `PathTree`
arm), not the tree's visual order — a leaf row is highlighted/marked by checking whether its own
flat index equals `selection.list_index`. This means pressing `↓` doesn't necessarily move to the
next row *visually* in the tree; flagged as the deliberate "most mechanical repeat of Scanner's
pattern" this ticket asked for, not a new navigation model.

**`[k]` conflict resolved by reading the mock's own source, not just its copy**: `design/README.md`
shows `+ add pattern [k]` in the Protected panel, but lowercase `k` is already the global
vim-style "move up" alias. Checked `Aikill.dc.html`'s actual `onKey` handler — it binds `k` to
`ArrowUp`-equivalent movement on every view, including Path tree, and never wires anything to open
an editor; the `[k]` copy there is decorative, exactly like Scanner's `[b]` tar-backup hint from
ticket 39. Since this ticket's note ("wire the keypress *if not already bound*") explicitly
conditions on the key being free, and it isn't, keyboard `k` was left alone. The underlying feature
*is* real, though (Config schema decided it, and this ticket's own note asks for it to exist
somewhere reachable) — wired to a mouse click on the "+ add pattern" row instead, which has no
such conflict.

**`$EDITOR` wiring** (`main.rs::open_keep_list_editor`): suspends the alt screen + mouse capture +
raw mode, shells to `$EDITOR` (falling back to `vi`/`notepad` per platform, mirroring `home_dir`'s
existing `#[cfg]` convention) on `config.toml`, restores the terminal, forces a full redraw
(`terminal.clear()`), then reloads config via a new `AppState::reload_config()` and re-applies the
keep-list to already-scanned `targets` — otherwise a pattern added by hand wouldn't take effect
until the next full rescan. New `AppState` surface for this: `config_path()` getter,
`reload_config() -> Option<String>`.

**Bulk actions**: `[A]` reuses the existing `mark_all_safe`; `[N]` reuses `clear_marks`. `[C]`
(caches/indexes) and `[S]` (sessions) needed a genuinely new `mark_all_by_kind(Kind)` — not
risk-gated, since marking itself is never destructive (only `confirm_delete` enforces protection).
`[O]` (orphans) needed `mark_all_orphaned()`, matching on `OrphanStatus::Orphaned { .. }` at any
confidence. All four are real mouse-clickable buttons via 2 new `HitAction` variants
(`MarkAllKind(Kind)`, `MarkAllOrphaned`; `MarkAllSafe`/`ClearMarks` also got their own variants
even though `a`/`n` already exist as global keys, so the buttons are consistently clickable too).
Per-action count/size sub-lines are computed fresh at render time straight from
`visible_targets()`, no new state needed.

**Real bug caught by the pty run** (not a code bug — a test-harness one, but worth recording since
a later ticket will hit the same thing): mouse click coordinates in this codebase's `MouseEvent`
are 0-based (`crossterm` subtracts 1 when parsing the SGR protocol's 1-based wire format), but my
first pass at a verification script sent 0-based coordinates directly as the wire values — off by
one row on every click. Caught it by noticing a `[C]` click landed on `[A]`'s numbers instead
(269/3.8GB vs 273/6.5GB — the two summaries are easy to tell apart, which is what surfaced it).

**Verified**: `cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace green —
62 unit tests (4 new: `mark_all_by_kind`, `mark_all_orphaned`, `reload_config`, `config_path`).
Real pty run against this dev machine's real installs (429 targets, genuinely nested directories —
`.claude/projects/<sanitized-path>/…`, `.codeium/windsurf/windsurf/…` — no synthetic fixture
needed for depth): tree indentation and aggregate sizes render correctly; clicking `[C]` marked
exactly the 273 cache paths / 6.5 GB the sub-line advertised, `[N]` cleared them; a leaf row click
selected precisely that row. `$EDITOR` wiring verified against a synthetic fixture `--root` with a
non-interactive stand-in editor script: clicking "+ add pattern" suspended and resumed the alt
screen (confirmed via a second `EnterAlternateScreen` in the raw output stream) and the edited
`keep_list` was live in `AppState.config` afterward. Both themes rendered distinctly (shared
chrome, already proven in ticket 39). The real machine's config/trash were untouched this session
— all destructive/mutating tests ran against the synthetic fixture. Nothing committed — left for
the user to review. [Agent split](41-ratatui-agent-split.md) and
[Triage](42-ratatui-triage.md) are next (built in that order per the map, so Triage can reuse Agent
split's `move_agent_selection` conventions); [Overview](43-ratatui-overview.md) is last.

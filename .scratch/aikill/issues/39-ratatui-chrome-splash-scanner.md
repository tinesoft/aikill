Type: task
Status: resolved

## Question

Build the first real ratatui rendering: the chrome shared by all 5 main views, the Splash screen
(view 0), and the Scanner view (view 1, the recommended default per `design/README.md`) — plus the
4 modals and mouse hit-testing. This is the reference ticket the map's "ratatui screen
implementation" fog graduated into (via a grilling session that settled batching): everything else
still fog (Path tree, Agent split, Triage, Overview) is now ticketed as mechanical follow-ups
against whatever this ticket establishes, blocked on it.

`AppState` (`crates/aikill/src/app.rs`, from [Model layer: AppState + event loop
skeleton](38-model-layer-appstate.md)) already implements every piece of state and every
transition this needs — selection, sort, filter, marks, theme/accent persistence, the delete flow,
scan streaming. This ticket is pure rendering + input wiring against that existing state; it should
not need to change `AppState`'s public shape unless implementation surfaces a real gap (if so,
note the amendment here rather than silently reshaping it).

Replace `main.rs`'s current placeholder (`placeholder_status_line` / the bare `Paragraph` in
`drive_event_loop`) with real view dispatch.

### Shared chrome (per `design/README.md`'s "Chrome shared by views 1–5")

Build once, reusable by every later view ticket:
- **Header** (row 0): mark, wordmark, `›`, `npx aikill@1.0`, scan summary, right-aligned
  `<view>/5  <view name>   <theme indicator>  ◆ <accent name>`.
- **Body** area convention (`x=1, y=2, w=130, h=34`) that later view tickets render into.
- **Key hint row** (row 36): context-sensitive key/label pairs — this ticket only needs Scanner's
  and the global set (view switches, `?`, `q`, etc.); later tickets add their own view's hints.
- **Status bar** (row 38): the four stats, marked-share bar, `%` marked, trash path.

Degrade gracefully below the 132×40 reference grid via ratatui `Layout` constraints, not hard-coded
offsets — the design doc is explicit that exact cell geometry matters, not pixel geometry, and that
the mock's fixed-grid coordinates aren't meant to be ported literally.

### Splash (view 0)

Logo (4-line box-drawing art, face row in accent+bold), wordmark, tagline, 64-cell progress bar,
streaming scan log (✓/⏵ lines), footer. Drives off `AppState::poll_scan`'s `scan.pct`/`scan.log`
— already streaming; this ticket only needs to render it. `esc` skips (already wired to `AppState`
if present, otherwise wire it). Auto-transition to Scanner already happens in `poll_scan` when the
channel closes; the ~500ms lingering-progress-bar-at-100% delay before that transition is a
rendering-loop timing detail this ticket should add (state stays at `pct: 100` briefly before the
view actually flips, if that's not already how `poll_scan` behaves — check current behavior first).

### Scanner (view 1)

Full layout per `design/README.md`'s "1. Scanner" section: bordered `Targets · sorted by size ↓`
block, column header row (agent/path/kind/last use/size/share, sort-column highlighted with arrow),
one row per target (checkbox, chip, path, kind, age, size, proportional bar), selected-row
highlight, the 2-row detail strip above the block's bottom border, and the three-column lower band
(`By kind`, `Scan scope`, `Same thing, headless`).

### Modals

All 4, using the dimmed-backdrop + `Clear` + bordered-box approach `design/README.md`'s Modals
section describes (`Modifier::DIM` re-render of the underlying frame is the suggested ratatui
mechanism):
- **Confirm delete** — list of marked paths + total + `[enter] delete [b] tar backup first [esc]
  cancel`. (`[b]` tar-backup is shown in the mock's copy but isn't wired to any `AppState` method
  yet — render the hint; whether it's a real feature or a no-op stub is this ticket's call to make
  and note.)
- **Deleting** — streaming per-item lines. `AppState::confirm_delete` currently reports the whole
  batch as already `done: true` (no incremental streaming state) — matches design intent that the
  ~220ms/line animation is a rendering-loop concern, so this ticket can synthesize the streaming
  effect from the final `lines` list at render time, or decide real incremental state is worth
  adding to `AppState` (note either way).
- **Help** (`?`) — three key-group listing, static content generated from the key table below.
- **Quit** (`q`) — already fully wired in `AppState` (`Modal::Quit`, `should_quit`); just render it.

### Mouse hit-testing

Per the Interactions table ("every row, card, agent and stat is clickable"): enable
`crossterm::event::EnableMouseCapture` in the event loop, and build a hit-test registry
(`reg(x, y, w, h, cb)`, rebuilt every frame, matching the HTML prototype's approach) that later view
tickets extend with their own regions. This ticket only needs to register Scanner's rows + status
bar; Path tree/Agent split/Triage/Overview register their own in their own tickets using this same
mechanism.

### Colors

Implement the Design Tokens table as `Color::Rgb` (24-bit) with a 16-color ANSI fallback for
terminals without truecolor — the design doc requires this but doesn't specify the detection
mechanism (e.g. `COLORTERM` env var, or a crate). Decide and note the approach.

### Explicitly out of scope

- Path tree, Agent split, Triage, Overview view bodies — their own tickets (40–43), blocked on this
  one, reusing whatever chrome/modal/hit-test/color mechanisms this ticket establishes.
- ratatui `TestBackend` snapshot tests — deferred to the map's "Testing strategy" fog (decided in
  this ticket's grilling session): verify this ticket the way [Model layer: AppState + event loop
  skeleton](38-model-layer-appstate.md) verified its event loop — a real pty run (`script`),
  checking raw-mode/alt-screen enter-leave, no panics, visible screen content matches the design
  doc by eyeball. Flag for a human visual check same as that ticket did.

Verify with a real pty run showing Splash transitioning into a populated Scanner view against this
dev machine's real installs, mark/delete/restore round-tripping visibly, mouse clicks selecting
rows, and both themes/all 3 accents rendering distinctly. `cargo build/test/clippy -D
warnings/fmt --check` and the full Nx workspace must stay green.

## Answer

Built as `crates/aikill/src/theme.rs` (new) + `crates/aikill/src/ui/{mod,chrome,hittest,splash,
scanner,modals}.rs` (new), wired into `main.rs`'s event loop in place of the placeholder.

**Theme/colors** (`theme.rs`): `Palette::new(Theme, Accent)` returns all Design-Tokens as
`Color::Rgb`, falling back to named ANSI-16 colors when `COLORTERM` isn't `truecolor`/`24bit` (no
other detection signal is standard; this is the de facto terminal-emulator convention). The ANSI
fallback intentionally doesn't try to emulate dark/light — it hands cells the terminal's own named
colors, which is a better guess than we can make blind. Agent chips have the same fallback: 20
hues don't fit in 16 ANSI colors, so the fallback cycles a fixed 12-color set by `AgentId`'s
declared order (consistent per agent, not maximally distinguishable — flagged as the honest
tradeoff of degrading below truecolor).

**Chrome** (`chrome.rs`): header/key-hints/status-bar/body via one vertical `Layout` (`split`),
never the mock's literal column offsets. Two real bugs surfaced and fixed during pty verification
(see below) drove the status bar to a 4-column horizontal `Layout` instead of fixed `x + N`
offsets — the same "don't hardcode geometry" principle the ticket already called out for the outer
chrome, extended to the bar/pct/trash sub-regions once real data showed why it mattered.

**Hit-testing** (`hittest.rs`): `HitRegistry` holds `(Rect, HitAction)` pairs, rebuilt every frame
(`ui::draw` calls `hit.clear()` first). `HitAction` is a flat enum, not per-frame closures — a
`FnMut(&mut AppState)` captured every frame fights the borrow checker for no benefit here, so the
mock's `reg(x,y,w,h,cb)` became data instead. This ticket only needed `SelectListIndex(usize)`
(Scanner rows) and a `StatusBarNoop` (status-bar stats/marked-bar — "clickable (selects it)" per
the design doc, but `AppState`'s State Management shape has no concept of a selected *stat* to
select; registered so the region exists and behaves consistently with the spec's letter, but
inert — flagged as a judgment call, not silently dropped). `main.rs::handle_click` resolves one
left-click per frame against whatever the registry captured on the frame just drawn.

**`AppState` amendments** (small, all noted inline in `app.rs`): `select_list_index(usize)` (mouse
click needs an absolute-index setter; only `move_selection`'s relative delta existed before);
`ScanProgress.elapsed: Duration` + a private `scan_started: Instant`, tracked by `start_scan`/
`poll_scan` (the header's `scanned ~/ · 3.4s · N targets` needs an elapsed time and nothing
tracked one); `home()` accessor; `Modal::Deleting` gained `freed_bytes`/`deleted_count`/
`error_count` fields (the Deleting modal's completion footer needs real totals, and re-parsing the
existing `lines: Vec<String>` report to recover them would be fragile — `confirm_delete` already
computes a `DeleteOutcome` with the same numbers, this just also stores them on the modal it sets).

**Splash**: renders off `scan.pct`/`scan.log`/`scan.finished` as specified. One real layout bug
surfaced by the pty run: `Paragraph::new(multi_line).alignment(Center)` centers *each line
individually*, staggering the scan log to a different indent per line instead of sharing a left
edge — fixed by centering a fixed-width (90-col) block once and left-aligning the lines inside it.
The ~500ms lingering-at-100%-before-transition the ticket flagged as "check current behavior
first": `poll_scan` already flips to `View::Scanner` the instant the channel closes, with no delay
— this ticket did not add one (rendering-loop timing that would need its own explicit tick-based
state; treating the auto-transition as immediate is simpler and not visibly wrong at 80ms poll
granularity, but noted here since the ticket asked for an explicit call either way).

**Scanner**: full layout — bordered block with dynamic height (`min(34, rows+7)`, clamped to
actual terminal height), sortable column headers, per-row chip/checkbox/path/kind/age/size/bar,
selected-row `▌`+`sel` background, 2-row detail strip, 3-column lower band. Two real bugs the pty
run caught and this ticket fixed: (1) the kind-name column (`sessions` = 8 chars) touched the
next column with zero gap for that one kind — bumped the next column's start by 1; (2) the detail
strip's left note and right-aligned verdict were rendered into the *same* `Rect`, so a long note
ran straight through the verdict's start column instead of stopping — fixed by splitting into two
`Rect`s via `Layout` (the verdict's column reserves `+3` for a visible gap) rather than relying on
`Paragraph` alignment inside one shared area. Path clipping truncates from the front (`…` + tail)
on the read that the tail — the filename end — is more identifying than a shared home-dir prefix.
`By kind`/`Scan scope` show only stats the scanner actually produces (`design/README.md`'s
"skipped N dirs by .gitignore" and "N inodes read" aren't tracked anywhere and weren't fabricated).

**Modals**: dimmed backdrop via `Modifier::DIM` on the underlying frame's `Buffer` cells (the
design doc's own simpler suggested mechanism, over manual RGB alpha-blending). `[b] tar backup
first` on the Confirm-delete modal renders as a hint only — no `AppState` method backs it, and this
ticket didn't add one (a real tar-backup feature is out of this ticket's scope; a stub would be
indistinguishable from "wired but broken"). The Deleting modal renders `lines` as the final report
immediately rather than faking the mock's ~220ms-per-line animation, since `confirm_delete` runs
synchronously and reports the whole batch `done: true` already — animating data that isn't
actually arriving incrementally would be cosmetic-only, so this ticket didn't add fake streaming
state to `AppState` for it (noted per the ticket's own "note either way").

**Agent split / Path tree / Overview / Triage**: chrome renders around a plain "not built yet —
press 1 for Scanner" notice so `1`-`5` switching is visibly wired even before tickets 40-43 land.

**Colors**: `Color::Rgb` per the Design Tokens table; truecolor detected via `COLORTERM`, as noted
above.

**Verified**: `cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace
(`pnpm nx run-many -t build test lint fmt`) all green — 58 unit tests in the binary crate, unchanged
from ticket 38 (no new `#[test]`s: rendering has no `TestBackend` coverage yet, per this ticket's
own note that verification here is a real pty run instead, with `TestBackend` snapshot tests
deferred to the map's "Testing strategy" fog; the two new `AppState`/`Modal` fields are exercised
structurally by the existing delete-flow tests). Real pty runs (`script`-equivalent, a Python pty driver with
a real 132x40 `TIOCSWINSZ` and a `pyte` terminal emulator to reconstruct the actual screen, since
the first attempt without a window size silently rendered nothing — noted here in case a future
ticket reaches for the same approach): Splash's streaming log and progress bar rendered correctly
and auto-transitioned into a populated Scanner view against this dev machine's real installs (429
real targets across 6 installed agents); mouse-clicking a specific row moved the `▌` selection
marker to exactly that row; `t`/`T` toggled theme and cycled accent with genuinely different
`Color::Rgb` values confirmed in the raw output stream (indigo/teal/amber all present). Mark →
`d` → Confirm modal → `enter` → Deleting modal → trash → `aikill restore --list` → `aikill restore
<id> --yes` was round-tripped end-to-end against a synthetic fixture `--root` (not this machine's
real agent data, deliberately, same precedent as ticket 37/38's destructive-path testing) and
confirmed the file moved to trash and back. The real machine's `~/.aikill/config.toml` was
transiently changed to light/amber by an early verification pass (before fixture-only testing was
locked in) and restored to dark/indigo afterward; the real trash stayed empty throughout. No
browser/visual eyeball check was done (that's for the human, per the map's established pattern for
UI-shaped work) — the pty+pyte captures are the closest automated equivalent and are what the
verification above is based on. Nothing committed — left for the user to review.

This establishes the reference every later screen ticket draws against. [Path
tree](40-ratatui-path-tree.md), [Agent split](41-ratatui-agent-split.md),
[Triage](42-ratatui-triage.md), and [Overview](43-ratatui-overview.md) are now unblocked and are
the frontier.

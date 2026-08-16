Type: task
Status: resolved
Blocked by: 46

## Question

Apply [the shared mechanism + Scanner reference](46-shared-mechanism-scanner-reference.md)'s
pattern to Triage's card grid scrollbar (`ui/triage.rs`, already built on `ui/scroll.rs` from the
original build — this session's earlier work moved its offset/scrollbar logic into the shared
module, so this ticket only adds mouse interaction, not the visual glyph).

Grouped-row mapping per the map's Notes: a drag/click landing on a grid row (4 cards wide) selects
the first (leftmost) card in that row, updating `card_index`. Wheel scroll: decide during this
ticket whether one wheel tick steps by one card or by one row of cards (4 cards) — pick whichever
reads as more consistent with keyboard `↑`/`↓` on this view, document the call.

Verify end-to-end: arrow click, bare track click, a full drag sequence, and wheel scroll — against
enough found agents to overflow the 2-visible-row window and exercise the scroll path.

## Answer

Built and wired end-to-end into Triage's card grid; verified with a real pty run (below).

**`AppState`** (`app.rs`) gained two row-granular counterparts to `select_card_index`, next to it:
`select_card_row(row, row_width)` (jumps to the first/leftmost card of `row`, delegating to
`select_card_index` for the clamp and `list_index` reset) and `nudge_card_row(delta, row_width)`
(moves the current row by `delta`, clamped to `0..total_rows`, then calls `select_card_row`). Both
take `row_width` as a parameter rather than assuming 4 — the grid's column count is UI-layout
knowledge (`ui/triage.rs`'s new `pub(crate) const CARDS_PER_ROW`), not something `AppState` itself
should know.

**`ui/triage.rs`** gained `CardGridTrack { scroll: ScrollTrack, row_width: usize }` (mirrors Path
tree's `PathTreeTrack` shape: shared scrollbar geometry plus whatever extra this view's own
row→selection mapping needs) and `register_grid_hits`, called from `draw_grid` right after
`draw_scrollbar` — not `super::scroll::register_hits`, since that wires `list_index`-shaped
actions and this grid's scrollbar windows by row-of-cards against `card_index` instead (same
opt-in-registration reasoning ticket 46 established). `CARDS_PER_ROW` replaces the `4` that was
previously hardcoded three separate places in `draw_grid`'s layout math.

**`ui/hittest.rs`** gained `NudgeCardRow(isize)` and `ScrubCardRow(CardGridTrack)` — new variants
rather than reusing `NudgeListIndex`/`ScrubListIndex`, since a grid row isn't a `list_index`.

**`main.rs`**: `ActiveDrag` gained a `CardGrid(CardGridTrack)` arm alongside `List`/`PathTree`,
wired into the `Down`/`Drag` handlers the same way Path tree's ticket did, plus a
`scrub_to_card_row` helper mirroring `scrub_to_row`. `handle_click` dispatches `NudgeCardRow` to
`nudge_card_row` and treats `ScrubCardRow` as inert (drag-driven, like `ScrubListIndex`/
`ScrubPathTree`).

**Wheel-scroll step size** (the ticket's own open question): one wheel tick steps by one grid
**row** (`CARDS_PER_ROW` cards), not one card. Reasoning: the scrollbar's own windowing
(`window_offset(sel_row, total_rows, visible_rows)`) already operates at row granularity, and a
"nudge" naturally advances the window by one unit of whatever it's windowed in — matching how
ticket 46's `NudgeListIndex` advances a flat list by one *item* because that list windows by item.
Comparing to keyboard `↑`/`↓` (the ticket's suggested tie-breaker) turned out to be a false
signal: on Triage, `↑`/`↓` already drive the *detail strip*'s `list_index`, not `card_index` at
all — cards only move via `←`/`→` (one card at a time, an unrelated axis) — so there's no existing
per-card vertical nudge to mirror.

**Wheel-routing judgment call**: main.rs's wheel handler was previously a single unconditional
`state.move_selection(delta)` for every view. Since ticket 46 explicitly deferred "which block
owns wheel input when Triage has more than one simultaneously-visible scrollable block" to
whichever of this ticket or [Triage's detail strip](52-triage-detail-strip-scrollbar.md) lands second, and
this ticket is landing *first*, it claims wheel for the card grid outright (via a new
`wheel_scroll` helper that special-cases `View::Triage` to `nudge_card_row` and falls through to
`move_selection` everywhere else) rather than leaving it unclaimed — today the detail strip has no
scroll window at all, so the card grid is genuinely the only scrollable thing in Triage's view.
Ticket 52 inherits the job of deciding what happens once the detail strip also wants wheel input
(routing by hover position, ceding it back, or something else) — flagged there, not re-opened
here.

**Verification**: real pty run (`pty.fork()` + raw SGR mouse sequences + `pyte`, matching tickets
46/47's ad hoc precedent — no reusable harness) against a fixture home with 9 distinct found
agents (Claude, Codex, Gemini, Aider, Continue, Junie, Factory Droid, RovoDev, Qwen — one minimal
real file per adapter's detection path), giving 3 grid rows against a 2-visible-row window.
Selection was read back via the detail strip's title (`" {agent} · what aikill found "`), which
tracks `card_index` 1:1. Checked: arrow-down click steps Claude→Continue→Qwen one row at a time and
clamps at the last row (a third click stays on Qwen); arrow-up click steps back; a bare click at
the track's top/bottom jumps straight to the first/last row; a full press→drag-through-every-row→
release sequence starts on Claude and ends on Qwen; dragging 20 rows past the bottom edge clamps to
Qwen rather than misbehaving; wheel-down/up nudge and undo by one row, independent of any hit
region. All checks passed. `cargo build`/`clippy --all-targets`/`fmt --check`/`test` (99 unit + 3
CLI = 102 tests) all clean.

# aikill — Mouse-interactive scrollbars — Wayfinder map

Label: wayfinder:map

## Destination

Every scrollbar-bearing block in aikill's TUI — Targets (Scanner), Filesystem (Path tree),
Triage's card grid, Triage's per-agent detail strip, Agent split's sidebar (which gains the shared
scrollbar glyph in place of its `+N more` text), and Agent split's per-agent item list — responds
to the mouse: clicking an arrow nudges the selection by one step; clicking or dragging anywhere in
the track/thumb jumps/scrubs the selection to that row (uniform behavior, clamped to the track's
bounds if the cursor leaves it); mouse-wheel scroll also nudges the selection. "Done" is all six
blocks wired end-to-end with real interaction (not just the visual-only glyph `ui/scroll.rs`
already draws), verified, and covered by tests.

Path tree's Protected (keep-list) block is a separate, still-open question — see
[Windowing for Path tree's Protected block](issues/08-path-tree-protected-windowing.md) — since it
has no selection concept at all, so it may not belong in this "mouse-interactive scrollbar"
destination the same way the other six do.

## Notes

This map **carries execution** (its tickets build the thing, not just decide), matching this
repo's own prior convention in [`.scratch/aikill/map.md`](../aikill/map.md) (the original build).

**Interaction spec** — settled via a grilling session before this map was created; tickets build
against this, they don't re-decide it:

- **True drag, not click-only.** A mouse-down anywhere in a scrollbar's arrow/track/thumb column
  starts tracking; if the button stays held and the mouse moves before release, it continues as a
  live drag. No distinction between "grabbed the thumb" and "grabbed empty track" — behavior is
  uniform across the whole column.
- **Arrows**: a single nudge per click. No press-and-hold auto-repeat.
- **Track/thumb**: a bare click (released without moving) jumps the selection straight to the
  clicked row. If the mouse moves before release, it's a drag, continuously updating.
- **Cursor leaves the block mid-drag**: clamp to the track's valid range rather than cancelling
  the drag.
- **Mouse-wheel scroll** (`ScrollUp`/`ScrollDown`) also nudges the selection, riding the same
  event-loop plumbing this effort adds.
- **Grouped scrollbars** (Triage's 4-cards-per-row grid, Agent split's 2-lines-per-agent sidebar):
  a drag/click landing on a row selects the first item in that row.
- **Agent split's sidebar joins this effort**: it swaps its `+N more` text hint for the shared
  `ui/scroll.rs` glyph, so all six in-scope blocks share one mechanism.
- **Drag-in-progress state is transient**, local to the event loop (`main.rs`) — never `AppState`.
  A live drag drives the same selection setters (`select_list_index`/`select_card_index`/
  `select_agent_index`) the existing click pipeline already calls.

**Prior state this builds on**: commit `fix(aikill): render scroll windows in Targets/Filesystem
blocks` (this session, before this map was charted) extracted `ui/scroll.rs`'s
`window_offset`/`draw_scrollbar` — pure/visual-only, no mouse — from Triage's original hand-rolled
implementation, and wired it into Scanner and Path tree. Triage's card grid already had it from
the original build. Agent split's sidebar still has its own inline offset math and the `+N more`
text ticket 04 replaces.

**Two more blocks surfaced by a post-fix inventory sweep** (same session, after the commit above):
Agent split's per-agent item list (`ui/agent_split.rs::draw_item_list`) and Triage's per-agent
detail strip (`ui/triage.rs::draw_detail_strip`) have the *exact same* pre-fix bug — always render
from row 0, no offset, no scrollbar, selection can scroll off-screen with zero feedback — but
weren't caught by that commit because it only covered the two blocks the user originally reported
(Targets, Filesystem). [Mouse-interactive scrollbar: Agent split's item
list](issues/06-agent-split-item-list.md) and [Mouse-interactive scrollbar: Triage's detail
strip](issues/07-triage-detail-strip.md) fold the same visual fix directly into this map — no
sense wiring mouse onto a window that doesn't exist yet, and ticket 01's mechanism covers both in
one pass.

**Ticketing shape**: reference-then-repeat, mirroring how `.scratch/aikill/map.md` sequenced its
own scanner-adapter and ratatui-screen fog — one ticket builds the shared mechanism against
Scanner as the reference, one ticket per remaining view repeats the pattern, a final ticket
centralizes test coverage (same deferral `.scratch/aikill/issues/44-testing-strategy.md` used).

**Skills every session should consult**: `/grilling` + `/domain-modeling` only if implementation
surfaces a genuinely new decision this Notes section doesn't already answer — should be rare, the
interaction spec above is meant to be complete.

## Decisions so far

- [Shared mechanism + Scanner reference](issues/01-shared-mechanism-scanner-reference.md) — built
  and wired into Scanner's Targets block: `ui/scroll.rs` gained `ScrollTrack`/`row_to_index`
  (track-row→item-index, proportional across the full list) and an opt-in `register_hits` (kept
  separate from `draw_scrollbar` so Path tree/Triage don't get wrong mouse behavior wired in before
  their own tickets decide their row→index mapping); `ui/hittest.rs` gained
  `NudgeListIndex`/`ScrubListIndex`; `main.rs` gained transient drag state + `Drag`/`Up`/wheel event
  handling. Verified end-to-end via a real pty run (40-target fixture, every drag row checked
  against `row_to_index`'s prediction, both edge clamps, wheel independent of hit-testing).
- [Mouse-interactive scrollbar: Agent split's item
  list](issues/06-agent-split-item-list.md) — fixed the pre-existing render-from-row-0 bug and
  wired mouse interaction onto `ui/agent_split.rs::draw_item_list` in one pass; needed **no new
  `HitAction`** since the block already drove `list_index` (unlike Path tree/Triage's card grid),
  so ticket 01's `NudgeListIndex`/`ScrubListIndex`/`ActiveDrag::List` plumbing applied unchanged.
  Resolved the wheel-routing question ticket 04 left open: wheel stays exclusively on the
  sidebar (choosing an agent is the more frequent action; hover-based routing has no precedent in
  this codebase) — the item list keeps full arrow/track/drag support, just not wheel. Verified via
  a new `agent_split_item_list_overflow_shows_scrollbar` snapshot test plus a real pty run (26
  Claude targets overflowing a 132x40 window): arrow clicks, bare track click, a full drag landing
  proportionally on the true last item, drag-past-edge clamp, and wheel confirmed to drive the
  sidebar's agent (not the item list) both directions.
- [Windowing for Path tree's Filesystem block](issues/02-path-tree.md) — repeated ticket 01's
  pattern, but a `Dir`-row click needed a new `HitAction::ScrubPathTree` (not a reuse of
  `ScrubListIndex`, since a tree row isn't always a `list_index`): resolves to that `Dir`'s first
  descendant leaf, found by scanning forward through the flattened tree — falls out for free from
  how `flatten` already orders a `Dir`'s children immediately after it. Arrow clicks reuse
  `NudgeListIndex` unchanged (they nudge the raw `list_index`, same as `↑`/`↓`, never in tension
  with the `Dir` question). `HitAction` dropped `Copy` (kept `Clone`) to carry the per-frame
  `row → list_index` mapping. Verified with 5 new unit tests plus a real pty run against a
  two-level-nested fixture (`.claude` → `projects` → 35 leaves, plus a sibling leaf), sweeping
  every track row for both bare-click and full-drag, both edge clamps, and wheel scroll.
- [Triage's card grid](issues/03-triage-card-grid.md) — repeated ticket 01's pattern at
  row-of-cards granularity: `AppState` gained `select_card_row`/`nudge_card_row`
  (`row_width`-parameterized, not hardcoded to 4 — that's UI layout knowledge, now
  `ui/triage.rs::CARDS_PER_ROW`); new `HitAction::NudgeCardRow`/`ScrubCardRow` variants since a
  grid row isn't a `list_index`. Decided the two questions this ticket left open: wheel scroll
  steps by one **row** (4 cards), matching the scrollbar's own row-windowed geometry rather than
  keyboard `↑`/`↓` (which turned out to drive the *detail strip* on Triage, not cards at all — a
  false tie-breaker); and, since this ticket landed before [Triage's detail
  strip](issues/07-triage-detail-strip.md), it claims mouse-wheel input for the card grid outright
  (today the only scrollable block in Triage's view), leaving ticket 07 to decide what happens
  once the detail strip also wants it. Verified end-to-end via a real pty run (9-agent fixture, 3
  grid rows over a 2-visible-row window): arrow click + edge clamp, bare track click (top/bottom),
  a full drag sweep, drag-past-edge clamp, and wheel scroll, all read back through the detail
  strip's title text.
- [Agent split conversion](issues/04-agent-split-conversion.md) — converted the sidebar's `+N
  more` text hint to the shared scrollbar column, reclaiming its row (17 of 20 agents now visible
  at the 132x40 reference size, up from 16). Needed **no new `AppState` methods** — the degenerate
  case held: one agent per sidebar row means `select_agent_index`/`move_agent_selection` (already
  driving `←`/`→` and row clicks) *are* the jump/nudge transitions, unlike Triage's card grid or
  Path tree. New `HitAction::NudgeAgentIndex`/`ScrubAgentIndex` (the latter a bare `ScrollTrack`,
  no `row_width` wrapper needed) plus a `main.rs::AgentSidebar` drag arm. Claimed mouse-wheel for
  the sidebar outright (same reasoning as ticket 03's card-grid claim) since the item list has no
  scroll window yet — [ticket 06](issues/06-agent-split-item-list.md) inherits deciding what
  happens once it wants wheel too. Verified end-to-end via a real pty run (all 20 agents, since the
  sidebar lists every known agent regardless of found targets): arrow click, up/down; a bare track
  click; a full drag sweep landing on Trae (the true last agent, proportional across the *full*
  list — not the 17th agent visible in the window, which this ticket's own first test draft
  wrongly assumed); drag-past-edge clamp; wheel nudge/undo. `agent_split_populated`'s snapshot
  updated to match.
- [Mouse-interactive scrollbar: Triage's detail
  strip](issues/07-triage-detail-strip.md) — fixed the pre-existing render-from-row-0 bug and wired
  mouse interaction onto `ui/triage.rs::draw_detail_strip` in one pass, mirroring [Agent split's
  item list](issues/06-agent-split-item-list.md)'s pattern exactly; needed **no new `HitAction`**
  for the same reason (already drove `list_index`, already clamped per the selected card's agent).
  Resolved the wheel-routing question inherited from [Triage's card
  grid](issues/03-triage-card-grid.md): wheel stays on the card grid unconditionally, the symmetric
  answer to ticket 06's sidebar call (picking a card is the more frequent action; the strip already
  has full arrow/track/drag support from this ticket). Verified via a new
  `triage_detail_strip_overflow_shows_scrollbar` snapshot test plus a real pty run against this dev
  machine's real installs (Cursor's card, 198 targets overflowing the strip's ~11-row window):
  arrow click, bare track click, a full drag landing proportionally on the true last item,
  drag-past-edge clamp, and wheel confirmed to move the card selection (a row-of-4 nudge), not the
  strip's own row.

## Not yet specified

Nothing structural. A few implementation-level judgment calls are deliberately left to the owning
ticket to decide and document inline rather than pre-sliced into their own tickets (each is narrow
enough to resolve without further grilling):

- Whether drag/click sequences need live-pty verification or direct-call tests are sufficient —
  ticket 01 verified its own reference case with a real pty run (`pty.fork()` + SGR mouse sequences
  + `pyte`, ad hoc, not a reusable harness), matching this codebase's prior precedent; ticket 05
  still owns deciding whether that's the standing approach for the remaining five blocks.

## Out of scope

_(none identified yet)_

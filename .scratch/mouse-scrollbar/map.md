# aikill — Mouse-interactive scrollbars — Wayfinder map

Label: wayfinder:map

## Destination

Every scrollbar-bearing block in aikill's TUI — Targets (Scanner), Filesystem (Path tree),
Triage's card grid, and Agent split's sidebar (which gains the shared scrollbar glyph in place of
its `+N more` text) — responds to the mouse: clicking an arrow nudges the selection by one step;
clicking or dragging anywhere in the track/thumb jumps/scrubs the selection to that row (uniform
behavior, clamped to the track's bounds if the cursor leaves it); mouse-wheel scroll also nudges
the selection. "Done" is all four blocks wired end-to-end with real interaction (not just the
visual-only glyph `ui/scroll.rs` already draws), verified, and covered by tests.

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
- **Agent split joins this effort**: its sidebar swaps its `+N more` text hint for the shared
  `ui/scroll.rs` glyph, so all four blocks share one mechanism.
- **Drag-in-progress state is transient**, local to the event loop (`main.rs`) — never `AppState`.
  A live drag drives the same selection setters (`select_list_index`/`select_card_index`/
  `select_agent_index`) the existing click pipeline already calls.

**Prior state this builds on** (uncommitted, same repo, earlier this session): `ui/scroll.rs`'s
`window_offset`/`draw_scrollbar` are pure/visual-only, no mouse — used by Scanner, Path tree, and
Triage (ported from Triage's original hand-rolled implementation). Agent split still has its own
inline offset math and the `+N more` text this effort replaces.

**Ticketing shape**: reference-then-repeat, mirroring how `.scratch/aikill/map.md` sequenced its
own scanner-adapter and ratatui-screen fog — one ticket builds the shared mechanism against
Scanner as the reference, one ticket per remaining view repeats the pattern, a final ticket
centralizes test coverage (same deferral `.scratch/aikill/issues/44-testing-strategy.md` used).

**Skills every session should consult**: `/grilling` + `/domain-modeling` only if implementation
surfaces a genuinely new decision this Notes section doesn't already answer — should be rare, the
interaction spec above is meant to be complete.

## Decisions so far

_(none yet — no tickets resolved)_

## Not yet specified

Nothing structural. A few implementation-level judgment calls are deliberately left to the owning
ticket to decide and document inline rather than pre-sliced into their own tickets (each is narrow
enough to resolve without further grilling):

- Which block owns wheel-scroll input when more than one scrollable block is visible at once
  (ticket 01, since it wires wheel handling first).
- What a drag/click landing on a Path tree `Dir` row (not a `Leaf`) should select, since
  `list_index` is keyed to leaves only (ticket 02).
- Whether wheel scroll on Triage's grid steps by one card or one row of cards (ticket 03).
- Whether drag/click sequences need live-pty verification or direct-call tests are sufficient
  (ticket 05).

## Out of scope

_(none identified yet)_

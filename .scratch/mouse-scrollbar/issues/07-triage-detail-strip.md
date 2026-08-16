Type: task
Status: open
Blocked by: 01

## Question

Triage's per-agent detail strip (`ui/triage.rs::draw_detail_strip`, the strip pinned below the
card grid, listing the selected agent's targets) currently has no scroll window at all — it always
renders `items.iter().take(count)` from index 0, with no offset, and no scrollbar, despite already
tracking `state.selection.list_index` for row highlighting. Same bug as [Agent split's item
list](06-agent-split-item-list.md) and the same class the pre-map commit fixed for Scanner and
Path tree.

Fix it in one pass, same reasoning as ticket 06: give this block a real
`super::scroll::window_offset`-driven window and scrollbar glyph, *and* apply [the shared
mechanism ticket](01-shared-mechanism-scanner-reference.md)'s mouse pattern (arrow click,
track/thumb click-or-drag, wheel scroll) in the same ticket rather than two passes.

Note this strip renders inside Triage's fixed-height lower band (below the 2-row card grid), a
different constraint shape than the flat full-block viewports Scanner/Agent-split's item list use
— confirm the scrollbar glyph still fits inside that reserved height before wiring hit regions
against it.

Verify end-to-end: the scroll window itself (regression-test style matching
`scanner_overflow_shows_scrollbar`), plus arrow click, bare track click, a full drag sequence, and
wheel scroll — against an agent with enough targets to overflow the strip.

**Inherited from [Triage's card grid](03-triage-card-grid.md)**: that ticket landed first among
the two Triage tickets and, per the map's Notes, claimed mouse-wheel input for the card grid
outright (`main.rs`'s `wheel_scroll` special-cases `View::Triage` to nudge the grid — today the
only scrollable block in that view). This ticket is the one that makes Triage's view have *two*
simultaneously-visible scrollable blocks, so it owns deciding what wheel scroll does once both are
onscreen: keep it grid-only, route it by hover position (no existing precedent for
position-aware routing — every other wheel/click path in this codebase is either global or
hit-registry-driven), cede it to the strip instead, or something else — document the call here.

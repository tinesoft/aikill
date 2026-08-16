Type: task
Status: open
Blocked by: 01

## Question

Agent split's per-agent item list (`ui/agent_split.rs::draw_item_list`, the right-side "≈56%"
block listing the selected agent's targets) currently has no scroll window at all — it always
renders `items.iter().take(count)` from index 0, with no offset, and no scrollbar, despite already
tracking `state.selection.list_index` for row highlighting. This is the same bug [the
scrollbar-visibility fix](../../../crates/aikill/src/ui/scroll.rs) fixed for Scanner and Path tree
before this map existed — an agent with more targets than fit in this panel can have its selection
scroll off-screen with zero visual feedback.

Fix it in one pass rather than two: give this block a real `super::scroll::window_offset`-driven
window and scrollbar glyph (same shape as Scanner's Targets block), *and* apply [the shared
mechanism ticket](01-shared-mechanism-scanner-reference.md)'s mouse pattern on top (arrow click,
track/thumb click-or-drag, wheel scroll) — no reason to wire a visual-only scrollbar first and
then revisit it for mouse support in a later ticket, since ticket 01's mechanism already exists by
the time this one is picked up.

Verify end-to-end: the scroll window itself (selection never scrolls off-screen, matching the
regression-test style `crates/aikill/src/ui/snapshot_tests.rs`'s `scanner_overflow_shows_scrollbar`
already established), plus arrow click, bare track click, a full drag sequence, and wheel scroll —
against an agent with enough targets to overflow the block.

**Inherited from [Agent split's sidebar](04-agent-split-conversion.md)**: that ticket landed first
among the two Agent-split tickets and, per the map's Notes, claimed mouse-wheel input for the
sidebar outright (`main.rs`'s `wheel_scroll` special-cases `View::AgentSplit` to nudge the
sidebar's `agent_index` — today the only scrollable block in that view). This ticket is the one
that makes Agent split's view have *two* simultaneously-visible scrollable blocks, so it owns
deciding what wheel scroll does once both are onscreen — same open question [ticket
07](07-triage-detail-strip.md) inherited from ticket 03 for Triage; document the call here rather
than re-opening it on the map.

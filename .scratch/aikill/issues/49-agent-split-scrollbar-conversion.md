Type: task
Status: resolved
Blocked by: 46

## Question

Convert Agent split's sidebar (`ui/agent_split.rs`, `draw_sidebar`) from its `+N more` text hint
to the shared `ui/scroll.rs` scrollbar glyph, per the map's Notes — recompute its capacity math to
reclaim the row the text hint currently occupies (it reserves `inner.height.saturating_sub(1) / 2`
agent-slots when scrolling; with a column-based scrollbar instead of a row-based text hint, that
reservation goes away). This session already deduped the sidebar's offset math onto
`super::scroll::window_offset` — this ticket replaces its visual/interaction layer on top of that.

Then apply [the shared mechanism + Scanner reference](46-shared-mechanism-scanner-reference.md)'s
mouse pattern, with the same grouped-row rule as
[Triage's card grid](48-mouse-scrollbar-triage-card-grid.md): a drag/click landing on a row selects the first item
in it — degenerate here since Agent split has exactly one agent per row, so this mostly falls out
for free once the row math is right.

Verify end-to-end: arrow click, bare track click, a full drag sequence, and wheel scroll — against
enough agents (this map's own agent roster is large enough) to overflow the sidebar and exercise
the scroll path, plus a visual check that the reclaimed row is actually being used (one more
agent visible per screen than the old `+N more` layout showed).

## Answer

Converted `ui/agent_split.rs::draw_sidebar` from the `+N more` text hint to the shared
`ui/scroll.rs` scrollbar column, and wired mouse interaction end-to-end; verified with a real pty
run (below).

**Capacity math**: `capacity` is now simply `((inner.height / 2) as usize).max(1)` — the old
`scrolls`-gated row reservation (`inner.height.saturating_sub(1) / 2`) is gone, since the
scrollbar reserves a *column* now, not a *row*. A new `row_width` (`inner.width.saturating_sub(1)`
when scrolling, `inner.width` otherwise) takes its place for the row-content Rects, name/count/
size budget math, and the row's own hit region — mirroring Scanner's `draw_rows` `row_width`
pattern exactly.

**No new `AppState` methods needed** — the degenerate case the ticket predicted held exactly: one
agent per sidebar row means "jump to the row's first item" and "nudge by one row" *are*
`select_agent_index`/`move_agent_selection`, the same transitions `←`/`→` and a sidebar-row click
already drove. Unlike [Triage's card grid](48-mouse-scrollbar-triage-card-grid.md) (which needed
`select_card_row`/`nudge_card_row` because 4 cards share a row) or [Path
tree](47-mouse-scrollbar-path-tree.md) (which needed a `Dir`-to-leaf resolution), Agent split needed no new
selection-transition logic at all — only new hit-test plumbing.

**`ui/hittest.rs`** gained `NudgeAgentIndex(isize)` and `ScrubAgentIndex(super::scroll::ScrollTrack)`
— new variants (per ticket 46's own prediction) rather than reusing `NudgeListIndex`/
`ScrubListIndex`, since those drive `list_index`. `ScrubAgentIndex` carries a bare `ScrollTrack`
with no extra fields — no `row_width`-style wrapper needed, unlike `ScrubCardRow`'s
`CardGridTrack`, since a track row already *is* an agent index once mapped through
`scroll::row_to_index` (no row-of-N grouping to undo).

**`ui/agent_split.rs`** gained `register_sidebar_hits`, called from `draw_sidebar` right after
`super::scroll::draw_scrollbar` when `scrolls` — mirrors `triage.rs::register_grid_hits`'s shape.

**`main.rs`**: `ActiveDrag` gained an `AgentSidebar(ui::scroll::ScrollTrack)` arm, wired into the
`Down`/`Drag` handlers the same way ticket 46's `List` arm was, plus a `scrub_to_agent_index`
helper mirroring `scrub_to_row`. `handle_click` dispatches `NudgeAgentIndex` to
`move_agent_selection` and treats `ScrubAgentIndex` as inert (drag-driven).

**Wheel-routing judgment call**: Agent split has two scrollable blocks once this ticket lands (the
sidebar, and — per [ticket 51](51-agent-split-item-list-scrollbar.md), not yet resolved — the item list),
same shape as Triage's card-grid-vs-detail-strip question tickets 46/48 flagged. Since the item
list has no real scroll window yet (ticket 51's own bug to fix) and this ticket is landing first,
it claims wheel for the sidebar outright: `main.rs::wheel_scroll` gained a `View::AgentSplit` arm
calling `move_agent_selection`, alongside the existing `View::Triage` arm. Ticket 51 inherits
deciding what happens once the item list also wants wheel input, mirroring [ticket
52](52-triage-detail-strip-scrollbar.md)'s inherited job for Triage's detail strip.

**Verification**: real pty run (`pty.fork()` + raw SGR mouse sequences + `pyte`, matching tickets
46/47/48's ad hoc precedent — no reusable harness) against the full 20-agent roster (all agents
render regardless of found targets, so a minimal one-target fixture home was enough) at the
132x40 reference size, which already overflows the sidebar (17 of 20 agents visible, vs. 16 before
this ticket — the reclaimed row confirmed both by this pty run and by the updated
`agent_split_populated` snapshot). Checked, reading selection back through the item-list block's
title (`" {agent} · N paths "`): down-arrow click steps Claude→Codex, up-arrow undoes it; a bare
track click jumps straight to the clicked row's agent (Cline, mid-track); a full press→drag through
every track row→release sweep starting at the top lands on Trae — the true last of all 20 agents
(proportional-across-the-full-list per ticket 46's `row_to_index`, not the 17th agent visible in
the *window*, which this test's first draft wrongly assumed); dragging 20 rows past the bottom edge
clamps to Trae rather than misbehaving; wheel-down from Trae clamps; a fresh top-of-track click
back to Claude, then wheel-down/wheel-up nudge to Codex and back, independent of any hit region.
All checks passed. `cargo build`/`clippy --all-targets`/`fmt --check`/`test` (99 unit + 3 CLI = 102
tests, plus 24 `aikill-core` tests) all clean; `agent_split_populated`'s snapshot updated to match
(scrollbar column + `droid` now visible in place of `+ 5 more`).

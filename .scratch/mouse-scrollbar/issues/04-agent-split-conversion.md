Type: task
Status: open
Blocked by: 01

## Question

Convert Agent split's sidebar (`ui/agent_split.rs`, `draw_sidebar`) from its `+N more` text hint
to the shared `ui/scroll.rs` scrollbar glyph, per the map's Notes — recompute its capacity math to
reclaim the row the text hint currently occupies (it reserves `inner.height.saturating_sub(1) / 2`
agent-slots when scrolling; with a column-based scrollbar instead of a row-based text hint, that
reservation goes away). This session already deduped the sidebar's offset math onto
`super::scroll::window_offset` — this ticket replaces its visual/interaction layer on top of that.

Then apply [the shared mechanism + Scanner reference](01-shared-mechanism-scanner-reference.md)'s
mouse pattern, with the same grouped-row rule as
[Triage's card grid](03-triage-card-grid.md): a drag/click landing on a row selects the first item
in it — degenerate here since Agent split has exactly one agent per row, so this mostly falls out
for free once the row math is right.

Verify end-to-end: arrow click, bare track click, a full drag sequence, and wheel scroll — against
enough agents (this map's own agent roster is large enough) to overflow the sidebar and exercise
the scroll path, plus a visual check that the reclaimed row is actually being used (one more
agent visible per screen than the old `+N more` layout showed).

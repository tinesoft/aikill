Type: task
Status: open
Blocked by: 01

## Question

Apply [the shared mechanism + Scanner reference](01-shared-mechanism-scanner-reference.md)'s
pattern to Triage's card grid scrollbar (`ui/triage.rs`, already built on `ui/scroll.rs` from the
original build — this session's earlier work moved its offset/scrollbar logic into the shared
module, so this ticket only adds mouse interaction, not the visual glyph).

Grouped-row mapping per the map's Notes: a drag/click landing on a grid row (4 cards wide) selects
the first (leftmost) card in that row, updating `card_index`. Wheel scroll: decide during this
ticket whether one wheel tick steps by one card or by one row of cards (4 cards) — pick whichever
reads as more consistent with keyboard `↑`/`↓` on this view, document the call.

Verify end-to-end: arrow click, bare track click, a full drag sequence, and wheel scroll — against
enough found agents to overflow the 2-visible-row window and exercise the scroll path.

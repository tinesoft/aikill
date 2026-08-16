Type: task
Status: resolved
Blocked by: 46

## Question

Triage's per-agent detail strip (`ui/triage.rs::draw_detail_strip`, the strip pinned below the
card grid, listing the selected agent's targets) currently has no scroll window at all — it always
renders `items.iter().take(count)` from index 0, with no offset, and no scrollbar, despite already
tracking `state.selection.list_index` for row highlighting. Same bug as [Agent split's item
list](51-agent-split-item-list-scrollbar.md) and the same class the pre-map commit fixed for Scanner and
Path tree.

Fix it in one pass, same reasoning as ticket 51: give this block a real
`super::scroll::window_offset`-driven window and scrollbar glyph, *and* apply [the shared
mechanism ticket](46-shared-mechanism-scanner-reference.md)'s mouse pattern (arrow click,
track/thumb click-or-drag, wheel scroll) in the same ticket rather than two passes.

Note this strip renders inside Triage's fixed-height lower band (below the 2-row card grid), a
different constraint shape than the flat full-block viewports Scanner/Agent-split's item list use
— confirm the scrollbar glyph still fits inside that reserved height before wiring hit regions
against it.

Verify end-to-end: the scroll window itself (regression-test style matching
`scanner_overflow_shows_scrollbar`), plus arrow click, bare track click, a full drag sequence, and
wheel scroll — against an agent with enough targets to overflow the strip.

**Inherited from [Triage's card grid](48-mouse-scrollbar-triage-card-grid.md)**: that ticket landed first among
the two Triage tickets and, per the map's Notes, claimed mouse-wheel input for the card grid
outright (`main.rs`'s `wheel_scroll` special-cases `View::Triage` to nudge the grid — today the
only scrollable block in that view). This ticket is the one that makes Triage's view have *two*
simultaneously-visible scrollable blocks, so it owns deciding what wheel scroll does once both are
onscreen: keep it grid-only, route it by hover position (no existing precedent for
position-aware routing — every other wheel/click path in this codebase is either global or
hit-registry-driven), cede it to the strip instead, or something else — document the call here.

## Answer

Fixed the pre-existing render-from-row-0 bug and wired mouse interaction onto
`ui/triage.rs::draw_detail_strip` in one pass, mirroring [Agent split's item
list](51-agent-split-item-list-scrollbar.md)'s pattern exactly.

**Scroll window + scrollbar**: `draw_detail_strip` now computes `total`/`capacity`/`offset` via
`super::scroll::window_offset` (`capacity = list_height`, the strip's row budget after reserving
the bottom row for the action-hint line), iterates `items.iter().skip(offset).take(count)` instead
of always from `0`, and reserves a `row_width = inner.width.saturating_sub(1)` column for the
scrollbar when `scrolls` — `cluster_col`/`note_col`/`path_budget` now key off `row_width` instead
of the raw `inner.width` so the path/note/cluster columns still fit. `super::scroll::draw_scrollbar`
+ `super::scroll::register_hits` are called against a `list_area` Rect scoped to just the item
rows (excluding the reserved hint row), confirming the note in this ticket's own body: the
scrollbar glyph fits cleanly inside the strip's fixed-height lower band without touching the hint
line below it.

**No new `HitAction` needed**, same reasoning as ticket 51: this block already drove
`state.selection.list_index` via `HitAction::SelectListIndex` before this ticket, and
`select_list_index`'s `View::Triage` arm already clamps against the *currently selected card's*
target count — so `NudgeListIndex`/`ScrubListIndex`/`ActiveDrag::List` from [the shared mechanism
ticket](46-shared-mechanism-scanner-reference.md) apply completely unchanged, zero `main.rs`
changes beyond the wheel doc-comment update below.

**Wheel-routing call** (inherited from [Triage's card grid](48-mouse-scrollbar-triage-card-grid.md)): wheel stays
on the card grid unconditionally, matching [Agent split's item
list](51-agent-split-item-list-scrollbar.md)'s symmetric answer for the sidebar-vs-item-list split. Reasoning:
picking which agent's card to inspect is the more frequent action in this view, and the detail
strip already has full arrow/track/drag mouse support from this same ticket — inventing
hover-based routing would be a bigger call than this ticket should make un-grilled, and there's no
precedent for it anywhere else in this codebase (every other wheel/click path is global or
hit-registry-driven, never cursor-position-aware). `main.rs::wheel_scroll`'s doc comment now
records this explicitly; no behavior change to `wheel_scroll`'s `View::Triage` arm itself (it
already special-cased the card grid since ticket 48).

**Verification**: added `ui::snapshot_tests::triage_detail_strip_overflow_shows_scrollbar` (mirrors
`agent_split_item_list_overflow_shows_scrollbar`, reusing `overflow_targets()` — all 60 are
`AgentId::Claude`, the only agent found in that fixture, so `card_index` 0 selects it and the strip
overflows on its own; render at the full 132x40 reference size since the fixed 22-row card grid
leaves no room for a detail strip at the other tests' shorter `OVERFLOW_HEIGHT`). Plus a real pty
run (`pty.fork()` + raw SGR mouse sequences + `pyte`, matching tickets 46-51's ad hoc precedent)
against this dev machine's real installs, Triage view, Cursor's card selected (198 real targets,
overflowing the strip's ~11-row visible window): a down-arrow click stepped the selection from
`Cache` to `Code Cache`; a bare mid-track click jumped straight to a proportionally-correct row
near the bottom of the list; a full drag sweep from the track's top to its bottom landed on the
true last item (`User/workspaceStorage/...`, proportional across the *full* 198-item list); dragging
further past the bottom edge clamped to that same last item rather than misbehaving; a
wheel-down/wheel-up pair confirmed wheel moves the *card* selection (Cursor → Zed, a full
row-of-4 nudge per ticket 48's existing row-stepping design → back to Claude, the first card in
row 0) rather than the detail strip's own `list_index`, confirming the wheel-routing call above.
All checks passed, no panics, clean pty exit. `cargo build`/`clippy --all-targets -D
warnings`/`fmt --check`/`test` (101 unit + snapshot tests in the binary crate, up from 100, plus 24
`aikill-core` tests) all clean. Nothing committed — left for the user to review. [Path tree's
Protected block windowing](53-path-tree-protected-windowing.md) and [Test
coverage](50-mouse-scrollbar-test-coverage.md) (now unblocked) are the remaining frontier.

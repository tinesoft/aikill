Type: task
Status: resolved
Blocked by: 46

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
mechanism ticket](46-shared-mechanism-scanner-reference.md)'s mouse pattern on top (arrow click,
track/thumb click-or-drag, wheel scroll) — no reason to wire a visual-only scrollbar first and
then revisit it for mouse support in a later ticket, since ticket 46's mechanism already exists by
the time this one is picked up.

Verify end-to-end: the scroll window itself (selection never scrolls off-screen, matching the
regression-test style `crates/aikill/src/ui/snapshot_tests.rs`'s `scanner_overflow_shows_scrollbar`
already established), plus arrow click, bare track click, a full drag sequence, and wheel scroll —
against an agent with enough targets to overflow the block.

**Inherited from [Agent split's sidebar](49-agent-split-scrollbar-conversion.md)**: that ticket landed first
among the two Agent-split tickets and, per the map's Notes, claimed mouse-wheel input for the
sidebar outright (`main.rs`'s `wheel_scroll` special-cases `View::AgentSplit` to nudge the
sidebar's `agent_index` — today the only scrollable block in that view). This ticket is the one
that makes Agent split's view have *two* simultaneously-visible scrollable blocks, so it owns
deciding what wheel scroll does once both are onscreen — same open question [ticket
52](52-triage-detail-strip-scrollbar.md) inherited from ticket 48 for Triage; document the call here rather
than re-opening it on the map.

## Answer

Fixed the pre-existing overflow bug and wired mouse interaction onto `ui/agent_split.rs::draw_item_list`
in one pass, per the ticket's own reasoning.

**Scroll window + scrollbar**: `draw_item_list` now computes `total`/`capacity`/`offset` via
`super::scroll::window_offset` exactly like Scanner's `draw_rows` (`capacity = inner.height as
usize`, `offset = window_offset(state.selection.list_index, total, capacity)`), iterates
`items.iter().skip(offset).take(count)` instead of always from `0`, and reserves a `row_width =
inner.width.saturating_sub(1)` column for the scrollbar when `scrolls` — the `path_budget`/
`cluster_col` math that used to key off `inner.width` now keys off `row_width` so the path/age/
size/risk cluster still fits. `super::scroll::draw_scrollbar` + `super::scroll::register_hits` are
called at the end, same shape as every other reference-ticket block.

**No new `HitAction` needed.** `main.rs`'s `ActiveDrag` doc comment had already predicted this:
`ActiveDrag::List` covers every `list_index`-driven block, and this item list already drove
`state.selection.list_index`/`HitAction::SelectListIndex` before this ticket (unlike Path tree's
`Dir`-vs-leaf rows or Triage's card-grid rows) — `select_list_index` was already clamping against
the *current agent's* target count (`app.rs`), so the existing `NudgeListIndex`/`ScrubListIndex`
plumbing from [the shared mechanism ticket](46-shared-mechanism-scanner-reference.md) applies
completely unchanged. Arrow click, bare track click, and drag (including the existing
`ActiveDrag::List` arm in `main.rs`) all worked with zero `main.rs` changes.

**Wheel-routing call** (the question inherited from [Agent split's
sidebar](49-agent-split-scrollbar-conversion.md)): wheel stays on the sidebar, unconditionally, even now that
the item list has its own scroll window. Reasoning: choosing an agent (the sidebar's job) is the
more frequent action in this view, the item list already has full arrow/track/drag mouse support
from this same ticket, and hover-based routing has no precedent anywhere else in this codebase
(every other wheel/click path is either global or driven by the hit registry, never by which panel
the cursor happens to sit over) — inventing that mechanism felt like a bigger call than this
narrow ticket should make un-grilled. `main.rs::wheel_scroll`'s doc comment now records this
explicitly; no behavior change from ticket 49's landing. [Triage's detail
strip](52-triage-detail-strip-scrollbar.md) inherits the identical question and, if it wants a different
answer, is free to diverge — this ticket doesn't force symmetry.

**Verification**: added `ui::snapshot_tests::agent_split_item_list_overflow_shows_scrollbar`
(mirrors `scanner_overflow_shows_scrollbar`, reusing the existing `overflow_targets()` — all 60
are `AgentId::Claude`, so they overflow the item list specifically without touching the sidebar's
own separate scroll window). Plus a real pty run (`pty.fork()` + raw SGR mouse sequences + `pyte`,
matching tickets 46-49's ad hoc precedent) against a 25-project Claude fixture home (26 targets,
overflowing the ~17-row visible window at 132x40): down-arrow click steps selection 0→1→2, up-arrow
undoes one step; a bare track click jumps straight to the clicked row; a full press→drag sweep
from the track's top to its bottom row lands on the true last item (index 25, proportional across
the *full* list per `row_to_index`, matching the window's trailing edge); dragging further past the
bottom edge clamps rather than misbehaving; a wheel-down/wheel-up pair over the item list changes
the *sidebar's* agent (Claude → Codex → back to Claude) rather than the item list's own selection,
confirming the wheel-routing call above. All checks passed. `cargo build`/`clippy
--all-targets`/`fmt --check`/`test` (100 unit + 3 CLI = 103 tests, plus 24 `aikill-core` tests) all
clean.

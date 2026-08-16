Type: task
Status: resolved
Blocked by: 46

## Question

Apply [the shared mechanism + Scanner reference](46-shared-mechanism-scanner-reference.md)'s
pattern to Path tree's Filesystem block (`ui/path_tree.rs`).

Same row→index mapping shape as Scanner (a flat row viewport), but Path tree's rendered rows mix
`Dir` and `Leaf` entries, and `list_index` is keyed to a leaf's position in `visible_targets()`,
not its row position in the rendered (flattened) tree — mirrors the `selected_pos` lookup already
added to `draw_filesystem_block` this session (`rows.iter().position(...)` matching the selected
leaf). A drag/click landing on a `Dir` row (not a `Leaf`) needs a rule, since `list_index` can't
point at a directory: decide during this ticket (nearest leaf below, nearest leaf above, or first
descendant leaf are all reasonable — pick one, document the call in the resolution) rather than
treating it as open fog.

Verify end-to-end the same way [the reference ticket](46-shared-mechanism-scanner-reference.md)
did: arrow click, bare track click, a full drag sequence, and wheel scroll — against a target set
with enough nested depth to exercise both `Dir` and `Leaf` rows in the drag path.

## Answer

Built and wired end-to-end into Path tree's Filesystem block; verified with unit tests plus a real
pty run (below).

**Judgment call — the `Dir`-row rule**: a drag/click landing on a `Dir` row selects **its first
descendant leaf**, found by scanning forward through the flattened tree. This falls out almost for
free from how [`flatten`](../../../crates/aikill/src/ui/path_tree.rs) already works: a `Dir`'s
children are always emitted immediately after it, so "first row that's a `Leaf`, scanning forward
from the `Dir`'s own row" *is* "first descendant leaf" — no separate tree walk needed, and it
always terminates (every `Dir` has at least one descendant leaf, per `finalize`). Computed as
`row_to_leaf_mapping` — one right-to-left pass building a `row → list_index` array where a `Leaf`
row maps to its own index and a `Dir` row maps to `out[i + 1]` (the very next row's answer, which
is exactly its first child's answer, recursively).

**Why a new `HitAction` variant instead of reusing `ScrubListIndex`**: `ScrubListIndex` (from
[the reference ticket](46-shared-mechanism-scanner-reference.md)) treats `row_to_index`'s output as
a `list_index` directly — true for Scanner's flat list, but Path tree's track spans *tree* rows
(`Dir`s mixed with `Leaf`s, matching what the visible window/thumb already count, per
`draw_filesystem_block`'s existing `total = rows.len()`), so the row a click resolves to may not be
a `list_index` at all. Added `HitAction::ScrubPathTree(PathTreeTrack)`, carrying the shared
`ScrollTrack` geometry plus this frame's `row_to_leaf: Rc<[usize]>` mapping (captured at `Down` so a
drag keeps resolving rows against the same frame's tree shape, matching the reference ticket's
"captured geometry, not a fresh hit-test" approach). This is the "own variant, if their row→index
mapping isn't `list_index`-shaped" case the reference ticket's Answer flagged as possible for this
ticket. `HitAction` dropped `Copy` (kept `Clone`) since `Rc<[usize]>` isn't `Copy` — the one other
call site that relied on `Copy` (Path tree's own bulk-action buttons, registering the same action
twice) now clones explicitly.

**Shared geometry, split registration**: factored `scroll::hit_regions` (arrow/track rects) out of
`scroll::register_hits` so both the generic `ScrubListIndex` path and Path tree's own
`ScrubPathTree` registration draw hit regions from the same geometry `draw_scrollbar` paints,
without duplicating the arrow/track rect math a second time.

**Arrow clicks reuse `NudgeListIndex` unchanged** (not `ScrubPathTree`): they nudge the raw
`list_index` via `move_selection`, same as `↑`/`↓`, which already walk `visible_targets()`'s sort
order rather than the visual tree order (this view's existing, pre-mouse design — see the file's
own doc comment) — arrows were never in tension with the `Dir`-row question.

**Verification**:
- Unit tests (`ui::path_tree::tests`, 5 new) cover `row_to_leaf_mapping` directly: identity on an
  all-leaf tree, a `Dir` mapping to its first child, two nested "empty-looking" `Dir`s collapsing
  to the one real leaf beneath them, siblings each getting their own first descendant, and
  `PathTreeTrack::list_index_for_row` composing the track-geometry math with the leaf lookup.
- Real pty run (`pty.fork()` + SGR mouse sequences + `pyte`, matching the reference ticket's ad hoc
  approach — `ticket 50` still owns deciding the standing approach for later tickets), against a
  fixture home with 35 nested Claude project targets under `.claude/projects/` plus one sibling
  `.claude/shell-snapshots` leaf — giving a two-level-deep tree (`.claude` → `projects` → 35
  leaves, plus `.claude` → `shell-snapshots`) to exercise the `Dir`-row rule at both nesting
  levels. Checked: an arrow-down click nudges by exactly one; a bare click swept across *every*
  track row lands on the row `row_to_index` predicts, resolved through `row_to_leaf` (both `Dir`
  rows in this fixture — `.claude` and `projects` — correctly resolve to `-Users-dev-proj-00`); a
  full press→drag×N→release sequence checked at every row matches the same prediction; dragging
  past both the top and bottom block edges clamps to the first/last item; wheel-down/up nudge and
  undo (checked from a non-edge row, since bounded clamping at either end can hide a true no-op).
  All checks passed. `cargo build`/`clippy`/`fmt --check`/`test` (96 tests: 5 new + 91 prior) all
  clean.

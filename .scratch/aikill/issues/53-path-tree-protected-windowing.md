Type: grilling
Status: resolved

## Question

Path tree's Protected block (`ui/path_tree.rs::draw_protected`) lists the user's keep-list glob
patterns (`state.config.keep_list`, hand-edited in `config.toml`, unbounded length). It currently
truncates silently once patterns exceed the block's height — no scrollbar, and unlike every other
overflowing block in this app, not even a "+N more" fallback line.

Unlike every block this map's other tickets cover, keep-list entries have **no selection concept**
at all — there's no `list_index` (or any other `AppState` field) pointing at "the current
pattern," so the selection-driven `window_offset`/drag/click mechanism [the shared mechanism
ticket](46-shared-mechanism-scanner-reference.md) builds doesn't have anything to derive a window
from. Before this can be ticketed as a build task, a real decision is needed:

1. Does this block even belong in "mouse-interactive scrollbar" territory, or is a passive
   overflow indicator enough — e.g. Overview's `By agent` list's "+N more" precedent
   (`ui/overview.rs::draw_by_agent`), which has the identical "nothing to select, so nothing to
   scroll *to*" shape per that module's own doc comment?
2. If it should scroll, what drives the window — a new selectable-pattern concept added to
   `AppState` (a real state-layer change, not just a UI one), or something simpler like a
   passively-scrolling/paginated display with no persisted position?
3. Does clicking `+ add pattern [k]` (the existing `$EDITOR`-shelling feature) still make sense
   once there's more than one screenful of patterns, or does that interaction change too?

Resolve via `/grilling` — this genuinely wasn't decided during this map's charting session, and
guessing an answer here would mean re-deciding UX the way the map's own Notes say not to.

## Answer

Resolved via `/grilling`, two rounds:

1. **Not scrollbar territory.** `ui/scroll.rs::window_offset` is always selection-derived — every
   one of the six resolved mouse-scrollbar tickets is a mechanical reuse of that mechanism, and
   this block has no selection to derive a window from. Inventing a new mechanism (a fabricated
   "selected pattern" concept in `AppState`, or a novel transient-scroll-position primitive with no
   precedent anywhere in the codebase) for what's a hand-typed, naturally-small list wasn't worth
   it. Went with the existing precedent instead: Overview's `By agent` block
   (`ui/overview.rs::draw_by_agent`) already has the identical "nothing to select, so nothing to
   scroll to" shape and solves it with a static `+ N more` line. This answers Q1 and makes Q2 moot
   — no window-driving mechanism needed at all.
2. **`+ add pattern` always reachable, last row.** Grounding the question surfaced a real dead-end
   bug: `[k]` opening `$EDITOR` is mouse-click-only (`k` is already the global move-up alias, no
   keyboard fallback), and the pre-existing code only drew the `+ add pattern` row `if y < inner.y
   + inner.height` — so once patterns exactly filled or overflowed the block, there was no way
   left to add a new pattern at all. Fixed by always reserving a footer row for `+ add pattern`
   (bottom-most, fixed position), with a `+ N more` line above it only when patterns are actually
   truncated.

No new `AppState` state, no new `HitAction` variants (reuses the existing
`HitAction::OpenKeepListEditor`) — `/domain-modeling` wasn't needed.

**Implemented** in `crates/aikill/src/ui/path_tree.rs::draw_protected`: row budget now reserves 1
row for `+ add pattern` always, plus 1 more for `+ N more` only when `state.config.keep_list` won't
fit in the remaining space. New snapshot test
`path_tree_protected_overflow_shows_more_line` (30-pattern fixture, a 26-row terminal) covers the
overflow path; confirmed both the `+ N more` line and `+ add pattern [k]` render correctly rather
than one silently disappearing. `cargo build/test/clippy -D warnings/fmt --check` and the full Nx
workspace pipeline green (111 unit/snapshot tests in the binary crate, up from 110). Nothing
committed as part of resolving the ticket itself — see the map for commit status.

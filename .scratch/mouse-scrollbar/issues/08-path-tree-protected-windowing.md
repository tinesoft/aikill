Type: grilling
Status: open

## Question

Path tree's Protected block (`ui/path_tree.rs::draw_protected`) lists the user's keep-list glob
patterns (`state.config.keep_list`, hand-edited in `config.toml`, unbounded length). It currently
truncates silently once patterns exceed the block's height — no scrollbar, and unlike every other
overflowing block in this app, not even a "+N more" fallback line.

Unlike every block this map's other tickets cover, keep-list entries have **no selection concept**
at all — there's no `list_index` (or any other `AppState` field) pointing at "the current
pattern," so the selection-driven `window_offset`/drag/click mechanism [the shared mechanism
ticket](01-shared-mechanism-scanner-reference.md) builds doesn't have anything to derive a window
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

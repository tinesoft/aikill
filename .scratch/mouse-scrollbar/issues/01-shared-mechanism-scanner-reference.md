Type: task
Status: open

## Question

Build the shared mouse-interactive scrollbar mechanism per [the map](../map.md)'s Notes
(interaction spec already settled — don't re-decide it), and wire it end-to-end into Scanner's
Targets block as the reference implementation. Mirrors how the original build's
[`.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md`](../../aikill/issues/39-ratatui-chrome-splash-scanner.md)
established shared chrome/hit-test conventions before per-view tickets repeated them.

Concretely:

- **`main.rs` event loop**: currently only handles `MouseEventKind::Down(MouseButton::Left)` — add
  `MouseEventKind::Drag(MouseButton::Left)`, `MouseEventKind::Up(MouseButton::Left)`,
  `MouseEventKind::ScrollUp`, `MouseEventKind::ScrollDown` (all four currently fall into the
  unhandled `_` catch-all). Introduce transient drag-tracking state local to the event loop (not
  `AppState`) — which scrollbar is being dragged, and whatever geometry is needed to map a row
  back to a selection index.
- **`ui/hittest.rs`**: new `HitAction` variants for arrow-nudge (up/down, one step) and
  track/thumb interaction (jump-to-row on a bare click; the same action continues driving
  selection on subsequent `Drag` events per the map's "uniform column" rule).
- **`ui/scroll.rs`**: `draw_scrollbar` currently takes no `&mut HitRegistry` and is purely visual
  — it needs to register its own hit regions (arrows + track rows), and callers need the inverse
  of `window_offset`: given a clicked/dragged row within a track of a known offset/total/capacity,
  which item index does that correspond to. Clamp to the track's valid range per the map's
  cursor-leaves-the-block rule.
- **Wheel scroll**: wire `ScrollUp`/`ScrollDown` to nudge the active view's selection by one step,
  using the same setters the arrow-click path uses. Decide and document which block owns wheel
  input if more than one scrollable block could be visible at once (Scanner only has the one
  scrollable block, so this ticket's own reference case is unambiguous — document the rule for
  later tickets to follow).
- **Wire into Scanner's Targets block**: arrow clicks nudge `list_index`; track/thumb click-or-drag
  jumps/scrubs `list_index` to the corresponding row; wheel scroll nudges `list_index`.
- **Verify end-to-end**, matching this codebase's existing precedent for mouse features (real pty
  run, per `.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md`'s and later screen
  tickets' verification approach): arrow click, a bare track click (jump, no drag), a full
  press-move-release drag sequence, and wheel scroll, all against a real or fixture target list
  long enough to overflow the block.

Blocks [Path tree](02-path-tree.md), [Triage's card grid](03-triage-card-grid.md), and
[Agent split](04-agent-split-conversion.md) — they repeat this ticket's pattern rather than
re-deriving it.

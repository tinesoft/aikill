Type: task
Status: resolved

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

## Answer

Built and wired end-to-end into Scanner's Targets block; verified with a real pty run (below).

**`ui/scroll.rs`** gained the row→index side of the mechanism, kept separate from `draw_scrollbar`
itself:

- `ScrollTrack { track: Rect, total: usize }` — a scrollbar's track geometry (its rows, excluding
  the arrow rows) plus the item count it spans. `ScrollTrack::row_in_track(row)` clamps any
  absolute row into `0..track.height`, which is what makes the "cursor leaves the block" clamp
  work for free — it's the same clamp whether `row` came from inside or far outside the track.
- `row_to_index(row_in_track, track_h, total)` — the inverse of `window_offset`: maps a track row
  proportionally across the *full* item range (not the currently-visible window). **Judgment
  call**: the map's Notes say "no distinction between grabbed the thumb and grabbed empty track,"
  which settles thumb-vs-track but not what the proportion is *of*. I read "jumps the selection
  straight to the clicked row" as meaning the whole track always spans the whole list, so a click
  at the track's exact midpoint always lands near the list's midpoint regardless of where the
  visible window currently sits — verified this holds even deep into the scrolled region (see the
  pty trace below, which sweeps every track row and checks each lands exactly on this formula's
  prediction).
- `register_hits(hit, area, total, capacity)` — a **separate, opt-in** function from
  `draw_scrollbar`, not a `&mut HitRegistry` parameter added to `draw_scrollbar` itself as the
  ticket's own text suggested. Reason for the deviation: `draw_scrollbar` is also called by Path
  tree (rows mix `Dir`/`Leaf`, `list_index` keyed to leaves only — ticket 02 hasn't decided the
  Dir-click rule yet) and Triage's card grid (windows by row-of-cards against `card_index`, not
  `list_index`, at all). Folding hit registration into `draw_scrollbar` unconditionally would have
  wired *wrong* mouse behavior into those two views today (e.g. Path tree's arrows silently
  nudging `list_index` while the view actually navigates a flattened tree) instead of leaving them
  inert until their own tickets. `draw_scrollbar`'s signature is unchanged; callers ready for mouse
  call `register_hits` alongside it. Tickets 02/03 will each add their own call (or their own
  variant, if their row→index mapping isn't `list_index`-shaped) once they've made that call.

**`ui/hittest.rs`** gained two `HitAction` variants: `NudgeListIndex(isize)` (arrow click, fires
`AppState::move_selection` once, no press-and-hold repeat) and `ScrubListIndex(ScrollTrack)`
(track/thumb click-or-drag). Both dispatch through `AppState`'s existing view-aware
`move_selection`/`select_list_index` rather than anything scanner-specific, so tickets 02/06/07
(the other `list_index`-driven blocks) can reuse `NudgeListIndex`/`ScrubListIndex` as-is; ticket
03/04's `card_index`/`agent_index`-driven scrollbars will need their own variants, mirroring this
shape rather than reusing these two.

**`main.rs`** added transient drag state (`Option<ui::scroll::ScrollTrack>`, local to
`drive_event_loop`, never `AppState`) plus `MouseEventKind::Drag(Left)`/`Up(Left)`/`ScrollUp`/
`ScrollDown` arms (previously all four fell into the unhandled `_` catch-all). `Down` on a
`ScrubListIndex` hit both applies the jump immediately and arms the drag state; every subsequent
`Drag` event re-applies the same row→index mapping against the *captured* track geometry (not a
fresh hit-test, which wouldn't have an entry for rows outside the block); `Up` clears it. Wheel
scroll bypasses hit-testing entirely — `ScrollUp`/`ScrollDown` unconditionally call
`move_selection(∓1)`, since Scanner has only the one scrollable block, this ticket's own reference
case can't need routing. **Deferred as fog**: which block owns wheel input once a view has more
than one simultaneously-visible scrollable block (Triage: card grid + detail strip) is left for
whichever of tickets 03/07 lands second.

**Judgment call on arrow-vs-track drag continuation**: the map's Notes describe arrows and
track/thumb as one uniform column for drag-*start* purposes, but also say "Arrows: a single nudge
per click. No press-and-hold auto-repeat" — which forecloses an arrow click turning into a
continued scrub if the mouse moves after `Down`. Implemented as: `NudgeListIndex` fires once on
`Down` and never arms drag state (so pressing an arrow and dragging off it does nothing further);
only `ScrubListIndex` arms dragging. This reads as the intended meaning of "uniform column" (no
thumb-vs-empty-track distinction) rather than arrows also being drag-scrubbable.

**Verification**: real pty run (`pty.fork()` + raw SGR mouse sequences + `pyte` for screen capture,
mirroring this codebase's prior `script`/pty-driven verification precedent) against a fixture home
with 40 Claude project targets (enough to overflow an 18-row window). Checked: arrow-down/up click
each nudge by exactly one; a bare track click lands exactly where `row_to_index` predicts; a full
press→drag×N→release sequence checked at *every* track row lands exactly on `row_to_index`'s
prediction for that row (not just start/end — this is what caught that screen-row position alone
is a bad proxy once the window's scrolled, since `window_offset` pins the selection to the
window's trailing edge, so the fixture's target *name* was asserted instead); dragging past both
the top and bottom block edges clamps to the first/last item rather than misbehaving; release
doesn't re-fire the jump; wheel-down/up nudge and undo independent of any hit region. All checks
passed. `cargo build`/`clippy`/`fmt --check`/`test` (94 tests: 91 unit + 3 CLI) all clean.

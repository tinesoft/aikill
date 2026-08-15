Type: task
Status: resolved
Blocked by: 39

## Question

Build the Triage view (view 5) per `design/README.md`'s "5. Triage cards" section, against the
chrome/modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
screen](39-ratatui-chrome-splash-scanner.md) establishes, and the 20-agent layout decisions already
made (and prototyped) by [Chip colors + Triage layout for 20 agents](34-chip-colors-triage-layout-20-agents.md).
Third of the 4 remaining views — shares `AppState`'s agent-selection family
(`move_agent_selection`/`card_index`) with [Agent split](41-ratatui-agent-split.md), built second
so this can reuse whatever agent-selection rendering conventions land there.

One bordered card per agent **that found ≥1 target** (found-only, unlike Agent split's sidebar),
4-wide grid, each card `floor((w-2)/4)` wide × 11 tall: chip, display name, size + `· N paths`,
marked-share bar, `last used … ago`, marked count. Selected card gets `accent` border + `panel`
fill. With up to 20 agents the grid can exceed 2 visible rows — cap the visible window at 2 rows,
scroll the rest, with the `accent`-thumb-over-`border`-track scrollbar ticket 34 chose (winner over
a partial-row peek-fade and a row-counter footer — see that ticket for why). The detail strip below
the grid stays pinned at its original height/position regardless of row count — it never shrinks.
`←`/`→` move card selection and auto-scroll to keep it visible (ticket 34 confirmed no new
keybinding beyond the original 8-agent design).

`AppState::agents_with_targets()` (found-only, declared order) and `card_index` already back
this directly. Scroll-offset state for the >2-row case doesn't exist in `AppState` yet — this
ticket likely needs to add it (e.g. a `triage_scroll_offset` or derive it from `card_index` at
render time); note whichever approach is taken.

`design/prototype-triage-20-agents.html` (from ticket 34, on branch `prototype/triage-20-agent-
chips`) is a visual reference for the scroll/overflow behavior — consult it, but it was verified via
Node-level logic checks only, not a browser/visual check, per that ticket's own flag.

Register this view's cards, scrollbar, and detail-strip rows in the shared mouse hit-test registry
from ticket 39. Add this view's key hints to the shared key-hint row.

Out of scope: `TestBackend` snapshot tests (deferred to the map's "Testing strategy" fog — verify
via pty run instead, same as ticket 39).

Verify with a real pty run against this dev machine's real installs (or a fixture with >8 agents
found, to actually exercise the >2-row scroll path if the real installs don't) showing the
found-only card grid, scroll behavior, and the pinned detail strip. `cargo build/test/clippy -D
warnings/fmt --check` and the full Nx workspace must stay green.

## Answer

Built `crates/aikill/src/ui/triage.rs`: a fixed 22-row (`CARD_HEIGHT · VISIBLE_ROWS`) card-grid
region on top, `Layout` `Length(22)` + `Min(0)`, so the detail strip below never shrinks regardless
of how many rows the grid conceptually has — exactly the "pinned at its original height/position"
rule ticket 34 chose. Card width is `floor((w-2)/4)`, ported straight from `Aikill.dc.html`'s
`drawCards()`; card contents (chip/name/size+paths/marked-share bar/last-used/marked-count) match
that function line-for-line, including its one-color-for-the-whole-bar quirk (the marked-share bar
is entirely `bad` if anything's marked, entirely `border` otherwise — not split accent/unfilled
like every other bar in the app).

**Scroll offset is derived, not stored** — extracted to a pure `visible_row_offset(card_index,
total_rows, visible_rows)` function using the identical "pin the selection to the window's
trailing edge" formula shape [Agent split](41-ratatui-agent-split.md)'s sidebar scroll already
established, just at row instead of per-agent granularity. This diverges from `Aikill.dc.html`'s
`cardScroll`, which is stateful and path-dependent (minimal-movement scrolling); the derived
version can't replicate that hysteresis but satisfies the same invariant (selection always inside
the visible window) without a new `AppState` field, consistent with ticket 41's precedent — noted
per this ticket's own flag that "whichever approach is taken" should be documented.

The edge scrollbar (`▲`/`▼` caps, `accent` thumb over `border` track) is a straight port of the
mock's `trackH`/`thumbH`/`thumbY` math. The detail strip reuses Agent split's row-list conventions
(checkbox/kind-glyph/path/age/size/risk-dot) plus a `note` column the mock's detail strip has that
Agent split's doesn't — column widths are `Layout`-proportional budgets (path ~founded by a note
column at 55% width, then a right-aligned age/size/risk cluster), a responsive re-derivation of the
mock's fixed 132-column offsets, matching every prior view ticket's own departure from literal mock
columns. The bottom action-hint line renders `[←→] agent   [↑↓] path   [space] mark` verbatim from
the mock — `[x] mark all safe in this agent` is deliberately omitted: there's no global `x` key and
no per-agent "mark all safe" feature in `AppState`, and the mock's own `onKey` never wires `x`
either (grepped for it — no handler), same decorative-hint-with-no-backing-feature precedent as
Scanner's `[b]` and Agent split's `[o]`/`[i]`, not silently dropped.

`AppState` changes: `move_selection`, `select_list_index`, and `toggle_mark_selected` each gained a
`View::Triage` arm mirroring their existing `View::AgentSplit` arm but keyed off
`agents_with_targets()[card_index]` (found-only) instead of `all_agent_ids()[agent_index]` (every
agent); `move_agent_selection`'s existing `Triage` arm gained a `list_index = 0` reset on card
change, matching `AgentSplit`'s arm (a real gap the ticket text didn't call out, but leaving it out
meant switching cards could leave `list_index` pointing at a stale row until the next explicit
move); new `select_card_index` (mouse click on a card) mirrors `select_agent_index`. New
`HitAction::SelectCardIndex(usize)`, wired in `main.rs::handle_click`.

**Real bug caught during pty verification, fixed in `app.rs` (not `triage.rs`) before this was ever
left for review**: `AppState::poll_scan`'s `Disconnected` arm unconditionally set
`self.view = View::Scanner` on scan completion, regardless of what view the user was already on.
`switch_view` doesn't gate on scan completion, so switching to Triage (or any view) while a
background scan is still streaming is reachable — and when the scan then finished, it silently
snapped the user back to Scanner, discarding their navigation. This isn't new code from this
ticket, but this ticket's own verification run (the first to switch views mid-scan) is what
exposed it. Fixed by gating the auto-navigation on `self.view == View::Splash`, matching
`design/README.md`'s literal wording ("auto-transitions off the **splash**"). Added a regression
test (`poll_scan_finishing_does_not_clobber_a_view_the_user_already_switched_to`).

**Verified end-to-end** via a Python pty driver + `pyte` (same approach as tickets 39-41) against
this dev machine's real installs: waited for the real scan to actually finish (429 targets, 6
found agents — claude/copilot/cursor/windsurf/zed/junie, exactly filling 2 rows with no overflow)
before switching to Triage, confirming the view-clobbering bug's fix held; `l`/`h` card switching
updated both the card-grid selection and the detail strip's title/contents correctly in both
directions; `space` marked the correct item on the correct card (Copilot's `settings.json`, not
whatever the previously-selected card was), the card's `nothing marked` flipped to `⌫ 1 marked`,
and the status bar's `✓ 1 marked` / `⌫ 35 B reclaimable` matched exactly; `j` moved the detail
strip's own selection down within the current card's list; a real mouse click on the Cursor card
(computed from the grid's known column math) correctly selected it via `SelectCardIndex` and
flipped the detail strip to Cursor's 12 real paths. The one path **not** exercised live: the
>2-row scroll/scrollbar rendering, since this machine's 6 found agents don't overflow 2 rows —
covered instead by 4 unit tests on the extracted `visible_row_offset` function (20-agent/5-row
cases: no-scroll while selection is in the first window, pinning to the trailing edge past it, and
clamping at `max_scroll`), the documented fallback per this ticket's own text. `cargo build/test/
clippy -D warnings/fmt --check` and the full Nx workspace pipeline green (72 unit tests in the
binary crate, up from 62 — 4 for the extracted `visible_row_offset` function, 5 for the new
`AppState` Triage selection/marking arms, 1 for the `poll_scan` regression). Nothing committed —
left for the user to review. [Overview](43-ratatui-overview.md) is now the sole remaining frontier ticket, and the last
one on the map.

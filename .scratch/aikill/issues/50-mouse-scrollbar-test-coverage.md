Type: task
Blocked by: 46, 47, 48, 49, 51, 52
Status: resolved

## Question

Decide and build a testing strategy for the mouse-scrollbar interactions (arrow click, track
click, drag, wheel scroll) across all six blocks, mirroring how [Testing
strategy](44-testing-strategy.md) centralized its approach only after every screen existed, rather
than each view ticket deciding its own.

At minimum: unit tests on the pure row→index mapping function(s) [the reference
ticket](46-shared-mechanism-scanner-reference.md) adds to `ui/scroll.rs`, in the same style as the
existing `window_offset` tests. Beyond that, decide during this ticket whether drag sequences need
live-pty verification (this codebase's prior mouse-click features were pty-verified per-ticket, ad
hoc, not through a reusable harness) or whether direct-call tests against the event-loop's
drag-handling function(s) and `AppState` selection setters give equivalent confidence more cheaply
— pick one, document the call.

## Answer

No reusable pty harness. Direct-call tests against the event-loop's drag-handling glue and
`AppState` selection setters give equivalent confidence for a fraction of the cost — each of the
six tickets already did one real pty run apiece as human-facing verification of the actual mouse
plumbing (crossterm event parsing, terminal state), which a harness would only re-prove; what
those runs *didn't* leave behind is regression coverage, which is what this ticket is actually for.
Mirrors [Testing strategy](44-testing-strategy.md)'s own precedent of declining pty/`TestBackend`-
adjacent infrastructure investment in favor of cheaper direct calls.

Filled three real gaps rather than re-testing what already existed:

1. **`ui/scroll.rs`'s pure mapping functions** (`row_to_index`, `window_offset`, `ScrollTrack::row_in_track`)
   already had unit tests from [the reference ticket](46-shared-mechanism-scanner-reference.md) —
   nothing to add here.
2. **`main.rs`'s drag-handling glue** (`scrub_to_row`, `scrub_to_card_row`, `scrub_to_agent_index`,
   `wheel_scroll`) had zero direct tests — only pty coverage, per-ticket, never re-run. Added 4
   tests calling them directly against fixture `AppState`s, asserting the resulting selection
   field. This is the layer where this map's real bugs have actually lived (Agent split's Detail
   reading `items.first()` instead of the selection; `--root` binding to the wrong flag) — cheap
   insurance against the next one.
3. **`ui/hittest.rs`'s `HitRegistry`** (`register`/`hit`/`rect_contains`) had zero tests despite
   being the dispatch point every click and scrollbar action passes through. Added 4 tests:
   inclusive rect bounds, last-registered-wins on overlap, `clear`.
4. **Snapshot coverage gap**: 4 of 6 scrollbar blocks (Scanner Targets, Path tree Filesystem, Agent
   split's item list, Triage's detail strip) already had an `*_overflow_shows_scrollbar` snapshot
   test from their own tickets. Agent split's sidebar didn't need a dedicated one — it always
   renders all 20 agents, so `agent_split_populated`'s existing snapshot already exercises its
   scrollbar every run. Triage's own card grid had no such coverage (its 6-found-agent fixture
   never exceeds 2 rows) — added `triage_card_grid_overflow_shows_scrollbar` with a new 9-distinct-
   agent fixture (`nine_agent_card_grid_targets`) forcing 3 grid rows, `card_index` on the lone
   card in the trailing row.

`cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace pipeline (`build`,
`test`, `lint`, `fmt`) all green: 110 unit/snapshot tests in the binary crate (up from 101), 24 in
`aikill-core`, 3 CLI integration tests, unchanged. Nothing committed — left for the user to review.

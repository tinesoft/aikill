Type: task
Status: open
Blocked by: 01, 02, 03, 04, 06, 07

## Question

Decide and build a testing strategy for the mouse-scrollbar interactions (arrow click, track
click, drag, wheel scroll) across all six blocks, mirroring how the original build's
[`.scratch/aikill/issues/44-testing-strategy.md`](../../aikill/issues/44-testing-strategy.md)
centralized its approach only after every screen existed, rather than each view ticket deciding
its own.

At minimum: unit tests on the pure row→index mapping function(s) [the reference
ticket](01-shared-mechanism-scanner-reference.md) adds to `ui/scroll.rs`, in the same style as the
existing `window_offset` tests. Beyond that, decide during this ticket whether drag sequences need
live-pty verification (this codebase's prior mouse-click features were pty-verified per-ticket, ad
hoc, not through a reusable harness) or whether direct-call tests against the event-loop's
drag-handling function(s) and `AppState` selection setters give equivalent confidence more cheaply
— pick one, document the call.

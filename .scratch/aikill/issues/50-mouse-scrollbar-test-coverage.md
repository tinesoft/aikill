Type: task
Blocked by: 46, 47, 48, 49, 51, 52
Status: open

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

Type: task
Status: resolved
Blocked by: 39

## Question

Build the Overview (dashboard) view (view 4) per `design/README.md`'s "4. Overview (dashboard)"
section, against the chrome/modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner
reference screen](39-ratatui-chrome-splash-scanner.md) establishes. Last of the 4 remaining views —
deliberately ticketed last since it's purely presentational (no selection, no marking, no
navigation beyond the shared view-switch/quit/help keys — `AppState::move_selection`'s
`View::Overview` arm is already a documented no-op), so it can absorb whatever rendering
conventions solidified across Scanner/Path tree/Agent split/Triage rather than establish new ones.

Left column (52%): `Reclaimable` hero block (height 11 — reclaimable total, `of X GB found across N
agents`, full-width bar, path/risk-breakdown line), then `By agent` (3-row group per agent: chip +
name + size + `N paths · age idle`, a colored bar, blank spacer row — as many as fit, then `+ N
more · size [↓] scroll`). Right column: `Biggest wins` (top 7 paths by size, indexed, with a `dim`
note) and `Staleness` (5 age buckets, bar + size each, `warn` color for ≥3 months).

No `AppState` selection state applies here — this view is read-only navigation aside from `[↓]`
scrolling the `By agent` list if it overflows (note whether that needs new `AppState` scroll state,
same consideration as Triage's overflow in ticket 42, or can be purely a rendering-local scroll
offset since nothing here is selectable/actionable).

Register this view's `By agent` scroll region and any clickable stat cells in the shared mouse
hit-test registry from ticket 39.

Out of scope: `TestBackend` snapshot tests (deferred to the map's "Testing strategy" fog — verify
via pty run instead, same as ticket 39).

Verify with a real pty run against this dev machine's real installs showing all 4 panels (hero,
by-agent, biggest wins, staleness) rendering correct aggregates that match what Scanner's own
targets show for the same data. `cargo build/test/clippy -D warnings/fmt --check` and the full Nx
workspace must stay green.

This is expected to be the last screen ticket before the map's Destination ("npx aikill working end
to end") is fully reached, aside from whatever the "Testing strategy" and "aikill's own docs" fog
patches still hold.

## Answer

Built `crates/aikill/src/ui/overview.rs`: `Reclaimable` hero (fixed height 11), `By agent` filling
the rest of the left column (52% width), `Biggest wins` (fixed height 17) and `Staleness` filling
the rest of the right column — a straight `Layout` port of `Aikill.dc.html`'s `drawOverview()`
geometry and content, including its risk-breakdown line, per-agent bars, top-7 list, and 5-bucket
staleness histogram. As the ticket predicted, no new `AppState` state was needed: nothing here is
selectable, so `move_selection`'s existing `View::Overview` no-op arm needed no change, and there's
nothing to register in the hit-test registry beyond the `By agent` rows themselves (registered as
`HitAction::StatusBarNoop`, the same "clickable per the doc's blanket rule, but nothing to select"
precedent `chrome.rs`'s own status-bar stats already established — not a new variant).

**Real UX gap found and fixed, ported back into the design source of truth (not left as a
Rust-only deviation), per the map's Notes**: `Aikill.dc.html`'s `drawOverview()` lists `By agent`
via the same `byAgent()` helper `drawSplit()` (Agent split) uses — every agent, not found-only.
That's invisible in the original 8-agent demo fixture (all 8 have items), but with 20 possible
agents and only 6 found on this dev machine, a literal port filled most of the block with `0 paths
· 0 B` rows for uninstalled agents — pure noise, since (unlike Agent split's sidebar, explicitly
documented as a *scoping* list you navigate before anything's necessarily found) Overview's `By
agent` is a read-only summary with nothing to navigate to. Switched it to found-only, reusing
`state.agents_with_targets()` (the same helper Triage's card grid uses) instead of
`AppState::all_agent_ids()`. Ported the fix back into `design/README.md`'s Overview section prose
and `Aikill.dc.html`'s `drawOverview()` (now calls `foundAgents()`, the helper ticket 34 already
added for Triage, with a guard against an empty result so `mx` doesn't crash if literally nothing's
been found yet) — verified with the same Node syntax-check approach ticket 34 used (`node --check`
against the extracted inline script).

Two other judgment calls, both flagged rather than silently taken: the marked-risk breakdown (`·
● N safe  ◐ N review  ★ N protected`) is computed for real from `state.marked`'s risk mix — the
mock hardcodes `12 safe 5 review 3 protected` as static demo text, clearly a fixture artifact, not
an intentional design choice worth porting literally. And the `≥ 3 months → warn` staleness-bar
rule uses each bucket's own identity (buckets index ≥ 3) rather than `Aikill.dc.html`'s literal
`its[0]&&its[0].days>=90` check, which keys off one arbitrary item's day count instead of the
bucket boundary itself — `design/README.md`'s plain-language rule ("buckets ≥ 3 months use `warn`")
is the one worth porting when the two disagree.

The mock's `[enter] mark everything older than 3 months` footer hint in the Staleness block
renders verbatim but stays unwired — this ticket's own text is explicit that Overview has "no
selection, no marking" beyond the shared global keys, so `enter` has nothing to act on here, same
decorative-hint-with-no-backing-feature precedent as Scanner's `[b]` and Triage's `[x]`.

**Verified end-to-end** via a Python pty driver + `pyte` against this dev machine's real installs
(429 targets, 6 found agents: cursor/copilot/junie/windsurf/zed/claude) — all 4 panels render
correct, real aggregates (hero total/found-agent-count, per-agent sizes/paths/idle-age matching
what Scanner's own rows show for the same targets, `Biggest wins`' top-7 matching Scanner's own
sort-by-size order, `Staleness` bucket sizes summing consistently); found-only `By agent` confirmed
showing exactly the 6 real agents with no zero-count noise; theme toggle (`t`) re-rendered cleanly
in both directions; marking 2 items on Scanner and switching back to Overview updated the hero's
reclaimable total, bar fill, and risk breakdown to match the status bar exactly (`3.4 GB` / `44%
marked` / `1 safe, 1 review`). One thing worth noting about this verification run itself, not the
product: the first pass showed stray `�` replacement-character artifacts inside long bar-fill runs,
traced to the pty driver decoding each `os.read()` chunk independently, which corrupts any 3-byte
UTF-8 box-drawing character split across a read boundary — fixed by switching to an incremental
UTF-8 decoder; the second pass was clean. (The same artifact is very likely present, harmlessly, in
[Triage](42-ratatui-triage.md)'s own verification transcript — its assertions were all on text well
away from the corrupted bar-fill regions, so nothing there was actually miscalled, but the
transcript itself has the same cosmetic corruption for the same reason.) `cargo build/test/clippy
-D warnings/fmt --check` and the full Nx workspace pipeline green; no new `#[test]`s (72
unchanged) — this view added no new `AppState` logic to unit-test, per its own "purely
presentational" framing, and `TestBackend` snapshots stay out of scope per this ticket's own text.
Nothing committed — left for the user to review.

This was the map's last ratatui screen ticket. All five main views plus splash and modals now
exist. What's left before the Destination is fully reached: the "Testing strategy" fog (`TestBackend`
snapshot tests across all 5 views, deferred by every screen ticket since 39) and "aikill's own
docs" — see the map's Not yet specified section.

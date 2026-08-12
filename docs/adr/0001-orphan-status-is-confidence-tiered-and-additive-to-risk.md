---
status: accepted
---

# Orphan status is a confidence-tiered field, additive to Risk

The 20 agents aikill supports vary wildly in how certainly aikill can tell whether a `Target`'s
owning project still exists: some record an authoritative path registry (Gemini CLI, Claude Code),
some only an undocumented or loosely-keyed field (RovoDev, Junie), and some give no signal at all
yet (Devin, Zed's Agent threads). A plain `orphaned: bool` would flatten a near-certain answer and
a guess into the same value, which is exactly the distinction the `[O]` orphans bulk-action needs
to be trustworthy.

We chose a four-state `OrphanStatus` (`NotApplicable | Unknown | NotOrphaned |
Orphaned(Confidence)`, `Confidence = Confirmed | Inferred`) over a bool, and made it strictly
additive to `Risk` — an orphaned `Target` keeps whatever `Safe`/`Review`/`Keep` verdict its adapter
already assigned; orphan status never promotes or demotes it. This keeps deletion safety entirely
in the adapter's hands (a `Keep` item stays `Keep` even if its project is gone — the user may still
restore that project) while letting the UI sort, surface, and confidence-flag orphans without a
second, competing safety signal to reconcile against `Risk`.

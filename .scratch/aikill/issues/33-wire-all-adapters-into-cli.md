Type: task
Status: resolved

## Question

`aikill_core::reference_adapters()` still returns only the original 3 proof-of-concept adapters
(Claude, Cursor, opencode) — the `aikill --json` flag in `crates/aikill/src/main.rs` scans only
those 3, even though all 20 `AgentAdapter` implementations now exist in
`crates/aikill-core/src/scanner/` (as of [Scanner adapters: remaining agent-owned SQLite
agents](32-scanner-adapters-agent-sqlite-batch.md), the last of the three batch tickets).

Wire the full 20-adapter list into the CLI's scan path. Concretely:

- Decide whether `reference_adapters()` itself grows to 20, or a new function (`all_adapters()`?
  `default_adapters()`?) is added alongside it, keeping `reference_adapters()` around as a
  smaller/faster set for tests or docs.
- Update `run_json_scan()` in `crates/aikill/src/main.rs` to use whichever function is chosen.
- Verify end-to-end: `aikill --json` on this dev machine should now surface targets from every
  installed agent (Claude Code, Cursor, GitHub Copilot, Windsurf, Zed are confirmed installed
  here per prior tickets' verification runs), not just the 3 reference ones.

## Answer

Added `all_adapters()` alongside `reference_adapters()` in `crates/aikill-core/src/scanner/mod.rs`
rather than growing `reference_adapters()` in place — the doc comment on `reference_adapters()`
already framed it as the three-storage-family proof, worth keeping intact for docs/tests, so a
second function was the smaller change. `all_adapters()` lists all 20 adapters in `AgentId`'s
declared order (Claude, Codex, Copilot, Cursor, Gemini, Aider, Continue, Windsurf, Amp, Cline,
Zed, Goose, Opencode, Junie, Devin, Droid, Rovodev, Kilocode, Qwen, Trae). Exported from
`aikill-core`'s `lib.rs` alongside the existing exports.

`run_json_scan()` in `crates/aikill/src/main.rs` now calls `aikill_core::all_adapters()` instead
of `aikill_core::reference_adapters()` — the only call site that needed to change.

Verified end-to-end: `cargo build/test/clippy -D warnings/fmt --check` all pass (21 unit tests,
unchanged — this ticket added no new adapter logic, just wiring). `aikill --json` on this dev
machine now returns 429 targets across 6 installed agents (Claude 14, Copilot 162, Cursor 198,
Junie 5, Windsurf 42, Zed 8), zero scan errors on stderr — up from the 3-adapter default's subset
of that. The other 14 agents aren't installed here so contribute nothing, as expected.

Type: task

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

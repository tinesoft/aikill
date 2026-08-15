Type: task
Status: resolved
Blocked by: 29

## Question

Implement `AgentAdapter` for the remaining 4 VS-Code-fork agents, following Cursor's reference
adapter from [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md) —
Copilot, Windsurf, Cline, Trae. Each agent's SQLite table/column shape and orphan-detection signal
are already fully specified in that agent's own path-detection ticket (03, 08, 16, 26
respectively).

Copilot additionally has two non-VS-Code surfaces (standalone CLI, JetBrains/LSP editors)
documented in its path-detection ticket that don't use `state.vscdb` — cover those too, not just
the VS Code extension surface. Trae's `ModularData` store is flagged in its path-detection ticket
as having no confirmed per-project partitioning — do not attempt orphan detection on it, only on
its standard `state.vscdb` layer.

## Answer

All 4 adapters built as ports of Cursor's reference-adapter shape, one file each under
`crates/aikill-core/src/scanner/` (`copilot.rs`, `windsurf.rs`, `cline.rs`, `trae.rs`), registered
in `scanner/mod.rs` alongside the existing adapters. `reference_adapters()` and the CLI's `--json`
wiring were deliberately left untouched, same as the filesystem-walk batch ticket — assembling the
full adapter list is a different ticket's job.

**Refactor along the way**: extracted `workspace_orphan_status` (reads `workspace.json`'s
`folder`/`configuration` URI, checks it against the filesystem) out of `cursor.rs` into a shared
`pub(crate)` helper in `scanner/mod.rs`, next to `percent_decode` — this batch needed the exact
same VS-Code-fork orphan-detection mechanism in three more adapters (Copilot, Windsurf, Trae), so
duplicating it a 4th time stopped being "adapter-internal" and started being the shared
infrastructure `dir_stats`/`emit_dir`/`percent_decode` already are. Cursor's adapter now calls the
shared version; its own copy (and its test) moved to `scanner::tests`.

Per-agent notes:

- **Copilot**: all three real surfaces covered, not just the VS Code extension. CLI (`~/.copilot`):
  config/credentials `Keep`, `session-state/<uuid>/` `Review` with orphan status read straight out
  of `workspace.yaml`'s `git_root`/`cwd` fields (hand-rolled two-line YAML scan rather than pulling
  in a YAML parser crate for two fields — no `serde_yaml` in the workspace and this batch is a
  mechanical port, not a place to add a new dependency), the versioned binary/package cache as one
  `Safe` aggregate (confirmed on this machine: 300 MB). VS Code ext (`github.copilot-chat`, both
  `Code` and `Code - Insiders`): `session-store.db` treated as one shared `NotApplicable`-orphan
  blob (same treatment as Cursor's `state.vscdb`, despite it having a queryable `cwd` column — a
  single file isn't a per-project reclaimable unit any more than Cursor's is), `workspaceStorage/
  <hash>/chatSessions/` gets real per-workspace orphan detection via the shared helper. JetBrains/
  LSP home (`~/.config/github-copilot`): `apps.json` (live OAuth token) `Keep`, per-product-code
  `chat-sessions`/`chat-agent-sessions`/`chat-edit-sessions` dirs `Review`/`Unknown` (no documented
  per-session project field, per the research). `project-context` embeddings cache `Safe`/`Unknown`
  (hash-only dirnames, no resolvable path, matching the research's explicit "no signal found").
- **Windsurf**: standard VS-Code-fork editor tree (`Application Support/Windsurf`) plus the
  separate Cascade/Codeium engine root (`~/.codeium/windsurf/`). One deviation from Cursor's
  pattern: `globalStorage/state.vscdb` is `Keep` here, not `Review` — Windsurf's holds live auth
  session references, not disposable chat history, per its path-detection ticket. `cascade/*.pb`
  and `implicit/*.pb` conversation transcripts emitted as one `Unknown`-orphan `Review` dir each
  (UUID filenames, opaque protobuf, no project association on disk — nothing to key per-file
  orphan detection off of). `database/<hash>/` embedding index also `Unknown` — its hash scheme
  doesn't match `workspaceStorage`'s, so no cross-reference is possible, matching the research.
  `ws-browser/` (bundled Chromium+ffmpeg) is the single largest item, `Safe`.
- **Cline**: two independent surfaces, both scanned — the VS Code extension
  (`saoudrizwan.claude-dev`) and the standalone CLI/SDK (`~/.cline/`), matching Junie's dual-surface
  precedent. Extension: `tasks/<taskId>/` orphan status comes from querying the shared
  `state.vscdb`'s `taskHistory` globalState key (a JSON array with `cwdOnTaskInitialization` per
  task, read via one `SELECT value FROM ItemTable WHERE key = 'taskHistory'`) rather than a
  per-directory field — the one adapter in this batch needing a DB-driven per-item orphan lookup
  instead of a per-item file read. `checkpoints/<workspace-id>.git` shadow-repo `Safe`. Standalone
  CLI: `providers.json` flagged `Keep` as holding plaintext API keys; `sessions.db` orphan status
  aggregated across every row the same way opencode's `db_orphan_status` does (the reclaimable unit
  is the whole store, not a per-session slice — the file-backed `sessions/` dir shares that same
  aggregate verdict). Did not implement the CLI's `--config`/`CLINE_DIR` documents-folder-per-OS
  resolution exactly (uses `home.join("Documents")` uniformly rather than shelling out to
  `xdg-user-dir`/PowerShell) — flagged in a doc comment, out of scope for a mechanical port.
- **Trae**: narrowest adapter of the four, deliberately — lower research confidence (not installed
  on the research machine, several paths inferred) plus the ticket's explicit instruction not to
  attempt orphan detection on `ModularData`. Implements exactly what the research confirmed:
  `User/mcp.json` `Keep`, `workspaceStorage/<hash>/state.vscdb` `Review` with real orphan detection
  via the shared helper, `ModularData/` (including its nested `ai-agent/snapshot/`) as one
  `NotApplicable`-orphan `Review` blob per the ticket's instruction, `~/.trae/skills/` `Keep`. Did
  not implement `User/settings.json`/`globalStorage`/the disputed `~/.trae/mcp.json` — none of
  those were independently confirmed by the research, and guessing paths for an uninstalled agent
  isn't this ticket's job.

**Verified end-to-end on this dev machine** (Copilot and Windsurf are both installed; Cline and
Trae aren't) via a throwaway example scanning just these 4 adapters (not committed, deleted after
the run): 204 real targets, 0 scan errors. Copilot: all three surfaces produced real data — CLI
sessions all `NotOrphaned` (this machine's live install), the 300 MB binary cache found, VS Code
ext + Insiders `workspaceStorage` producing a real mix of `NotOrphaned`/`Orphaned`/`Unknown`
verdicts across ~90 workspace-storage dirs, JetBrains home's `apps.json`/`mcp.json`/session dirs
all present and classified. Windsurf: full editor-cache sweep, `state.vscdb` correctly `Keep`, the
296 MB `ws-browser/` and 231 MB `database/` both found, `workspaceStorage` orphan detection
producing a real mix. Cline and Trae rely on their research tickets' path fidelity, not a live
check. `cargo build/test/clippy -p aikill-core -D warnings/fmt --check` all pass (19 unit tests, up
from 15 — new tests for the shared `workspace_orphan_status`, Copilot's YAML-field scan, Cline's
session-DB/task-history-DB missing-file fallbacks). Full workspace (`pnpm nx run-many -t
build,test,lint,fmt`) passes for both crates. Nothing committed — left for the user to review.

Type: task
Blocked by: 29
Status: resolved

## Question

Implement `AgentAdapter` for the remaining 3 agent-owned-SQLite agents, following opencode's
reference adapter from [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md)
— Kilo Code, Goose, Zed. Each agent's SQLite table/column shape and orphan-detection signal are
already fully specified in that agent's own path-detection ticket (24, 18, 17 respectively).

Kilo Code additionally has a legacy VS Code `globalStorage` era coexisting on disk with its
current SQLite era (per its path-detection ticket) — both need covering, not just the current
`kilo.db` store. Zed's Agent `threads.db` has no project/workspace column at all
(`OrphanStatus::Unknown`, per [orphan-detection logic consolidation](14-orphan-detection-logic.md))
— implement it as a single global, non-orphanable review blob; don't invent an orphan signal that
doesn't exist in the data.

## Answer

Implemented `crates/aikill-core/src/scanner/{kilocode,goose,zed}.rs`, following opencode's
reference-adapter shape (module-private XDG/base-dir helpers, `emit_dir`/`emit_file`, a
per-store `*_orphan_status` SQLite reader), registered in `scanner/mod.rs`.

- **Kilo Code**: covers both eras. Legacy VS Code extension (`kilocode.kilo-code`) reads the
  shared `state.vscdb`'s `taskHistory` key like Cline's adapter, but Kilo's entries carry the
  project path under a `workspace` field (not Cline's `cwdOnTaskInitialization`) —
  `OrphanStatus::Orphaned{Confirmed}`/`NotOrphaned` per task. Legacy JetBrains plugin root
  (`~/.kilocode/{globalStorage,workspaceStorage}`) has no documented per-item project field, so
  it's `Unknown`; `secrets.json` is `Keep`. Current era mirrors opencode's XDG/SQLite shape
  exactly (`auth.json`/`daemon.json` Keep, `kilo.db` `Unknown` — real gap, unconfirmed
  per-session field — `snapshot/`/`repos/`/`log/`/cache `bin/`/state dir all Safe, config dir
  Keep). The two low-confidence, uncorroborated paths flagged in the research
  (`Kilo-Code/MCP/`, the possibly-Roo-Code `/etc/roo-code/mdm.json`) were left unimplemented, per
  the research ticket's own caveat.
- **Goose**: XDG on macOS *and* Linux (`~/.config/goose`, `~/.local/share/goose`,
  `~/.local/state/goose/logs`), a Windows branch under `%APPDATA%\Block\goose\{config,data,logs}`.
  `sessions/` (containing `sessions.db` + any legacy pre-v1.10 `.jsonl`) is one `Target`, orphan
  status via `sessions.db`'s documented `working_dir` column, `Confirmed`/`NotOrphaned` per row
  aggregated the same way as opencode's/Cline's DB readers. `recipes/` gets `Kind::Rules` +
  `Risk::Review` per the research ticket's explicit recommendation (user-authored automation,
  but not `Keep`); the rest of the config dir's files are `Keep`, `history.txt` is `Safe`.
- **Zed**: config (`~/.config/zed`, macOS included) and data
  (`~/Library/Application Support/Zed` / XDG data / `%LOCALAPPDATA%\Zed`) are genuinely separate
  roots, unlike every other adapter so far. `threads.db` is `OrphanStatus::NotApplicable`, not
  `Unknown` as this ticket's own body paraphrased — cross-checked against
  [orphan-detection logic consolidation](14-orphan-detection-logic.md)'s own answer, which lists
  "Zed's `threads.db` as a whole" directly under the `NotApplicable` bucket (§4), the same
  bucket as Cursor/Windsurf's shared chat DB — `Unknown` is reserved for gaps expected to close:
  `threads.db` has no workspace column at all, so there is no per-thread slice to ever recover,
  matching Cursor/Windsurf's "single, non-orphanable Target" precedent exactly. Treated the
  general-editor `db/0-stable/db.sqlite` (window/pane restore state, not agent-specific, and an
  undocumented `paths` blob schema) as out of this adapter's scope rather than guess at it —
  covered `node/`/`languages/`/`prettier/`/`extensions/` caches (`Safe`) and the log file instead.
  Project-local `.zed/settings.json` and the shared rules-file priority list are per-project data
  — like every other adapter, deferred to Project Scan Root (still fog).

**Verified end-to-end** against this dev machine's real Zed install (Goose/Kilo Code aren't
installed here): 8 real targets, 0 scan errors, `node/` cache correctly found at ~206 MB
(matches the research ticket's ~208 MB audit), `threads.db` and config paths all resolved
correctly. `cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace all pass
(21 unit tests, up from 19). Nothing committed — left for the user to review.

This resolves all three scanner-adapter batch tickets — all 20 agents now have an `AgentAdapter`
implementation. `reference_adapters()` deliberately still returns only the original 3 (Claude,
Cursor, opencode), matching [remaining filesystem-walk agents](30-scanner-adapters-filesystem-batch.md)'s
and [remaining VS-Code-fork SQLite agents](31-scanner-adapters-vscode-sqlite-batch.md)'s
precedent — wiring the full 20-adapter list into the CLI/TUI is CLI/model-layer work, not this
ticket's job.

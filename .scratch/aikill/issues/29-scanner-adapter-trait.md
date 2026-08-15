Type: task
Status: resolved

## Question

Design the `AgentAdapter` trait that every per-agent adapter implements, and build three reference
implementations proving it against all three storage-mechanism families found across the 20-agent
path-detection research: a pure filesystem walk (Claude Code), a VS-Code-fork `state.vscdb` read
(Cursor), and an agent-owned SQLite store (opencode).

Settled during the graduating-fog grilling session that spun this ticket off (not open questions —
build to this design, adjust only if implementation surfaces a real conflict):

- **Streaming, not batching.** The trait's core method takes an `mpsc::Sender<Target>` (or
  equivalent callback) rather than returning `Vec<Target>` — each adapter pushes targets as it
  finds them. The scanner runs one thread per adapter via `std::thread::scope` (no async runtime,
  no `rayon` — ~20 I/O-bound threads doesn't need a pool). This is required by
  `design/README.md`'s streaming requirement (splash shows results as they arrive).
- **No dedicated ownership-verification hook.** Devin's `devin-cli` path-collision check (flagged
  in [orphan-detection logic consolidation](14-orphan-detection-logic.md)) stays adapter-internal —
  Devin's own adapter content-sniffs before yielding a `Target` for the contested path. Don't add a
  trait method for one adapter out of 20; promote it only if a second agent needs the same shape.
- **Rules-file dedup lives in `model`, not in adapters.** A post-scan pass over the aggregated
  `Target`s, keyed on canonicalized path, first-write-wins per the priority order already
  documented in [Zed's path-detection ticket](17-agent-path-zed.md) (`.rules`, `.cursorrules`,
  `.windsurfrules`, `.clinerules`, `.github/copilot-instructions.md`, `AGENTS.md`, `CLAUDE.md`,
  `GEMINI.md`, …). Adapters stay unaware of each other; the priority table lives in exactly one
  place.
- **Crates**: `rusqlite` with the `bundled` feature (static-links SQLite — this ships as prebuilt
  cross-platform binaries, can't assume a system SQLite) for Cursor/opencode; `walkdir` for
  adapters walking their own fixed global roots; the `ignore` crate (gitignore-aware,
  depth-limited) reserved for Project Scan Root walking — not needed by this ticket's 3 reference
  adapters, but fine to pull in now if convenient.
- **Mechanical struct updates**, needed before anything else compiles: add `orphaned: OrphanStatus`
  to `Target` (per [orphan-detection logic consolidation](14-orphan-detection-logic.md) /
  [ADR-0001](../../../docs/adr/0001-orphan-status-is-confidence-tiered-and-additive-to-risk.md)),
  add the 12 new `AgentId` variants (amp, cline, zed, goose, opencode, junie, devin, droid,
  rovodev, kilocode, qwen, trae) that `design/README.md`'s enum doesn't yet list.
- **Wire end-to-end**: the CLI's headless `--json` output ([CLI & headless
  surface](10-cli-headless-surface.md)) should produce real `Target` data for whichever of Claude
  Code / Cursor / opencode are actually installed on the dev machine — proves the full
  scanner → model (incl. dedup) → CLI pipeline works, not just that the trait compiles.

Add `AgentAdapter` to `CONTEXT.md`'s domain vocabulary as part of resolving this ticket (already
drafted there — confirm it still matches what gets built).

Unblocks: scanner adapters — remaining filesystem-walk agents, scanner adapters — remaining
VS-Code-fork SQLite agents, scanner adapters — remaining agent-owned SQLite agents (each is a
mechanical repeat of this ticket's pattern for their storage family).

## Answer

Built to the settled design, no conflicts surfaced. `crates/aikill-core/src/`:

- **`model.rs`**: `AgentId` (20 variants), `Kind`, `Risk`, `Confidence`, `OrphanStatus` (struct
  variant `Orphaned { confidence }`), `Target` (now carries `orphaned: OrphanStatus`, `serde`
  `Serialize` throughout, `last_used` serialized as a Unix timestamp). `Target::new` derives `id`
  from a hash of `(agent, path)` — unique within a run, not meant to persist across runs (that's
  `TrashItem`'s job, a separate id scheme). `dedup_rules_files` implements the post-scan pass:
  keyed on canonicalized path, `RULES_FILE_PRIORITY` breaks ties, first-write-wins — unit-tested
  directly since none of the 3 reference adapters currently emit `Kind::Rules` targets themselves
  (project-local rules-file discovery is Project Scan Root's job, still fog).
- **`scanner/mod.rs`**: the `AgentAdapter` trait (`agent_id()` + `scan(&self, home, tx)`), `scan()`
  orchestration (unscoped driver thread owns a `thread::scope` over one scoped thread per adapter,
  so the `Receiver` can be returned to the caller immediately for streaming while still honoring
  the one-thread-per-adapter shape), `reference_adapters()`, and shared `dir_stats`/`file_stats`/
  `emit_dir`/`emit_file`/`percent_decode` helpers used by all three adapters.
- **`scanner/claude.rs`** (filesystem-walk reference): global `~/.claude/` root
  (`CLAUDE_CONFIG_DIR`-relocatable per its research ticket), the documented Safe subdirs/files,
  one `Sessions`/`Review` target per `projects/<sanitized>/` dir, `Keep` for `settings.json`/
  `~/.claude.json`. Orphan detection reads `~/.claude.json`'s `projects` keys and forward-sanitizes
  each to match against the on-disk sanitized dir name (reverse-sanitizing was flagged ambiguous in
  the research).
- **`scanner/cursor.rs`** (VS-Code-fork `state.vscdb` reference): OS-specific base dir
  (`cfg`-gated, matches the research exactly), Safe caches, the shared `state.vscdb` opened
  read-only via `rusqlite` (queries a live `cursorDiskKV` row count into the note — proves a real
  SQLite read, not just a file-size check) as a single `NotApplicable`-orphan `Review` target per
  ADR-0001's pointer-vs-content split, plus per-`workspaceStorage/<hash>/` orphan detection via
  `workspace.json`'s `folder`/`configuration` URI.
- **`scanner/opencode.rs`** (agent-owned-SQLite reference): the four XDG roots (env-var
  overridable, falling back to home-relative defaults), `opencode.db` opened read-only to check
  each `project` row's `worktree` against the filesystem. **One documented compromise**: orphan
  status is aggregated across every project row in the DB into one `Target` for the whole file
  (`NotOrphaned` if *any* worktree still exists, else `Orphaned(Confirmed)`), rather than one
  `Target` per project — splitting a single SQLite file into per-project reclaimable units isn't
  meaningful without a live install to verify `storage/`'s actual per-project layout (the research
  ticket itself flagged per-session granularity as unverified). `storage/` is emitted as one
  `Unknown`-orphan target for the same reason.
- **CLI wiring**: `crates/aikill/src/main.rs` gained a `--json` flag (the rest of the CLI & headless
  surface ticket's full flag set is unimplemented — out of this ticket's scope, it only needed
  enough to prove the pipeline) that runs `scan(reference_adapters(), home)`, collects the
  `Receiver`, runs `dedup_rules_files`, and prints the array via `serde_json`.
- `AgentAdapter` in `CONTEXT.md` already matched what got built — no edit needed. Mechanically
  ported the `orphaned` field and the 12 new `AgentId` variants into `design/README.md`'s `Target`
  struct snippet.

**Verified end-to-end on this dev machine** (Claude Code and Cursor are both installed; opencode
isn't): `aikill --json` returns 212 real targets — 14 Claude Code (correct Safe/Review/Keep split,
3 `Sessions` dirs correctly `NotOrphaned` including this repo's own project), 198 Cursor (Safe
caches, the shared `state.vscdb` correctly `NotApplicable`-orphan with a live 26-row count in its
note, `workspaceStorage` orphan detection producing a real mix of `orphaned`/`not_orphaned`/
`unknown`). 0 Cursor/opencode adapter errors. `cargo build/test/clippy -D warnings/fmt --check` all
pass; 9 new unit tests (dedup, sanitize, orphan-status branches, percent-decode). Nothing
committed — left for the user to review.

Type: task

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

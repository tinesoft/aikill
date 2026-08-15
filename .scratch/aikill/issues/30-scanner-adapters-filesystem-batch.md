Type: task
Status: resolved
Blocked by: 29

## Question

Implement `AgentAdapter` for the remaining 10 filesystem-walk agents, following Claude Code's
reference adapter from [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md)
— Codex, Gemini CLI, Aider, Continue, Amp, RovoDev, Devin, Junie, Factory Droid, Qwen. Each
agent's paths, `Risk` classification, and orphan-detection signal are already fully specified in
that agent's own path-detection ticket (02, 05, 06, 07, 15, 23, 21, 20, 22, 25 respectively); this
is a mechanical port to the trait shape, not new research.

Devin's adapter additionally implements the adapter-internal `devin-cli` ownership-verification
check (content-sniffing `~/.config/devin/config.json` to confirm it's Cognition's tool, not the
unrelated third-party PyPI package at the same path) — see
[Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md)'s notes on why
this isn't a trait-level hook.

## Answer

All 10 adapters built as mechanical ports of the trait pattern, one file each under
`crates/aikill-core/src/scanner/` (`codex.rs`, `gemini.rs`, `aider.rs`, `continue_agent.rs` —
`continue` is a reserved word, so the module is named `continue_agent` while `AgentId::Continue`
stays as-is —, `amp.rs`, `rovodev.rs`, `devin.rs`, `junie.rs`, `factory_droid.rs`, `qwen.rs`),
registered in `scanner/mod.rs` alongside the 3 reference adapters. `reference_adapters()` and the
CLI's `--json` wiring were deliberately left untouched — assembling a full adapter list and the
rest of the CLI surface is other tickets' job, not this one's.

Consistent architectural choice across all 10 (matching the 3 reference adapters, none of which
scan project-local paths either): `AgentAdapter::scan(&self, home, tx)` only takes a global root,
so **no adapter here scans any `<repo>/.codex/`-style project-local directory** — that's Project
Scan Root's job, still fog. This resolved an ambiguity in Aider's and Qwen's research (their
project-local footprint, and Qwen's `worktrees/`/`team-memory/`/`pending-skills/`, are out of this
ticket's scope for that reason, not an oversight).

Per-agent notes, mostly mechanical:

- **Codex**: `$CODEX_HOME`-relocatable root; `AGENTS.md` classified `Kind::Rules` (participates in
  `dedup_rules_files`), unlike `AGENTS.override.md` which doesn't match the priority-list suffix
  so stays `Kind::Config`. `sessions/` (grouped by date, not project) emitted as one aggregate
  `Unknown`-orphan target — matches the research's explicit flag that per-transcript orphan
  detection needs a rollout-file spot-check not yet done, an aggregation compromise in the same
  spirit as opencode's in the reference-adapter ticket.
- **Gemini CLI**: reverses `projects.json`'s path→slug map to slug→path, falls back to each
  project's own `.project_root` marker file. One target per `tmp/<slug>/{safe-subdir}` and per
  `chats/`/`history/<slug>/`, all sharing that slug's orphan status. Did not implement the
  legacy sha256-keyed unmigrated-directory heuristic flagged in the research — out of scope for a
  mechanical port.
- **Aider**: no project registry exists under `~/.aider/` at all, so orphan detection genuinely
  doesn't apply to anything this adapter scans (all `NotApplicable`), matching the research's
  "moot" verdict.
- **Continue**: `sessions/sessions.json`'s own index entries carry `workspaceDirectory` per
  session — cheaper than Codex/Qwen's per-file-open approach, one `Target` per session file with
  orphan status read straight from the index.
- **Amp**: strongest orphan signal of the 10 — each thread JSON's `env.initial.trees[0].uri`
  (`file://`, reused `percent_decode` from the reference adapters) is checked directly per file.
- **RovoDev**: sessions emitted as one `Unknown`-orphan aggregate — docs never publish
  `metadata.json`'s schema, matching the research's own "weaker/unconfirmed" verdict.
- **Devin**: `looks_like_devin_config` content-sniffs for `agent`/`permissions`/`mcpServers`/
  `sandbox` keys before trusting `config.json`, per the ticket's explicit ask. Windows path
  structure is genuinely unconfirmed in the research beyond "mirrors under `%APPDATA%\devin\`" —
  collapsed into one base there, flagged in a code comment, not verified. Session storage has no
  documented path at all, so this adapter scans none — the one agent in this batch with a real
  scanning gap, not just an orphan-detection gap.
- **Junie**: two-part scan — the product-independent `~/.junie/` home, plus enumerating every
  installed JetBrains product under the Config/Cache roots for the `ml-llm`-specific subpaths
  within each (`plugins/ml-llm/lib/modules`, the Hub badge flag, and per-project `matterhorn/`
  task logs keyed by project *name*, hence `Unknown` orphan). **Verified end-to-end on this dev
  machine**: found 4 installed IntelliJ versions (2025.2/2025.3/2026.1/2026.2), ~1.05 GB total of
  `Safe`-classified `plugins/ml-llm/lib/modules` caches plus one Hub badge file; `~/.junie/`
  itself is present but only has an empty `mcp/` dir, correctly yielding no global targets.
- **Factory Droid**: `projects/<project-id>/` emitted as one aggregate `Unknown`-orphan target —
  the id scheme is undocumented per the research, same aggregation compromise as Codex/RovoDev.
  `worktrees/` flagged `Review` with a note steering toward `git worktree remove` over `rm -rf`.
- **Qwen Code**: opens the first `*.jsonl` found under a project's `chats/` dir and reads its
  `cwd` field (`Confidence::Inferred`, since this is a source-derived signal, not an official
  registry) — no cheaper option exists per the research. `tmp/<hash>/` ephemeral dirs classified
  `Safe`/`Unknown`; did not implement the research's suggested cross-reference (re-deriving
  `sha256()` from a path already confirmed orphaned via `projects/`) — out of scope for a
  mechanical port.

**Verified**: `cargo build/test/clippy -p aikill-core -D warnings/fmt --check` all pass (15 unit
tests, up from 9 — new tests for Gemini's registry/marker fallback, Continue's missing-index
case, Amp's/Devin's/Qwen's missing-file fallbacks). Full workspace (`pnpm nx run-many -t
build,test,lint`) passes for both `aikill-core` and `aikill`. JunieAdapter additionally verified
against this machine's real JetBrains installs via a throwaway example (not committed). The other
9 agents aren't installed on this machine, so only Junie got a real-filesystem check; the rest
rely on the research tickets' path fidelity plus the reference adapters' proven trait plumbing.
Nothing committed — left for the user to review.

# aikill — Wayfinder map

Label: wayfinder:map

## Destination

A working `aikill` — a Rust + ratatui TUI, Nx-managed, distributed via `npx aikill` (no install)
— that does for AI-agent leftovers (Claude Code, Codex, GitHub Copilot, Cursor, Gemini CLI, Aider,
Continue, Windsurf) what `npkill` does for `node_modules`: scan, size, triage, and safely delete.

This map **carries execution** (see Notes): its tickets don't stop at decisions, they scaffold the
workspace and build the thing. "Done" is `npx aikill` working end to end, locally and eventually
via a real npm publish, on macOS, Linux and Windows.

The UI/UX is not being designed here — it's already fixed, at high fidelity, in
[`design/Aikill.dc.html`](../../design/Aikill.dc.html) + [`design/README.md`](../../design/README.md).
This map only decides what those two files leave open: architecture, per-agent path detection,
config/CLI surface, and the release pipeline.

## Notes

- **UX source of truth**: `design/Aikill.dc.html` (interactive HTML mock) + `design/README.md`
  (handoff doc) are canonical for every screen, color, keybinding and interaction. Never redesign
  UX in a ticket — if implementation surfaces a UX gap, port the resolution back into those two
  files, don't fork the truth into a separate spec. Tickets here only cover what those files leave
  open (architecture, path detection, config, CLI, release).
- **Reference template**: [tinesoft/spectatui](https://github.com/tinesoft/spectatui) (`develop`
  branch) is the structural and pipeline template, mirrored as closely as sensibly possible:
  - pnpm + Nx + `@monodon/rust` plugin, `nx.json` fixed-release versioning, Nx Cloud.
  - Crate split: `<name>-core` (domain/logic, no UI) + `<name>` (binary: app/config/event/theme/ui)
    → here, `aikill-core` (scanner, adapters, model) + `aikill` (app/config/event/theme/ui).
  - husky + commitlint + lint-staged gating conventional commits; `nx release` drives version bump
    + changelog + git tag from those commits.
  - CI (`ci.yml`, runs on `develop`): check/test/lint (clippy)/fmt/commitlint jobs.
  - Release (`release.yml`, runs on `main`): test → version (`nx release`) → build matrix
    (`x86_64`/`aarch64-unknown-linux-gnu` via `cross`, `x86_64`/`aarch64-apple-darwin`,
    `x86_64-pc-windows-msvc` + MSI via `cargo-wix`) → attest → upload to GitHub Release → publish.
  - **Delta from spectatui**: spectatui's publish step only does crates.io. aikill's publish step
    must do crates.io **and** GitHub Release binaries **and** `install.sh` **and** npm — the npx
    requirement is non-negotiable, so an npm-publish job (per-platform `optionalDependencies`
    packages + a thin main package, per `design/README.md`'s "Notes for implementation") is new
    work, not a straight copy.
- **Platforms**: macOS (arm64, x64), Linux (x64, arm64, gnu), Windows (x64, msvc). Matches
  spectatui's matrix exactly.
- **Agent scope (v1)**: expanded from the original 8 to 20, after cross-checking
  [spec-kit's supported-agents list](https://github.github.io/spec-kit/reference/integrations.html#supported-ai-coding-agents)
  (50+ agents) and choosing a curated mainstream subset rather than the full list:
  - Original 8 (from `design/README.md`'s `AgentId` enum): claude, codex, copilot, cursor, gemini,
    aider, continue, windsurf.
  - Added: amp, cline, zed, goose, opencode, junie, devin (Devin for Terminal), droid (Factory
    Droid), rovodev, kilocode (Kilo Code), qwen (Qwen Code), trae.
  - Deliberately deferred (spec-kit lists them but they're long-tail/regional — not in v1, can be
    added later the same way): Alquimia AI, Antigravity, Auggie CLI, CodeBuddy CLI, Command Code,
    Grok Build, Hermes, IBM Bob, Kimi Code, Kiro CLI, Lingma, Mistral Vibe, Oh My Pi, Pi Coding
    Agent, Qoder CLI, SHAI, ZCode, Firebender, Forge. Not out-of-scope in the "ruled out" sense —
    just not prioritized for v1.
  - `design/README.md`'s `AgentId` enum (Target model, currently only listing the original 8) needs
    a one-line update to add the 12 new variants — a mechanical port-back, not a redesign, since it's
    just enum values, not a visual decision.
- **Config persistence**: `~/.aikill/config.toml` — theme/accent choice, user keep-list patterns,
  custom scan roots. Trash/restore already sketched in `design/README.md` (`~/.aikill/trash`,
  `~/.aikill/index.json`, 7-day retention).
- **Skills every session should consult**: `/grilling` + `/domain-modeling` for grilling tickets;
  `/research` for research tickets (dispatched as subagents, findings on `research/<name>`
  branches); `/prototype` if a UI question needs a throwaway check against `Aikill.dc.html`.

## Decisions so far

- [Agent path detection: Claude Code](issues/01-agent-path-claude.md) — two global roots
  (`~/.claude/` + `~/.claude.json`, `CLAUDE_CONFIG_DIR`-relocatable), session transcripts under
  `~/.claude/projects/<sanitized-path>/`, most subdirs already self-cleaning (Safe); orphan
  detection via `~/.claude.json`'s `projects` keys (mirrors `claude project purge`).
- [Agent path detection: Aider](issues/06-agent-path-aider.md) — global `~/.aider/` + home
  dotfiles (config = Keep, caches = Safe), project-local `.aider*` family (single append-only
  `.aider.chat.history.md` transcript, not per-session files); orphan detection doesn't apply
  (no global project manifest — state lives inside the repo it belongs to).
- [Agent path detection: Codex](issues/02-agent-path-codex.md) — everything under one
  `$CODEX_HOME` root (`~/.codex`), project-local `<repo>/.codex/` is config/rules-only gated on a
  global trust table; orphan detection via `~/.codex/config.toml`'s `[projects."<path>"]` keys.
- [Agent path detection: Continue](issues/07-agent-path-continue.md) — one `~/.continue` root
  shared across VS Code/JetBrains/CLI; sessions stored globally (not nested per project) and each
  carries an explicit `workspaceDirectory` field — clean first-party orphan signal. Upstream repo
  is now unmaintained/read-only (doesn't invalidate the paths).
- [Agent path detection: Gemini CLI](issues/05-agent-path-gemini.md) — one `~/.gemini` root on
  all OSes; project-local `.gemini/` is mostly git-tracked config, ephemeral state lives globally
  keyed by a slug. Strong orphan signal: `~/.gemini/projects.json` maps path→slug plus a
  `.project_root` marker file per project dir.
- [Agent path detection: GitHub Copilot](issues/03-agent-path-copilot.md) — three real surfaces
  (VS Code extension, standalone Copilot CLI, JetBrains/LSP editors), not four (`gh copilot` is
  deprecated, `copilot-language-server` has no cache of its own); biggest reclaim target is a
  versioned binary/package cache. No project-local footprint at all. Orphan signal via
  `workspace.yaml`'s `git_root`, `permissions-config.json`'s path-keyed map, or VS Code's
  `session-store.db` `cwd`/`repository` columns.
- [Agent path detection: Cursor](issues/04-agent-path-cursor.md) — VS Code fork; chat/composer
  history lives inside `state.vscdb`'s `cursorDiskKV` table, not separate transcript files
  (classified Review, not Safe — Cursor warns manual deletion of the DB breaks history). Biggest
  Safe win: `CachedExtensionVSIXs/`. Orphan signal via `workspaceStorage/<hash>/workspace.json`'s
  `folder` URI, though it doesn't reach the chat content in the global DB.
- [Agent path detection: Windsurf](issues/08-agent-path-windsurf.md) — VS Code fork; biggest Safe
  wins are a bundled Chromium browser (`ws-browser/`) and a semantic code-embedding index, both
  under `~/.codeium/windsurf/`. Sessions are opaque per-conversation protobuf files. Orphan signal
  via the standard VS-Code-fork `workspaceStorage/<hash>/workspace.json` folder path. Cognition's
  acquisition is already visible on-disk (`.devin/rules/` now preferred over `.windsurf/rules/`).
- [Agent path detection: Zed](issues/17-agent-path-zed.md) — native Rust/GPUI, not a VS Code
  fork; unusually splits config (`~/.config/zed/`, macOS included) from data
  (`~/Library/Application Support/Zed/` etc., holding the Agent panel's `threads.db`). Threads have
  **no project/workspace column at all** — no per-thread orphan detection possible, treat as one
  global review-risk blob. Also surfaced a cross-agent finding: Zed reads a shared rules-file
  priority list (`.rules`, `.cursorrules`, `.windsurfrules`, `.clinerules`,
  `.github/copilot-instructions.md`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, …) — several agent
  adapters will claim the same file, so the scanner must dedupe rather than double-count these
  (flagged in Not yet specified below).
- [Agent path detection: RovoDev](issues/23-agent-path-rovodev.md) — closed-source, researched
  from Atlassian docs only (not installed locally). Almost everything under one `~/.rovodev/` root;
  confirms spec-kit's premise that `.rovodev/skills/`, prompt wrappers and `prompts.yml` are
  project-local, git-shareable artifacts (Review/Keep, not scanner junk) alongside root-level
  `AGENTS.md`/`AGENTS.local.md`. Orphan detection weaker/unconfirmed here — no documented central
  project registry like Gemini CLI's, only an undocumented `workspace` field in each session's
  metadata; no retention policy found either, so mtime-based staleness is the fallback signal.
- [Agent path detection: Goose](issues/18-agent-path-goose.md) — uses XDG paths on macOS *and*
  Linux (`~/.config/goose`, `~/.local/share/goose`, `~/.local/state/goose`), unlike most macOS
  tools. `.goose/recipes/` confirmed dual-scope (global + project-local), classified Review.
  Orphan detection via `sessions.db`'s documented `working_dir` column. Project moved from Block to
  the Agentic AI Foundation (repo/docs URLs changed, on-disk paths unaffected).
- [Agent path detection: Devin for Terminal](issues/21-agent-path-devin.md) — fully independent
  product from Devin Desktop/Windsurf with its own global storage (XDG-style, `~/.config/devin`,
  `~/.devin`, `~/.local/share/devin`, `~/.cache/devin`), but `.devin/rules/*.md` is a *genuinely
  shared* project-local path with Windsurf — can't attribute to one tool from the path alone.
  Landmine: an unrelated third-party `devin-cli` PyPI package writes to the same
  `~/.config/devin/config.json` path, so content-sniffing (not path-matching) is needed to confirm
  it's Cognition's tool. Session storage format is undocumented — no orphan detection yet.
- [Agent path detection: Junie](issues/20-agent-path-junie.md) — not standalone; ships inside
  JetBrains' `ml-llm` plugin (codename `matterhorn`), so it lives in standard per-product
  JetBrains Config/Cache/Logs dirs, plus a separate shared `~/.junie/` home used by both the IDE
  plugin and the standalone CLI. Orphan detection weak — per-project logs are keyed by project
  **name**, not an absolute path/hash, so a renamed or deleted repo isn't reliably detectable.
- [Agent path detection: Trae](issues/26-agent-path-trae.md) — VS-Code-fork, ByteDance. Two
  separate, cross-referenced-nowhere chat-storage layers found: the standard VS-Code-fork
  `state.vscdb` layer, and a Trae-specific `ModularData/` AI-agent store whose docs give no
  evidence of per-project partitioning (wholesale wipe is the documented "fix a broken chat"
  procedure) — **don't attempt orphan detection on `ModularData` without further verification**.
  No Linux path documented for `ModularData` at all (inferred, unverified). Lower confidence
  overall than most other tickets — not installed locally, docs are a client-rendered SPA.
- [Agent path detection: Factory Droid](issues/22-agent-path-factory-droid.md) — single
  `~/.factory/` root. Session transcripts at `~/.factory/projects/<project-id>/<session-id>.jsonl`,
  but the `<project-id>` naming scheme is undocumented (docs elide it) — the one real
  orphan-detection gap, needs a live install to reverse-engineer.
- [Agent path detection: opencode](issues/19-agent-path-opencode.md) — four separate XDG dirs, no
  Windows-native branch (confirmed open upstream bug). Most distinctive finding: project identity
  is the repo's **root commit SHA**, not a path — aikill should query the `project`/`worktree`
  columns in the live `opencode.db` SQLite store (read-only) rather than path-match, a cleaner
  orphan signal than most other agents once implemented. Ships its own `opencode uninstall`
  command whose source independently corroborates the Safe/Review/Keep split found here.
- [Agent path detection: Kilo Code](issues/24-agent-path-kilocode.md) — underwent a ground-up
  rebuild in April 2026; **two storage eras coexist on disk** for anyone who updated across it, and
  the migration doesn't appear to delete the old (legacy VS Code `globalStorage`) tree — a prime
  orphaned-leftover target in its own right. Current era mirrors opencode's XDG/SQLite shape (it's
  an opencode fork) but with a real orphan-detection gap: no confirmed per-session workspace field
  in the current `kilo.db`, unlike the legacy store or most other IDE-extension agents.
- [Agent path detection: Qwen Code](issues/25-agent-path-qwen.md) — confirms the Gemini CLI fork
  lineage at the top level (single `~/.qwen/` root) but diverges sharply on per-project keying: two
  independent, **unregistered** hash schemes (no `projects.json`-equivalent registry or marker
  file exists anywhere in source), so orphan detection requires opening each chat transcript and
  reading its embedded `cwd` field rather than one cheap machine-wide lookup. Ships its own
  retention sweep for some subpaths but, unlike Gemini, does not auto-prune chat transcripts.
- [Agent path detection: Cline](issues/16-agent-path-cline.md) — standard VS Code extension
  storage, no exotic layering; good orphan signal via `HistoryItem.cwdOnTaskInitialization` in the
  shared `state.vscdb`. Also ships a newer, fully independent standalone CLI/SDK ("ClineCore") with
  its own separate `~/.cline/` tree — a machine can have either, both, or neither surface, both
  need their own adapter logic.
- [Agent path detection: Amp](issues/15-agent-path-amp.md) — one JSON file per thread
  (`~/.local/share/amp/threads/T-<uuid>.json`), and each embeds the workspace's absolute path as a
  `file://` URI plus its git remote — a strong, direct per-thread orphan signal with no heuristics
  needed. Uses `~/.config`/`~/.local/share` dotfile layout on Windows too, unlike most Electron
  agents. Cache directory and default log path are docs-silent.

All 20 agent path-detection tickets (the original 8 plus the 12 added when scope expanded to
spec-kit's list) are now resolved.
- [Agent path detection: orphan-detection logic consolidation](issues/14-orphan-detection-logic.md)
  — `Target` gets a new `orphaned: OrphanStatus` field, four states (`NotApplicable` / `Unknown` /
  `NotOrphaned` / `Orphaned(Confidence)`, `Confidence` = `Confirmed`/`Inferred`), strictly additive
  to `Risk` — see [ADR-0001](../../docs/adr/0001-orphan-status-is-confidence-tiered-and-additive-to-risk.md)
  and the new [`CONTEXT.md`](../../CONTEXT.md). Classified all 20 agents into the four buckets;
  Cursor/Windsurf's shared-DB content is a separate non-orphanable global `Target`, not modeled as
  reclaimable per-project; Devin's third-party path collision gets an adapter-level
  ownership-verification hook, not a universal rule; shared rules-file dedup stays punted to
  scanner-implementation.
- [Scaffold the Nx workspace](issues/09-scaffold-workspace.md) — mirrors spectatui's `develop`
  branch (pnpm + Nx + `@monodon/rust`, fixed-release `nx.json`, husky/commitlint/lint-staged);
  crates `aikill-core` (empty lib) + `aikill` (binary, `clap`-based `--version`/`--help` only).
  `pnpm nx run-many -t build/test/lint/fmt` all pass. Deferred: `nxCloudId` (needs the user's own
  Nx Cloud signup), `repository`/`homepage` fields (no GitHub remote exists yet), and whether the
  root `package.json` or a separate package is the real npx entry point (npm-packaging ticket's
  call). Nothing committed yet.
- [CLI & headless surface](issues/10-cli-headless-surface.md) — `clap` v4 derive, confirmed from
  spectatui's `Cargo.toml`. Flags (not a subcommand) drive headless mode on the root command,
  triggered by presence of any headless flag, TTY-independent; `restore` is the one real
  subcommand (bare = interactive picker, `--all`/`<id>` + `--yes` headless, `--list --json` for
  scripting), no `scan`/`config` subcommands. `--safe`/`--older-than <Nd|Nw|Ny>`/`--agent`/`--root`/
  `--config` select; `--yes` executes (omitted = implicit dry-run plan, exit 0); `--force`/
  `--purge` bypass trash and are the only way to reach `Risk::Review` headlessly (`Keep` stays
  undeletable). One `--json` schema for both plan and executed runs, reusing `Target`'s `Serialize`
  derive. Exit codes 0/1/2/3 (success/usage/scan-error/partial-delete-failure). No `--trash` flag
  (mock was illustrative). Unblocks [Trash/restore mechanics](issues/12-trash-restore-mechanics.md).
- [Config schema](issues/11-config-schema.md) — `~/.aikill/config.toml`, plain hand-editable TOML,
  written with defaults+comments on first run. `[ui]` theme/accent persist on every `t`/`T` toggle
  (nothing else from `State Management` does). `keep_list`: gitignore-style globs relative to
  `$HOME`, hand-edit-only (`[k]` shells to `$EDITOR`), forces `Risk::Keep` as a post-adapter
  override, empty by default. New `project_scan_roots` (`{ path, depth }` list) reconciles the
  mock's `roots ~/ · ~/code` line with a distinct, unrelated concept from the CLI ticket's
  `--root` — walks user code dirs for project-local per-repo targets, config-only in v1, no CLI
  override. Added `Project Scan Root` to `CONTEXT.md`.
- [Trash/restore mechanics](issues/12-trash-restore-mechanics.md) — `index.json` holds an array of
  new `TrashItem` records (id, original_path, a dedicated `trashed_path` subdir per item so names
  never collide, agent, kind, size, trashed_at; days-remaining always derived, never stored).
  `rename()` first, copy+delete fallback across filesystems, all-or-nothing. A new Retention Sweep
  concept runs at the start of every invocation (TUI or headless), purges expired items, and
  surfaces what it purged or failed to purge as a one-line notice rather than staying silent.
  `index.json` writes are temp-file+atomic-rename; missing = empty trash, corrupt = backed up to
  `.bak` and treated as empty. Restore conflicts (original path re-occupied) are refused per-item,
  not fatal to a batch restore. Added `TrashItem` and `Retention Sweep` to `CONTEXT.md`.
- [npm packaging & publish](issues/13-npm-packaging-publish.md) — 5 platform packages shipped as
  `optionalDependencies` of the thin main `aikill` package (unscoped, so `npx aikill` is unchanged),
  `os`/`cpu`-gated so npm skips the wrong ones with no `postinstall`. **Amended**: platform packages
  moved to the `@aikill` scope (`@aikill/darwin-arm64`/`-x64`, `@aikill/linux-x64-gnu`/`-arm64-gnu`,
  `@aikill/win32-x64-msvc`) — no npm Org needed, claiming npm username `aikill` reserves the scope
  for free; each now sets `publishConfig.access: public` since scoped packages default private. Shim
  `require.resolve()`s the one installed platform package and
  `spawn()`s its binary; unsupported platform fails fast pointing at `cargo install aikill` — no
  auto-fallback in v1. Platform packages are deliberately *not* Nx projects (confirmed Nx's fixed
  release groups can mix Rust+npm, but there's no benefit here) — the npm-publish CI job calls Nx's
  programmatic `releaseVersion()` API to get the version and templates them directly. Publish job
  runs parallel to crates.io publish; auth via `NPM_TOKEN` (npm Automation token). Graduated the
  CI/release fog into [CI/release pipeline build-out](issues/27-ci-release-pipeline.md) and spun off
  [Provision npm publishing access](issues/28-provision-npm-token.md) for the token itself.
- [CI/release pipeline build-out](issues/27-ci-release-pipeline.md) — `.github/workflows/ci.yml`
  (straight port) and `release.yml` (ported + the new parallel `npm-publish` job, per npm packaging
  & publish's design) written, plus `tools/scripts/check-release.sh`, `build-artifacts.sh` (ported)
  and the new `npm-publish.mjs` + `packages/aikill/` shim package (renamed from `npm/aikill/`
  post-hoc — see [CI/release pipeline build-out](issues/27-ci-release-pipeline.md)'s amendment).
  One flagged deviation from that
  ticket's stated mechanism: the npm-publish job gets the release version from
  `needs.version.outputs.tag` (already plumbed to the build/upload jobs) rather than re-invoking
  Nx's `releaseVersion()` API, which wouldn't reliably resolve post-tag in a separate job/checkout —
  same intent, more robust mechanism. Also closed a real gap the map hadn't covered: generated
  `crates/aikill/wix/main.wxs` + `License.rtf` for real via `cargo wix init` (fresh `UpgradeCode`
  GUID, real metadata) rather than hand-writing WiX XML, since the MSI build step needed them to
  exist. Verified `build-artifacts.sh` and the npm-publish extraction logic locally end-to-end;
  did not verify an actual CI run, publish, or MSI compile (no tokens / no Windows+WiX locally).
  A Standards+Spec review before commit caught a missing `install.sh` (the map's Notes require it
  alongside crates.io/GitHub Releases/npm — added, adapted from spectatui), a real archive-matching
  bug in `npm-publish.mjs` on the Windows target, and an `os`/`cpu` allowlist on the main npm
  package that contradicted its own graceful-fallback design — all fixed; see the ticket for the
  full review writeup. Nothing committed — left for the user to review.
- [Provision npm publishing access](issues/28-provision-npm-token.md) — `NPM_TOKEN` GitHub Actions
  secret is live. Owning npm account is `tinesoft` (an existing identity, not a fresh `aikill`
  signup), so the `@aikill` scope needed an npm **Organization** named `aikill` created explicitly
  (free, public packages) rather than auto-attaching to a matching username — a real deviation from
  [npm packaging & publish](issues/13-npm-packaging-publish.md)'s "no Organization required"
  reasoning, amended there (Amendment 2). All provisioning this map's Destination depends on for a
  real publish now exists.

The "Scanner implementation" fog graduated into four tickets after a grilling session settled the
`AgentAdapter` trait shape (channel-based streaming, adapter-internal ownership checks, dedup in
`model`) and the crate/threading choices. [Scanner: AgentAdapter trait + 3 reference
adapters](issues/29-scanner-adapter-trait.md) is now resolved: `AgentAdapter` (channel-streaming,
one `std::thread::scope`d thread per adapter), the `orphaned: OrphanStatus` field and 12 new
`AgentId` variants ported into `Target`, `model::dedup_rules_files`, and three real reference
adapters (`crates/aikill-core/src/scanner/{claude,cursor,opencode}.rs`) covering the filesystem-
walk / VS-Code-fork-`state.vscdb` / agent-owned-SQLite families — verified end-to-end via a new
`aikill --json` CLI flag against this dev machine's real Claude Code + Cursor installs (212 real
targets, correct Safe/Review/Keep and orphan classification). One documented compromise: opencode's
orphan status is aggregated per-DB rather than per-project (no live install to verify `storage/`'s
per-project layout). Nothing committed — left for the user to review. This unblocks the three
per-storage-family adapter batches, now the frontier: [remaining filesystem-walk
agents](issues/30-scanner-adapters-filesystem-batch.md), [remaining VS-Code-fork SQLite
agents](issues/31-scanner-adapters-vscode-sqlite-batch.md), [remaining agent-owned SQLite
agents](issues/32-scanner-adapters-agent-sqlite-batch.md) — each a mechanical repeat of one
reference adapter's pattern. Substantial fog remains beyond these three (see Not yet specified
below): ratatui screens, testing strategy, docs, and the 20-agent chip-color/layout pass haven't
graduated into tickets yet.

- [Scanner adapters: remaining filesystem-walk agents](issues/30-scanner-adapters-filesystem-batch.md)
  — 10 more `AgentAdapter`s (Codex, Gemini CLI, Aider, Continue, Amp, RovoDev, Devin, Junie,
  Factory Droid, Qwen) as mechanical ports of the trait pattern, none scanning project-local
  paths (Project Scan Root's job, still fog). Devin's `looks_like_devin_config` implements the
  content-sniffing ownership check; three agents (Codex/RovoDev/Factory Droid) aggregate
  undocumented-scheme session dirs into one `Unknown`-orphan target rather than splitting
  per-project. Devin has a real scanning gap (session storage format is wholly undocumented, so
  nothing is scanned there at all) — the one adapter in this batch that isn't just an
  orphan-detection gap. Verified end-to-end against this dev machine's real JetBrains/Junie
  install (4 IntelliJ versions, ~1.05 GB reclaimable plugin caches found); the other 9 agents
  aren't installed here, so they rely on their research tickets' fidelity, not a live check.
  `cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace all pass (15 unit
  tests). Nothing committed — left for the user to review. [Scanner adapters: remaining VS-Code-
  fork SQLite agents](issues/31-scanner-adapters-vscode-sqlite-batch.md) and [Scanner adapters:
  remaining agent-owned SQLite agents](issues/32-scanner-adapters-agent-sqlite-batch.md) are now
  the frontier.
- [Scanner adapters: remaining VS-Code-fork SQLite agents](issues/31-scanner-adapters-vscode-sqlite-batch.md)
  — 4 more `AgentAdapter`s (Copilot, Windsurf, Cline, Trae) as ports of Cursor's reference-adapter
  shape. Copilot covers all three of its real surfaces (CLI, VS Code extension incl. Insiders,
  JetBrains/LSP home), not just the extension. Cline covers both its VS Code extension and its
  fully independent standalone CLI/SDK, following Junie's dual-surface precedent; its task-history
  orphan signal comes from querying the shared `state.vscdb`, not a per-directory field. Trae is
  deliberately the narrowest adapter — lower research confidence plus its explicit instruction not
  to attempt orphan detection on `ModularData` (emitted as one non-orphanable blob). Extracted the
  `workspace.json`-based orphan check (previously private to `cursor.rs`) into a shared
  `workspace_orphan_status` helper in `scanner/mod.rs`, since this batch needed the identical
  mechanism in three more adapters. **Verified end-to-end** on this dev machine's real Copilot +
  Windsurf installs (Cline/Trae aren't installed here): 204 real targets, 0 scan errors, a real
  orphan-status mix across ~90 `workspaceStorage` dirs, Copilot's 300 MB binary cache and
  Windsurf's 296 MB browser bundle / 231 MB embedding index all found correctly. `cargo build/test/
  clippy -D warnings/fmt --check` and the full Nx workspace all pass (19 unit tests, up from 15).
  Nothing committed — left for the user to review. [Scanner adapters: remaining agent-owned SQLite
  agents](issues/32-scanner-adapters-agent-sqlite-batch.md) is now the sole remaining frontier
  ticket.
- [Scanner adapters: remaining agent-owned SQLite agents](issues/32-scanner-adapters-agent-sqlite-batch.md)
  — the last 3 `AgentAdapter`s (Kilo Code, Goose, Zed), completing all 20. Kilo Code covers both
  its legacy VS Code era (`state.vscdb`'s `taskHistory`, keyed by a `workspace` field rather than
  Cline's `cwdOnTaskInitialization`) and current XDG/SQLite era (`kilo.db`'s per-session field
  stays `Unknown`, a real gap per its research). Goose mirrors opencode's XDG shape on macOS *and*
  Linux plus a Windows branch under `%APPDATA%\Block\goose`; its `recipes/` gets `Kind::Rules` +
  `Risk::Review` per the research ticket's explicit call. Zed splits config from data (a first —
  every prior adapter has one base root); **corrected a mismatch** between this ticket's own body
  text (`OrphanStatus::Unknown` for `threads.db`) and [orphan-detection logic
  consolidation](issues/14-orphan-detection-logic.md)'s actual answer, which places "Zed's
  `threads.db` as a whole" in the `NotApplicable` bucket alongside Cursor/Windsurf's shared chat
  DB — implemented as `NotApplicable`, matching that precedent. Deliberately left Zed's general-
  editor `db/0-stable/db.sqlite` (undocumented schema, not agent-specific) unimplemented rather
  than guess. **Verified end-to-end** against this dev machine's real Zed install (Goose/Kilo Code
  aren't installed here): 8 real targets, 0 scan errors, `node/` cache within 1% of the research
  ticket's audited size. `cargo build/test/clippy -D warnings/fmt --check` and the full Nx
  workspace all pass (21 unit tests, up from 19). Nothing committed — left for the user to review.
  All three scanner-adapter batch tickets are now resolved — every one of the 20 agents has an
  `AgentAdapter`. Graduated [Wire all 20 scanner adapters into the CLI
  scan](issues/33-wire-all-adapters-into-cli.md): `reference_adapters()` still only returns the
  original 3 proof-of-concept adapters, and extending it to the full 20 wasn't specifiable until
  every adapter existed.
- [Wire all 20 scanner adapters into the CLI scan](issues/33-wire-all-adapters-into-cli.md) —
  new `all_adapters()` alongside `reference_adapters()` (kept intact for docs/tests), listing all
  20 in `AgentId`'s declared order; `run_json_scan()` now calls it. Verified end-to-end: `aikill
  --json` on this dev machine returns 429 targets across the 6 installed agents (Claude, Copilot,
  Cursor, Junie, Windsurf, Zed), zero scan errors. The scanner side of this map's Destination is
  now feature-complete for all 20 agents; the frontier moves to the ratatui/model-layer fog below.
- [Chip colors + Triage layout for 20 agents](issues/34-chip-colors-triage-layout-20-agents.md) —
  Triage cards are found-only (no card for an agent with 0 targets here); the card grid caps at 2
  visible rows and scrolls past that, signalled by an edge scrollbar (winner of 3 prototyped
  affordances — partial-row peek-fade and a row-counter footer lost); the detail strip below stays
  pinned at its original height/position rather than shrinking. The 12 new chip colors follow the
  existing 8's recipe (hue-spaced for max distinguishability, not clustered by product lineage),
  derived by greedily maximizing pairwise hue spacing against the 7 fixed saturated originals
  (windsurf's desaturated outlier stays a one-off). Ported into `design/README.md` (color table +
  Triage section) and `Aikill.dc.html` (`AGENTS`/`AGENT_ORDER` extended to 20, `drawCards()`
  rewritten, `onKey` fixed). Surfaced and fixed a related latent bug the ticket didn't originally
  scope: Agent-split's sidebar (screen 2) also assumed ≤8 agents with no overflow handling — now
  clips with a `+ N more` line. The prototype (`design/prototype-triage-20-agents.html`) was
  captured on `prototype/triage-20-agent-chips`, not `develop`. Verified via Node-level syntax +
  logic checks only (all 20 agents present, unique colors, overflow paths exercised in the data
  layer); no browser/visual check was run — flagged for a human eyeball before treating this as
  fully verified.

- [Config persistence](issues/35-config-persistence.md) — `crates/aikill/src/config.rs`
  implements [Config schema](issues/11-config-schema.md)'s decisions for real: `Config`/`Ui`/
  `ProjectScanRoot` structs, a raw-string `DEFAULT_CONFIG_TOML` scaffold (so the in-memory default
  and first-run file can't drift), `load_or_init` (missing → scaffold + defaults, corrupt → `.bak`
  + reset, both with a notice, never a hard error), `Config::save`, and `apply_keep_list` (globset-
  matched, `$HOME`-relative). Wired into `main.rs` as `mod config;` under `#[allow(dead_code)]` —
  nothing calls it yet, by design; that's [CLI headless surface: implement flags & restore
  subcommand](issues/37-cli-headless-execution.md) and [Model layer: AppState + event loop
  skeleton](issues/38-model-layer-appstate.md)'s job. 8 new unit tests, full `cargo`/Nx pipeline
  green. [Trash & restore mechanics: execution](issues/36-trash-restore-execution.md) is now the
  sole remaining frontier ticket. Nothing committed — left for the user to review.
- [Trash & restore mechanics: execution](issues/36-trash-restore-execution.md) —
  `crates/aikill/src/trash.rs` implements [Trash/restore mechanics](issues/12-trash-restore-mechanics.md)'s
  decisions for real: `TrashItem`/`TrashIndex` (`serde_json`-backed `index.json`, temp-file +
  atomic-rename saves, missing → empty/no notice, corrupt → `.bak` + notice), hash-based
  collision-checked 8-hex-char ids, `move_to_trash` (`rename()` first, all-or-nothing
  copy+delete-source fallback via an injectable-renamer test seam), `restore` (refuses per-item on
  a re-occupied `original_path`, not fatal to a batch), and `retention_sweep` (purges items past
  `RETENTION_DAYS`, leaves deletion failures in the index for retry). Added `Deserialize` to
  `aikill-core`'s `AgentId`/`Kind` enums (previously `Serialize`-only) so `TrashItem` round-trips
  through JSON, and the new `time` crate (RFC3339 formatting/parsing — no chrono/uuid/rand were
  already in the workspace). Wired into `main.rs` as `mod trash;` under `#[allow(dead_code)]`, same
  as `mod config;` — nothing calls it yet, by design; that's [CLI headless surface: implement flags
  & restore subcommand](issues/37-cli-headless-execution.md) and [Model layer: AppState + event
  loop skeleton](issues/38-model-layer-appstate.md)'s job, both of which are now unblocked (their
  `Blocked by: 35, 36` is fully resolved) and are the new frontier. 14 new unit tests, full
  `cargo`/Nx pipeline green. Nothing committed — left for the user to review.
- [CLI headless surface: implement flags & restore subcommand](issues/37-cli-headless-execution.md)
  — rewrote `crates/aikill/src/main.rs` around `clap` v4 derive: `--safe`/`--older-than
  <Nd|Nw|Ny>`/`--agent`/`--config` select, `--yes` executes (else dry-run plan, exit 0),
  `--force`/`--purge` (treated as synonyms — a flagged judgment call) bypass the trash and widen to
  `Risk::Review`, `Risk::Keep` always protected. `restore` subcommand: `--list`, `<id>`/`--all`
  (dry-run without `--yes`, per-item continue-past-failure with `--yes`). Retention Sweep runs at
  the top of both paths. `--json` for a dry-run plan stays a bare `Target[]`; an executed run
  becomes `{ targets: [...+deleted/error], summary: {...} }` — an object, per the most literal
  reading of the ticket's schema wording (flagged for review). Extended `aikill_core::scan()` to
  return a new `ScanOutcome` (targets + collected per-adapter errors) so exit code 2 (scan error)
  is actually reachable — previously adapter errors were stderr-logged and silently dropped, with
  no path to the caller at all. Exit-code precedence: scan errors (2) win over delete-attempt
  errors (3) over success (0); usage errors (bad `--older-than`, conflicting `restore` args) are 1.
  **Real bug caught during end-to-end verification**: `--root` was originally declared on both
  `ScanOpts` and `RestoreArgs`; `aikill --root X restore --list` silently bound `--root` to the
  unused scan-side field (clap parses root flags before the subcommand token), so `restore` read
  the real `$HOME`'s trash instead of the fixture's — harmless only because the real trash was
  empty. Fixed by hoisting `--root` to a single `global = true` flag on `Cli`. Verified end-to-end,
  split by risk: read-only checks (dry-run plan, `--json`, filters, `restore --list`) ran against
  this dev machine's real installs (269 real Safe targets found); the destructive paths (`--yes`,
  `--force` permanent-delete, trash + full restore round-trip, conflict/not-found refusal) ran
  against a synthetic fixture home under `--root` instead of real agent data, deliberately, given
  how hard-to-reverse a real headless delete is — confirmed the real machine's trash stayed empty
  throughout. 9 new unit tests, full `cargo`/Nx pipeline green. Nothing committed — left for the
  user to review.
- [Model layer: AppState + event loop skeleton](issues/38-model-layer-appstate.md) —
  `crates/aikill/src/app.rs` implements `AppState` (`view`/`selection`/`marked`/`sort`/`filter`/
  `modal`/`scan`, per `design/README.md`'s State Management shape) as plain, unit-testable
  transition functions: scan streaming over `aikill_core::scan`'s own `Receiver<Target>` (no extra
  thread needed), `t`/`T` persisting immediately via `Config::save`, a delete flow mirroring the
  headless CLI's default protection exactly (`Risk::Keep`/`Risk::Review` both stay protected, only
  `Safe` moves to trash — no `--force` equivalent interactively), and sort/filter/mark/selection
  transitions bounded per view (`clamp_selection` re-bounds after anything that can shrink a
  list). `main.rs` gained a real event loop (`crossterm` raw-mode/alt-screen + `ratatui::Terminal`
  + bounded event polling → `AppState::handle_key`), replacing the old "interactive mode isn't
  implemented yet" stub — `aikill` with no headless flags now actually runs it, rendering one
  placeholder status line rather than any of the five designed screens (still ratatui-screen fog).
  Added `crossterm`/`ratatui` as dependencies (previously only in `keywords`, not actually pulled
  in). **Verified end-to-end with a real pty** (`script`): raw mode + alt screen enter/leave
  exactly once, the loop redraws each ~80ms tick without busy-spinning, `q q` exits cleanly (exit
  0) — no panics, no leaked terminal state; no screen content existed yet to visually verify, and
  none was claimed. 29 new unit tests (58 total in the binary crate), full `cargo`/Nx pipeline
  green. Nothing committed — left for the user to review. This was the map's last "carries
  execution" gap — see Not yet specified below for what's left before the Destination is reached.

The "ratatui screen implementation" fog graduated after a grilling session settled the batching
question: shared chrome first, then per-screen. [Shared chrome + Splash + Scanner reference
screen](issues/39-ratatui-chrome-splash-scanner.md) bundles the header/key-hint-row/status-bar
chrome, the Splash and Scanner (recommended default) views, all 4 modals (Confirm/Deleting/Help/
Quit), and the mouse hit-test registry mechanism — the reference every later screen ticket draws
against, mirroring how the scanner-adapter fog graduated (trait + 3 reference adapters, then
batched follow-ups). The remaining 3 views are ticketed by shared-`AppState`-selection-family,
blocked on the reference ticket but not chained to each other: [Path tree](issues/40-ratatui-path-tree.md)
(shares Scanner's flat-list `move_selection` pattern), [Agent split](issues/41-ratatui-agent-split.md)
and [Triage](issues/42-ratatui-triage.md) (both share `move_agent_selection`, built in that order so
Triage can reuse Agent split's conventions), and [Overview](issues/43-ratatui-overview.md) last
(no selection at all, purely presentational). The session also decided: screen tickets defer
`TestBackend` snapshot testing to the "Testing strategy" fog rather than each deciding their own
approach (verify via real pty runs instead, matching ticket 38's precedent).
- [Shared chrome + Splash + Scanner reference screen](issues/39-ratatui-chrome-splash-scanner.md)
  — built `crates/aikill/src/theme.rs` (Design Tokens as `Color::Rgb`, `COLORTERM`-gated ANSI-16
  fallback) and `crates/aikill/src/ui/{mod,chrome,hittest,splash,scanner,modals}.rs`, replacing
  `main.rs`'s placeholder event loop. Hit-testing is data (`HitAction` enum), not per-frame
  closures — simpler than the mock's `reg(x,y,w,h,cb)` under the borrow checker. Small, noted
  `AppState` amendments: `select_list_index` (mouse needs an absolute setter), `scan.elapsed` +
  `home()` (header's elapsed-time summary), `Modal::Deleting` gained `freed_bytes`/
  `deleted_count`/`error_count` (Deleting modal's completion footer). `[b]` tar-backup renders as
  a hint only (no feature behind it — out of scope); the Deleting modal shows the final report
  immediately rather than faking the mock's per-line animation (confirm_delete already runs
  synchronously). Agent split/Path tree/Overview/Triage get shared chrome around a "not built yet"
  placeholder so `1`-`5` switching is visibly wired ahead of tickets 40-43.
  **Verified end-to-end via a real pty run** (a Python pty driver + `pyte` terminal emulator, since
  a pty without an explicit `TIOCSWINSZ` renders nothing — noted for future tickets reaching for
  this approach): Splash → populated Scanner against this dev machine's real installs (429 real
  targets, 6 agents), mouse click moving the row selection precisely, `t`/`T` confirmed distinct
  `Color::Rgb` per accent in the raw stream, and a full mark → confirm → delete → trash → restore
  round-trip against a synthetic fixture `--root` (not real agent data, same precedent as tickets
  37/38). Caught and fixed 3 real layout bugs the pty run exposed: splash's scan log was centering
  each line individually instead of sharing a left edge; the Scanner detail strip's note and
  right-aligned verdict shared one `Rect` so a long note ran into the verdict text; the status
  bar's marked-bar/pct used fixed `x` offsets that a longer stats string ran into. All fixed via
  proper `Layout` splits. `cargo build/test/clippy -D warnings/fmt --check` and the full Nx
  workspace pipeline green (58 unit tests, unchanged — no `TestBackend` coverage yet, per the
  session's own deferral). Nothing committed — left for the user to review. [Path
  tree](issues/40-ratatui-path-tree.md), [Agent split](issues/41-ratatui-agent-split.md),
  [Triage](issues/42-ratatui-triage.md), and [Overview](issues/43-ratatui-overview.md) are now
  unblocked and are the frontier.
- [Path tree](issues/40-ratatui-path-tree.md) — `crates/aikill/src/ui/path_tree.rs`: a directory
  tree built fresh every frame from `visible_targets()` (no new `AppState` tree state; no
  expand/collapse either — the mock always shows `▾`, never `▸`, and its own key handler never
  toggles it). Selection deliberately stayed exactly as `move_selection`'s existing `PathTree` arm
  already had it — flat `list_index` over the current sort order, not tree-visual order — per the
  ticket's own "most mechanical repeat of Scanner" framing. Real finding: `Aikill.dc.html`'s `[k]`
  add-pattern hint is decorative in the mock too (its `onKey` binds `k` to move-up on every view,
  never to an editor) — since keyboard `k` is already the global vim-style up alias, this ticket
  left it alone and wired the real `$EDITOR`-shelling feature (which Config schema already decided
  should exist) to a mouse click on that row instead, via a new `main.rs::open_keep_list_editor`
  that suspends/restores the terminal and reloads+reapplies the keep-list through 2 new `AppState`
  methods (`config_path()`, `reload_config()`). Bulk actions `[A]`/`[N]` reuse existing
  `mark_all_safe`/`clear_marks`; `[C]`/`[S]`/`[O]` needed 2 new `AppState` methods
  (`mark_all_by_kind`, `mark_all_orphaned`, both mouse-clickable via new `HitAction` variants).
  **Verified end-to-end**: real pty run against this dev machine's real installs (429 targets,
  genuinely nested paths — no synthetic fixture needed for tree depth) confirmed indentation,
  aggregate sizes, and that clicking `[C]` marked exactly its advertised 273 paths/6.5 GB;
  `$EDITOR` wiring verified against a synthetic fixture with a non-interactive stand-in editor.
  Surfaced a test-harness gotcha worth remembering for the next screen ticket: mouse click
  coordinates are 0-based in `AppState`/`HitRegistry`, but the wire protocol (`crossterm`'s SGR
  parsing) is 1-based — an easy off-by-one row when scripting a pty click. 62 unit tests (4 new),
  full `cargo`/Nx pipeline green. Nothing committed — left for the user to review.
- [Agent split](issues/41-ratatui-agent-split.md) — 34-cell `Agents` sidebar + `≈56%` per-agent
  list + `Detail` block, per `design/README.md`'s "2. Agent split" section. Real, flagged deviation
  from `Aikill.dc.html`: the mock hard-caps `←`/`→` navigation at whatever the sidebar's fixed grid
  can show (agents past that are simply unreachable); since `AppState::move_agent_selection`
  (ticket 38) already cycles the full 20-agent range with no notion of "visible" and giving it one
  would mean threading terminal size into the state layer, the sidebar instead **scrolls its
  window** to keep the selection visible (`+ N more` / `+ N more ↑` / `↑ N · M more ↓`), satisfying
  the doc's "navigation is bounded to the same visible set" in spirit while keeping every agent
  reachable. Small amendments: `AppState::targets_for_agent` private → `pub(crate)`,
  `select_list_index` (ticket 39) made view-aware (was hardcoded to `visible_targets().len()`,
  wrong for this view's `targets_for_agent`-backed list), new `select_agent_index` (sidebar click),
  new `theme::agent_display_name` (ported from `Aikill.dc.html`'s name table — nothing needed the
  friendly form before). Registered sidebar rows, list rows, and the two functional detail action
  hints (`[space] mark`/`[d] delete`, 2 new `HitAction` variants) as clickable; `[o]`/`[i]` stay
  decorative text, same precedent as Scanner's `[b]` hint. **Real bug caught during pty
  verification and fixed pre-review**: `Detail` read `items.first()` instead of
  `items.get(state.selection.list_index)`, so selecting a different row never updated the Detail
  pane — caught by scripting a real mouse click and diffing the rendered detail against the actual
  selection. **Verified end-to-end** via pty against this dev machine's real installs (429 targets,
  6 populated agents): sidebar scroll-overflow exercised in both directions (real — the sidebar
  lists all 20 agents regardless of what's found), keyboard and mouse agent-switching, empty-agent
  handling, and a real (never-confirmed) delete-confirm modal via the `[d] delete` hit region.
  `cargo build/test/clippy -D warnings/fmt --check` and the full Nx pipeline green; no new
  `#[test]`s (62 unchanged), deferred to "Testing strategy" per ticket 39's precedent. Nothing
  committed — left for the user to review. [Triage](issues/42-ratatui-triage.md) is next (built
  after this one so it can reuse whatever agent-selection rendering conventions landed here);
  [Overview](issues/43-ratatui-overview.md) is last.
- [Triage](issues/42-ratatui-triage.md) — `crates/aikill/src/ui/triage.rs`: found-only card grid
  pinned to a 22-row (2-row) window with `Layout` `Length(22)`+`Min(0)` so the detail strip below
  never shrinks, card math (`floor((w-2)/4)` width, all 6 content rows including the mock's
  one-color-for-the-whole-bar marked-share quirk) ported line-for-line from `Aikill.dc.html`'s
  `drawCards()`, plus its edge scrollbar. The >2-row scroll offset is **derived, not stored** —
  extracted to a pure `visible_row_offset` function reusing [Agent
  split](issues/41-ratatui-agent-split.md)'s sidebar-scroll formula shape at row instead of
  per-agent granularity (same "pin selection to the window's trailing edge" invariant,
  intentionally not the mock's stateful minimal-movement `cardScroll`). `AppState` gained a
  `View::Triage` arm on `move_selection`/`select_list_index`/`toggle_mark_selected` (found-only,
  mirroring the existing `AgentSplit` arms), a `list_index` reset on `move_agent_selection`'s
  `Triage` arm (matching `AgentSplit`'s, a small gap the ticket didn't call out), and new
  `select_card_index` + `HitAction::SelectCardIndex`. **Real bug caught and fixed**: `poll_scan`
  unconditionally snapped `view` back to `Scanner` on scan completion regardless of what view the
  user had already switched to — pre-existing since ticket 38, only exposed once this ticket's own
  pty run switched views mid-scan; now gated on `view == Splash`, matching the design doc's literal
  "auto-transitions off the **splash**" wording, with a regression test. **Verified end-to-end** via
  pty against this dev machine's real installs (429 targets, 6 found agents — exactly 2 rows, no
  overflow): card switching (keyboard and a real computed-coordinate mouse click), per-card detail-
  strip navigation and marking (status bar reclaimable total matched exactly), and the view-clobber
  fix all confirmed live; the >2-row scroll/scrollbar path itself has no live fixture here, covered
  instead by 4 unit tests on `visible_row_offset`. `cargo build/test/clippy -D warnings/fmt --check`
  and the full Nx workspace pipeline green (72 unit tests, up from 62). Nothing committed — left for
  the user to review. [Overview](issues/43-ratatui-overview.md) is now the sole remaining frontier
  ticket, and the last one on the map.
- [Overview](issues/43-ratatui-overview.md) — `crates/aikill/src/ui/overview.rs`: `Reclaimable`
  hero (fixed height 11) + `By agent` filling the rest of the left column, `Biggest wins` (fixed
  height 17) + `Staleness` filling the rest of the right, a straight `Layout` port of
  `Aikill.dc.html`'s `drawOverview()`. Confirmed the ticket's own prediction: no new `AppState`
  state needed, nothing to register beyond `By agent`'s rows as `HitAction::StatusBarNoop` (same
  "clickable per spec, nothing to select" precedent as `chrome.rs`'s status bar). **Real UX gap
  found and ported back into the design source of truth** (not left a Rust-only deviation, per this
  map's Notes): `Aikill.dc.html`'s `drawOverview()` reused Agent split's `byAgent()` (every agent),
  invisible in the original 8-agent demo but pure `0 paths · 0 B` noise now that only 6 of 20
  possible agents are found on this dev machine — switched to found-only (`foundAgents()`, ticket
  34's own helper), updated `design/README.md`'s Overview prose and `Aikill.dc.html` to match,
  verified with the same Node syntax-check ticket 34 used. Two smaller judgment calls: the `·  ●
  N safe ◐ N review ★ N protected` breakdown is computed for real from `state.marked` (the mock
  hardcodes `12 safe 5 review 3 protected` as demo-fixture text); the `≥3 months → warn` staleness
  rule uses each bucket's own identity rather than the mock's `its[0].days>=90` per-item check,
  favoring `design/README.md`'s plain-language rule where the two disagree. The mock's `[enter]
  mark everything older than 3 months` hint stays decorative — this ticket's own text is explicit
  Overview has no marking beyond the shared global keys. **Verified end-to-end** via pty against
  this dev machine's real installs (429 targets, 6 found agents): all 4 panels' aggregates matched
  Scanner's own per-target data, found-only `By agent` confirmed showing exactly 6 rows with no
  zero-count noise, theme toggling and marking-then-switching-back both updated the hero correctly.
  Also fixed a decode bug in this ticket's own pty verification harness (per-chunk UTF-8 decoding
  corrupting box-drawing characters split across a read boundary) — cosmetic-only, and very likely
  present harmlessly in [Triage](issues/42-ratatui-triage.md)'s own transcript too, but doesn't
  change anything that was actually verified there. `cargo build/test/clippy -D warnings/fmt
  --check` and the full Nx workspace pipeline green (72 unit tests, unchanged — this view added no
  new `AppState` logic to test). Nothing committed — left for the user to review.

  This was the map's last ratatui screen ticket. All five main views plus splash and modals now
  exist — the scanner, model layer, config/trash mechanics, CLI, and every screen this map's
  Destination named are built. What's left is entirely in **Not yet specified** below.
- [Testing strategy](issues/44-testing-strategy.md) — `insta` (new dev-only dependency) for
  ratatui `TestBackend` snapshot tests, one populated-state render per view/modal (10 total:
  Splash + 5 main views + 4 modals) comparing plain cell-symbol text only (never color, so
  `COLORTERM`-independent); a shared `Target`/`AppState` fixture builder at
  `crates/aikill/src/test_fixtures.rs`; real on-disk fixture-tree tests added to the 3
  reference-family scanner adapters (Claude/Cursor/opencode) — the other 17 stay covered by their
  existing trait-shape tests, per the map's own "mechanical ports" framing; 3 new binary-level CLI
  integration tests (`crates/aikill/tests/cli.rs`, hand-rolled `std::process::Command`, no
  `assert_cmd`) covering a dry-run plan, an empty `restore --list`, and a full delete→trash→restore
  round trip against a fixture `--root`. No CI changes needed — confirmed `ci.yml`'s existing Test
  job already runs `cargo test` across the whole workspace. Full `cargo`/Nx pipeline green (24
  `aikill-core` tests, 92 `aikill` unit+snapshot tests, 3 new CLI integration tests). This was the
  last item this map's Notes and Destination called for. Nothing committed — left for the user to
  review.

- [aikill's own docs](issues/45-aikill-docs.md) — root `README.md` rewritten (badges, real feature
  list, spectatui-matching install methods, real flag surface transcribed from `main.rs`, key
  bindings from `design/README.md`), replacing its stale scaffolding-era stub; new `CONTRIBUTING.md`
  mirroring [spectatui](https://github.com/tinesoft/spectatui)'s (devcontainer setup, develop-based
  git flow, commit conventions, build/test/lint, release process) with aikill's npm-publish addition
  flagged as a template delta. This was the map's last piece of fog — nothing remains unspecified.

A follow-on gap surfaced after that: `ui/scroll.rs`'s scrollbar glyph (drawn by [Chip colors +
Triage layout for 20 agents](issues/34-chip-colors-triage-layout-20-agents.md) and the pre-map fix
that extended it to Scanner/Path tree) was visual-only in several blocks — clicking or dragging it
did nothing, and two more blocks (Agent split's item list, Triage's detail strip) turned out to
have the same render-from-row-0 bug with no scrollbar at all. This was charted and worked as its
own map, `.scratch/mouse-scrollbar/map.md`, rather than reopened here (this map's Destination had
already been reached), then **merged into this map** — its issues renumbered 46-53 into this map's
`issues/` directory — so this repo keeps a single map as its canonical build record instead of two.
Six of its eight tickets are resolved:

- [Mouse-interactive scrollbar: shared mechanism + Scanner
  reference](issues/46-shared-mechanism-scanner-reference.md) — built and wired into Scanner's
  Targets block: `ui/scroll.rs` gained `ScrollTrack`/`row_to_index` (track-row→item-index,
  proportional across the full list) and an opt-in `register_hits` (kept separate from
  `draw_scrollbar` so Path tree/Triage don't get wrong mouse behavior wired in before their own
  tickets decide their row→index mapping); `ui/hittest.rs` gained
  `NudgeListIndex`/`ScrubListIndex`; `main.rs` gained transient drag state + `Drag`/`Up`/wheel
  event handling. Verified end-to-end via a real pty run (40-target fixture, every drag row
  checked against `row_to_index`'s prediction, both edge clamps, wheel independent of
  hit-testing).
- [Mouse-interactive scrollbar: Agent split's item
  list](issues/51-agent-split-item-list-scrollbar.md) — fixed the pre-existing render-from-row-0
  bug and wired mouse interaction onto `ui/agent_split.rs::draw_item_list` in one pass; needed
  **no new `HitAction`** since the block already drove `list_index` (unlike Path tree/Triage's
  card grid), so the shared-mechanism ticket's `NudgeListIndex`/`ScrubListIndex`/
  `ActiveDrag::List` plumbing applied unchanged. Resolved the wheel-routing question the Agent
  split sidebar ticket left open: wheel stays exclusively on the sidebar (choosing an agent is
  the more frequent action; hover-based routing has no precedent in this codebase) — the item
  list keeps full arrow/track/drag support, just not wheel. Verified via a new
  `agent_split_item_list_overflow_shows_scrollbar` snapshot test plus a real pty run (26 Claude
  targets overflowing a 132x40 window): arrow clicks, bare track click, a full drag landing
  proportionally on the true last item, drag-past-edge clamp, and wheel confirmed to drive the
  sidebar's agent (not the item list) both directions.
- [Mouse-interactive scrollbar: Path tree's Filesystem
  block](issues/47-mouse-scrollbar-path-tree.md) — repeated the reference ticket's pattern, but a
  `Dir`-row click needed a new `HitAction::ScrubPathTree` (not a reuse of `ScrubListIndex`, since
  a tree row isn't always a `list_index`): resolves to that `Dir`'s first descendant leaf, found
  by scanning forward through the flattened tree — falls out for free from how `flatten` already
  orders a `Dir`'s children immediately after it. Arrow clicks reuse `NudgeListIndex` unchanged
  (they nudge the raw `list_index`, same as `↑`/`↓`, never in tension with the `Dir` question).
  `HitAction` dropped `Copy` (kept `Clone`) to carry the per-frame `row → list_index` mapping.
  Verified with 5 new unit tests plus a real pty run against a two-level-nested fixture (`.claude`
  → `projects` → 35 leaves, plus a sibling leaf), sweeping every track row for both bare-click and
  full-drag, both edge clamps, and wheel scroll.
- [Mouse-interactive scrollbar: Triage's card grid](issues/48-mouse-scrollbar-triage-card-grid.md)
  — repeated the reference ticket's pattern at row-of-cards granularity: `AppState` gained
  `select_card_row`/`nudge_card_row` (`row_width`-parameterized, not hardcoded to 4 — that's UI
  layout knowledge, now `ui/triage.rs::CARDS_PER_ROW`); new `HitAction::NudgeCardRow`/
  `ScrubCardRow` variants since a grid row isn't a `list_index`. Decided the two questions this
  ticket left open: wheel scroll steps by one **row** (4 cards), matching the scrollbar's own
  row-windowed geometry rather than keyboard `↑`/`↓` (which turned out to drive the *detail
  strip* on Triage, not cards at all — a false tie-breaker); and, since this ticket landed before
  Triage's detail strip ticket, it claims mouse-wheel input for the card grid outright (today the
  only scrollable block in Triage's view). Verified end-to-end via a real pty run (9-agent
  fixture, 3 grid rows over a 2-visible-row window): arrow click + edge clamp, bare track click
  (top/bottom), a full drag sweep, drag-past-edge clamp, and wheel scroll, all read back through
  the detail strip's title text.
- [Mouse-interactive scrollbar: Agent split's
  sidebar](issues/49-agent-split-scrollbar-conversion.md) — converted the sidebar's `+N more` text
  hint to the shared scrollbar column, reclaiming its row (17 of 20 agents now visible at the
  132x40 reference size, up from 16). Needed **no new `AppState` methods** — the degenerate case
  held: one agent per sidebar row means `select_agent_index`/`move_agent_selection` (already
  driving `←`/`→` and row clicks) *are* the jump/nudge transitions, unlike Triage's card grid or
  Path tree. New `HitAction::NudgeAgentIndex`/`ScrubAgentIndex` (the latter a bare `ScrollTrack`,
  no `row_width` wrapper needed) plus a `main.rs::AgentSidebar` drag arm. Claimed mouse-wheel for
  the sidebar outright since the item list has no scroll window yet. Verified end-to-end via a
  real pty run (all 20 agents, since the sidebar lists every known agent regardless of found
  targets): arrow click, up/down; a bare track click; a full drag sweep landing on Trae (the true
  last agent, proportional across the *full* list — not the 17th agent visible in the window,
  which this ticket's own first test draft wrongly assumed); drag-past-edge clamp; wheel
  nudge/undo. `agent_split_populated`'s snapshot updated to match.
- [Mouse-interactive scrollbar: Triage's detail
  strip](issues/52-triage-detail-strip-scrollbar.md) — fixed the pre-existing render-from-row-0
  bug and wired mouse interaction onto `ui/triage.rs::draw_detail_strip` in one pass, mirroring
  Agent split's item list ticket's pattern exactly; needed **no new `HitAction`** for the same
  reason (already drove `list_index`, already clamped per the selected card's agent). Resolved
  the wheel-routing question inherited from Triage's card grid ticket: wheel stays on the card
  grid unconditionally, the symmetric answer to the Agent split item list ticket's sidebar call
  (picking a card is the more frequent action; the strip already has full arrow/track/drag
  support from this ticket). Verified via a new
  `triage_detail_strip_overflow_shows_scrollbar` snapshot test plus a real pty run against this
  dev machine's real installs (Cursor's card, 198 targets overflowing the strip's ~11-row
  window): arrow click, bare track click, a full drag landing proportionally on the true last
  item, drag-past-edge clamp, and wheel confirmed to move the card selection (a row-of-4 nudge),
  not the strip's own row.

- [Mouse-interactive scrollbar: test coverage](issues/50-mouse-scrollbar-test-coverage.md) —
  direct-call tests, not a reusable pty harness: each of the six scrollbar tickets already did one
  real pty run as human-facing verification, so a harness would only re-prove the plumbing, not add
  regression coverage. Filled the real gaps instead — 4 new tests on `main.rs`'s previously-untested
  drag-handling glue (`scrub_to_row`/`scrub_to_card_row`/`scrub_to_agent_index`/`wheel_scroll`,
  exactly the layer where this map's actual bugs have lived), 4 new tests on `ui/hittest.rs`'s
  `HitRegistry` (inclusive bounds, last-registered-wins on overlap), and a new
  `triage_card_grid_overflow_shows_scrollbar` snapshot test (a 9-distinct-agent fixture forcing 3
  grid rows) — the one block of the six with no overflow-scrollbar snapshot yet, since its own
  6-agent fixture never exceeded 2 rows. `ui/scroll.rs`'s pure mapping functions and Agent split's
  sidebar (always renders all 20 agents, so its existing `agent_split_populated` snapshot already
  exercises the scrollbar every run) needed nothing further. `cargo build/test/clippy -D warnings/
  fmt --check` and the full Nx workspace pipeline green (110 unit/snapshot tests in the binary
  crate, up from 101). Nothing committed — left for the user to review.

- [Mouse-interactive scrollbar: windowing for Path tree's Protected
  block](issues/53-path-tree-protected-windowing.md) — grilled (no selection concept exists for
  keep-list entries at all, so [the shared mechanism ticket](issues/46-shared-mechanism-scanner-reference.md)'s
  selection-derived `window_offset` has nothing to key off). Decided the block stays out of
  "mouse-interactive scrollbar" territory entirely, following Overview's `By agent` precedent (a
  static `+ N more` line, no drag/click/wheel) rather than inventing a new selection or
  scroll-position primitive for a hand-typed, naturally-small list. Grounding the question surfaced
  a real dead-end bug along the way: `+ add pattern`'s `[k]` → `$EDITOR` action is mouse-click-only
  (no keyboard fallback), and the pre-existing render silently stopped drawing that row once
  patterns filled the block — leaving no way to add a new pattern at all. Fixed by always reserving
  its footer row, with `+ N more` shown above it only when truncated. No new `AppState` state or
  `HitAction` variants. New snapshot test `path_tree_protected_overflow_shows_more_line`. `cargo
  build/test/clippy -D warnings/fmt --check` and the full Nx workspace pipeline green (111
  unit/snapshot tests, up from 110). This was the mouse-scrollbar effort's last open ticket — no
  tickets remain open anywhere on this map.

## Not yet specified

Every piece of architecture, screen, mechanic, testing strategy, docs, and mouse-interaction gap
this map's original Notes and Destination (and the merged mouse-scrollbar effort) called out has
been decided and built. No open tickets remain; nothing is unspecified.

Separately, not fog but worth noting: [CI/release pipeline
build-out](issues/27-ci-release-pipeline.md) and [Provision npm publishing
access](issues/28-provision-npm-token.md) built and provisioned a real release pipeline, but no
ticket has verified an actual CI run, MSI compile, or npm publish end to end — no Windows+WiX, no
live trigger, and no push to the `tinesoft/aikill` remote has happened yet (no tags, no Actions
runs). This is not an open decision — it's pending user action (pushing, triggering workflows),
not something a wayfinder ticket resolves. (The earlier note about a large uncommitted working
tree is now stale: every ticket's work since [Wire all 20 scanner adapters into the CLI
scan](issues/33-wire-all-adapters-into-cli.md) through the mouse-scrollbar effort's five merged
commits has been committed. The merge of `.scratch/mouse-scrollbar/` into this map — this edit and
the renumbered `issues/46-53` files — is itself uncommitted, left for the user to review like every
other map/ticket edit this repo's convention leaves uncommitted.)

## Out of scope

_(none identified yet)_

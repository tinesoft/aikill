# Research: Cline on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/16-agent-path-cline.md`

## Method & sourcing notes

Cline was **not installed** on this research machine, so nothing below is `[verified]` by direct
filesystem inspection — everything is `[docs]` or `[source]` (read directly from the
`cline/cline` GitHub repo via `gh api`/GitHub code search, current as of **2026-08-11**, repo
pushed same day). Primary sources used, no blog posts:

- `docs.cline.bot` (features/cline-rules, mcp/configuring-mcp-servers, core-workflows/checkpoints,
  core-workflows/task-management).
- `cline/cline` GitHub repo source — this is the strongest source here because the repo recently
  (as of this research) **restructured into a monorepo** (`apps/vscode`, `apps/cli`,
  `apps/cline-hub`, `sdk/packages/*`) reflecting that Cline shipped a standalone CLI + SDK
  ("ClineCore") alongside the original VS Code extension. Key files read in full:
  - `apps/vscode/src/core/storage/disk.ts` — `GlobalFileNames` constants + all path-builder
    functions for the **VS Code extension** (the ticket's primary subject).
  - `apps/vscode/src/core/storage/documents-path.ts` — cross-platform "Documents" folder resolver.
  - `apps/vscode/src/hosts/host-provider.ts` + `apps/vscode/src/standalone/vscode-context.ts` —
    shows `globalStorageFsPath` is injected per-host: the real VS Code extension host gets it from
    VS Code itself (standard `globalStorage/<publisher>.<name>/` convention); a second
    "standalone"/`cline-core` host (used by non-VS Code integrations, e.g. JetBrains) fakes it at
    `~/.cline/data`.
  - `apps/vscode/src/utils/storage.ts` — confirms `tasks/` and `checkpoints/` both live directly
    under `globalStorageFsPath`.
  - `sdk/packages/shared/src/storage/paths.ts` + `chat-workspace-paths.ts` — canonical path
    resolvers for the **new standalone CLI/SDK** (`~/.cline/...`), entirely separate from the VS
    Code extension's storage.
  - `sdk/packages/core/src/services/storage/provider-settings-manager.ts`,
    `sqlite-session-store.ts`, `file-session-service.ts` — CLI credential/session storage.
  - `apps/vscode/src/shared/HistoryItem.ts`, `.../ContextTrackerTypes.ts` — orphan-detection
    fields.
  - `apps/vscode/package.json` — confirms extension id is still `saoudrizwan.claude-dev`
    (publisher `saoudrizwan`, package name `claude-dev`, display name "Cline" — the
    "formerly Claude Dev" rename never touched the on-disk identifier).

**Important scope note for aikill**: Cline is now *two products* on disk, not one:

1. **The VS Code extension** (`saoudrizwan.claude-dev`) — the subject of this ticket, uses VS
   Code's standard `globalStorage`/`workspaceStorage` convention.
2. **A standalone CLI + SDK** (`@cline/cli`, package `cline`, published separately, plus an
   optional `cline-hub` background daemon) that a user can install independently of any editor,
   with its own `~/.cline/` directory tree that has **no relationship** to VS Code's storage at
   all. A machine can have either, both, or neither. This is analogous to how Gemini/Claude Code
   have both an IDE extension and a CLI with separate storage — worth a second, smaller table.

## Path table — VS Code extension (primary)

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes,
logs), **Review** (session/conversation history the user may want to keep), **Keep** (live
config, credentials, anything matching a keep-list; never delete without `--force`).

Extension id: `saoudrizwan.claude-dev` (all platforms, all editors in the VS Code family —
VS Code, VS Code Insiders, Cursor*, Windsurf*, VSCodium — swap the app-data folder name
accordingly; *Cursor/Windsurf ship their own AI features and Cline is an optional extra there,
still filed under the same extension id).

| OS | Purpose | Path | Verdict | Confidence |
|---|---|---|---|---|
| macOS | Global storage root | `~/Library/Application Support/Code/User/globalStorage/saoudrizwan.claude-dev/` | mixed (see subpaths) | [docs+source; standard VS Code convention, not Cline-specific] |
| Linux | Global storage root | `~/.config/Code/User/globalStorage/saoudrizwan.claude-dev/` | mixed | [docs+source] |
| Windows | Global storage root | `%APPDATA%\Code\User\globalStorage\saoudrizwan.claude-dev\` | mixed | [docs+source; confirmed by `cline/cline#3983` "Confusing configuration file locations on Windows"] |
| all | **Task/session transcripts** — one dir per task, `taskId` is an epoch-ms timestamp string | `.../saoudrizwan.claude-dev/tasks/<taskId>/` containing `api_conversation_history.json` (raw Anthropic-format API messages), `ui_messages.json` (the actual chat transcript shown in the UI — "clineMessages"), `context_history.json` (context-window edit/truncation log), `task_metadata.json` (see Orphan detection), `settings.json` (per-task setting overrides) | **Review** | [source: `GlobalFileNames` in `disk.ts`, `ensureTaskDirectoryExists`] |
| all | **Checkpoints** — shadow git repo(s) used for the "Restore Checkpoint" / diff feature, kept separate from the user's real repo | `.../saoudrizwan.claude-dev/checkpoints/<workspace-id>.git` (per-workspace shadow repo; hidden `.git` dir) | **Safe** — regenerates automatically on next task in that workspace, but can be the single largest item on disk for active users (this is a full shadow git history of every file edit) | [source: `apps/vscode/src/utils/storage.ts` `getTotalTasksSize()`, confirmed by community docs for the Windows path] |
| all | Settings dir | `.../saoudrizwan.claude-dev/settings/` containing `cline_mcp_settings.json` (MCP server config, may embed API keys/env for MCP servers) | **Keep** | [source: `ensureSettingsDirectoryExists`, `getMcpSettingsFilePath`, `GlobalFileNames.mcpSettings`] |
| all | Cache dir | `.../saoudrizwan.claude-dev/cache/` containing `remote_config_<orgId>.json` (org-level remote policy cache, only present for Cline-account/enterprise users) | **Safe** | [source: `ensureCacheDirectoryExists`, `readRemoteConfigFromCache`] |
| all | VS Code's shared extension-state DB (globalState: `taskHistory` array, onboarding flags, etc. — not a separate Cline file, lives in VS Code's own db keyed by extension id) | `.../User/globalStorage/state.vscdb` (+ `.backup`) | **Keep** — shared across *all* extensions in that VS Code profile; aikill must not touch this file, only note it exists | [docs: standard VS Code architecture, not Cline-specific; consistent with Windsurf/Cursor tickets] |
| all | Per-workspace UI/session state (VS Code standard convention) | `.../User/workspaceStorage/<hash>/` — extension-scoped subfolder would be `.../workspaceStorage/<hash>/saoudrizwan.claude-dev/` if Cline writes anything there | **Review/orphan-candidate** if present | [docs+inferred — VS Code always creates the per-workspace `state.vscdb`/`workspace.json` pair; no evidence found in the source that Cline writes *additional* files into its own `workspaceStorage/<hash>/saoudrizwan.claude-dev/` subfolder specifically — all task/session data appears to live in globalStorage keyed by task id, not per-workspace. Treat this subpath as low-value/likely-empty for Cline until verified on a live install] |
| macOS | Global rules (user-authored, cross-project) | `~/Documents/Cline/Rules/` | **Keep** | [docs: `docs.cline.bot/features/cline-rules`; source: `ensureRulesDirectoryExists()` in `disk.ts`] |
| macOS | Global workflows | `~/Documents/Cline/Workflows/` | **Keep** | [source: `ensureWorkflowsDirectoryExists()`] |
| macOS | Global MCP server scaffold dir (docs for user-created local MCP servers, not the settings file) | `~/Documents/Cline/MCP/` | **Keep** (may contain user-authored server code) | [source: `ensureMcpServersDirectoryExists()`] |
| macOS | Global hooks | `~/Documents/Cline/Hooks/` | **Keep** | [source: `ensureHooksDirectoryExists()`] |
| Windows | Same four dirs | `%USERPROFILE%\Documents\Cline\{Rules,Workflows,MCP,Hooks}` | **Keep** | [source: `getDocumentsPath()` resolves via PowerShell `SpecialFolder.MyDocuments`] |
| Linux/WSL | Same four dirs | `~/Documents/Cline/{Rules,Workflows,MCP,Hooks}` (or wherever `xdg-user-dir DOCUMENTS` resolves to; falls back to `$HOME/Documents` if `xdg-user-dir` is absent) | **Keep** | [source: `getDocumentsPath()` execs `xdg-user-dir DOCUMENTS`, matches docs' "or `~/Cline/Rules`" caveat for machines without an XDG Documents dir] |
| all | Global skills dir (newer, "opinionated" location, distinct from the legacy `~/Documents/Cline` tree) | `~/.cline/skills/` | **Keep** | [source: `getClineSkillsDirectoryPath()`; comment in source: "intended to eventually replace `~/Documents/Cline` as the global config location"] |
| all | Global agent skills (shared convention with other agent tools) | `~/.agents/skills/`, `~/.agents/AGENTS.md` | **Keep** | [source: `getAgentSkillsDirectoryPath`, `LEGACY_AGENT_SKILLS_CONFIG_DIR`] |

## Project-local (VS Code extension)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Rules (current format — a directory of `.md`/`.txt` files, optionally numeric-prefixed for ordering, YAML frontmatter for glob-scoped rules) | `<repo>/.clinerules/` | **Keep** | [docs: `docs.cline.bot/features/cline-rules`] |
| Rules (legacy — single file, still read as a fallback per source's `DEPRECATED_CONFIG_DIR`) | `<repo>/.clinerules` (file, not dir) | **Keep** | [source: `sdk/packages/shared/src/storage/paths.ts`] |
| Workflows | `<repo>/.clinerules/workflows/` | **Keep** | [source: `GlobalFileNames.workflows`] |
| Hooks | `<repo>/.clinerules/hooks/` | **Keep** | [source: `GlobalFileNames.hooksDir`, `getWorkspaceHooksDirs()`] |
| Skills (three accepted locations, checked in order) | `<repo>/.clinerules/skills/`, `<repo>/.cline/skills/`, `<repo>/.agents/skills/` | **Keep** | [source: `GlobalFileNames.clineruleSkillsDir/clineSkillsDir/agentsSkillsDir`, `getWorkspaceSkillDirectories()`] |
| Cross-tool compatibility rule files Cline *reads but does not create* — never treat as Cline output | `<repo>/.claude/skills/`, `<repo>/.cursor/rules/`, `<repo>/.cursorrules`, `<repo>/.windsurfrules`, `<repo>/AGENTS.md` | **n/a — not aikill's to touch under a "Cline" heading** (each belongs to its own agent's ticket) | [source: same `GlobalFileNames` block; Cline imports these for compatibility] |
| MCP servers, project-local (newer `.cline/` scaffold, mirrors global structure) | `<repo>/.cline/plugins/`, plugin manifests | **Keep** | [source: `resolvePluginConfigSearchPaths`] |

No project-local cache, log, or session-transcript directory exists for the VS Code extension —
every task's data (including the ones started from that project) lives keyed by `taskId` in the
**global** `tasks/` directory, not nested under the repo. This matches the pattern seen in the
Continue and Windsurf tickets.

## Path table — standalone Cline CLI / SDK (secondary, newer surface)

This is a **separate on-disk footprint** from the VS Code extension above; a machine may have
either, both, or neither. Root dir is `~/.cline` on all three OSes (uses `HOMEDRIVE`+`HOMEPATH`/
`USERPROFILE` fallback chain on Windows, so still `%USERPROFILE%\.cline`), overridable via
`CLINE_DIR` env var or the CLI's `--config <dir>` flag.

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Root config/data dir | `~/.cline/` (`CLINE_DIR` env override) | mixed | [source: `resolveClineDir()`] |
| Runtime data root | `~/.cline/data/` (`CLINE_DATA_DIR` override) | mixed | [source: `resolveClineDataDir()`] |
| **Provider credentials** — API keys/tokens, file permissions forced to `0600` | `~/.cline/data/settings/providers.json` | **Keep** — plaintext secrets file, treat like a `.env`; never suggest deleting even under `--force` without an explicit "delete credentials" confirmation | [source: `resolveProviderSettingsPath()`, `provider-settings-manager.ts` — `chmodSync(filePath, 0o600)`] |
| Global settings | `~/.cline/data/settings/global-settings.json` | **Keep** | [source: `resolveGlobalSettingsPath()`] |
| MCP settings (CLI) | `~/.cline/data/settings/cline_mcp_settings.json` per current source — **note: `docs.cline.bot`'s MCP page states `~/.cline/mcp.json` instead**, which does not match the source; this looks like doc drift after the monorepo/path refactor, source code is more current | **Keep** | [source vs docs conflict — flagged, do not treat either as fully certain without a live install] |
| **Session/task transcripts (CLI)** | `~/.cline/data/sessions/` — two persistence backends coexist in source: a file backend (`sessions.index.json` + one `<session-id>.json` per session + `subagent-spawn-queue.json`) and a SQLite backend (`sessions.db`, path via `resolveDbDataDir()` = `~/.cline/data/db/sessions.db`). An internal reference doc (`.agents/skills/cline-sdk/references/clinecore/REFERENCE.md`) describes the on-disk shape as `~/.cline/data/sessions/{sessions.db, [session-id].json}` — i.e. it may describe an earlier/simplified layout than the current split `sessions/` vs `db/` dirs in source. Treat `~/.cline/data/{sessions,db}/` together as the CLI's session-storage area | **Review** | [source: `sdk/packages/shared/src/storage/paths.ts`, `file-session-service.ts`, `sqlite-session-store.ts`; docs: internal `REFERENCE.md`, slightly inconsistent with source] |
| Connector (Slack/Linear/gchat integration) settings + per-connector logs | `~/.cline/data/connectors/settings.json`, `~/.cline/data/logs/connectors/<channel>/<instanceKey>.log` | **Keep** (settings, may hold tokens) / **Safe** (logs) | [source: `resolveConnectorSettingsPath`, `resolveConnectorLogPath`] |
| Cron/scheduled-agent specs + run reports | `~/.cline/cron/*.md`, `*.cron.md`, `cron/events/*.event.md`, `cron/reports/` | **Keep** (specs, user-authored) / **Safe** (reports) | [source: `resolveGlobalCronSpecsDir`, `resolveCronReportsDir`] |
| General logs | `~/.cline/data/logs/` | **Safe** | [source: `ensureHookLogDir()`] |
| Shared "chat without a project" scratch workspace | `~/.cline/data/workspaces/chat/` | **Safe** (or **Review** if it contains meaningful unsaved work — it's a real working directory, not just a cache) | [source: `chat-workspace-paths.ts`, `resolveChatWorkspacePath()` — deliberately placed outside `os.tmpdir()` specifically so OS temp-reapers and, by extension, careless cleanup tools don't nuke it] |
| Installed plugins | `~/.cline/plugins/_installed/<id>/package/...` | **Keep** (unless clearly orphaned by an uninstalled plugin — no signal found for this) | [source: `resolvePluginConfigSearchPaths`, `getPluginDisplayName`] |
| Global rules/skills/workflows/agents (CLI's own copies, same names as VS Code's `~/.cline/...` but this is the CLI's actual primary location, not the "eventually replace" migration target) | `~/.cline/{agents,rules,skills,workflows}/` | **Keep** | [source: `resolveAgentsConfigDirPath`, etc.] |
| Legacy Documents-based dirs (CLI also honors these as fallback search paths) | `~/Documents/Cline/{Rules,Workflows,Hooks,Plugins}` | **Keep** | [source: `resolveDocumentsExtensionPath`, shared with VS Code extension] |

Project-local for the CLI: `<repo>/.clinerules` (legacy) or `<repo>/.cline/{rules,skills,workflows,plugins,agents}/`
or `<repo>/AGENTS.md` — same discovery list as the VS Code extension's `resolveRulesConfigSearchPaths`
etc. in `paths.ts`. No CLI-specific project-local cache directory was found beyond these config
dirs — task/session state stays in the global `~/.cline/data/` tree, keyed by session id, workspace
association tracked via a `cwd`/`workspaceRoot` column in the session record (see Orphan detection).

## Safe / Review / Keep — summary

| Item | Verdict | Why |
|---|---|---|
| `globalStorage/saoudrizwan.claude-dev/tasks/<id>/` | **Review** | Full conversation transcripts; user may want to keep, but each one is independently identifiable and stale ones are safe to prune once the parent workspace is gone (see Orphan detection) |
| `globalStorage/saoudrizwan.claude-dev/checkpoints/<workspace-id>.git` | **Safe** | Regenerating shadow-git history; can be large; safe to delete, will be recreated next task in that workspace |
| `globalStorage/saoudrizwan.claude-dev/cache/` | **Safe** | Explicit cache dir |
| `globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json` | **Keep** | Live config, may embed secrets |
| `~/Documents/Cline/{Rules,Workflows,MCP,Hooks}` | **Keep** | User-authored, cross-project |
| `~/.cline/{rules,skills,workflows,agents,plugins}` (CLI) | **Keep** | User-authored/installed |
| `~/.cline/data/settings/providers.json` | **Keep, sensitive** | Plaintext API keys, chmod 0600 |
| `~/.cline/data/sessions/`, `~/.cline/data/db/sessions.db` | **Review** | CLI session transcripts |
| `~/.cline/data/logs/`, `logs/connectors/**` | **Safe** | Regenerated logs |
| `~/.cline/data/workspaces/chat/` | **Review** | Real scratch working directory, not pure cache |
| `<repo>/.clinerules/`, `<repo>/.cline/*` | **Keep (unless repo orphaned)** | User-authored project config |

## Orphan-detection signal

Good — better than several other extensions, via **two independent fields**, both source-confirmed
(neither is documented in the public docs site, both are code-derived):

1. **`HistoryItem.cwdOnTaskInitialization`** (`apps/vscode/src/shared/HistoryItem.ts`) — every entry
   in the extension's `taskHistory` array (VS Code `globalState`, persisted in the shared
   `globalStorage/state.vscdb`, key `taskHistory`) carries the absolute working directory the task
   was started in. Reading `state.vscdb` (a plain SQLite file) and pulling this key gives aikill a
   `taskId → project path` map without opening any task's transcript files. If the path no longer
   exists on disk, that task's entire `tasks/<taskId>/` directory (transcripts + metadata) is
   orphaned. **Caveat**: this requires parsing VS Code's shared `state.vscdb`, which holds every
   other extension's state too — read-only, and be careful to only ever read the `taskHistory`
   key under the `saoudrizwan.claude-dev` scope, never write to this file.
2. **`task_metadata.json`'s `files_in_context[].path`** (`ContextTrackerTypes.ts`) — a secondary,
   weaker signal: absolute paths of every file Cline read or edited during the task. If none of
   these paths (or their containing directories) exist anymore, that's corroborating evidence the
   task's project is gone, usable as a fallback when `cwdOnTaskInitialization` is missing (e.g.
   very old tasks predating that field) or when `state.vscdb` parsing isn't available.
3. **Checkpoints directory naming** (`checkpoints/<workspace-id>.git`) — the `<workspace-id>` is
   almost certainly the same VS Code workspace-folder hash used for `workspaceStorage/<hash>/`
   (not independently confirmed from source read in this pass — the shadow-repo creation code
   itself wasn't fetched, only its size-accounting caller). If it does reuse that hash, it inherits
   the same reliable `workspace.json`-based orphan check documented for Windsurf/Cursor/Continue
   (decode the VS Code workspace hash → `workspace.json` → `folder` URI → `stat()`). Treat this as
   **[inferred, unconfirmed]** rather than verified.
4. **Project-local `<repo>/.clinerules/`, `<repo>/.cline/*`** — trivially orphan-detectable the
   normal way: if the containing repo is gone, so is the folder (only reachable by walking existing
   directories); the interesting case is a repo directory that still exists but had its `.git`
   removed — check for `.git` presence as the "still a live repo" signal, consistent with the other
   agent-path tickets.
5. **CLI session records** — `SessionRecord` (from `sqlite-session-store.ts`'s `create()` insert
   columns) has both `cwd` and `workspace_root` columns directly in `sessions.db`, and the same
   fields presumably exist in the file-backed `sessions.index.json`. This is a clean,
   directly-queryable orphan signal for the CLI's session store — strictly better than the VS Code
   extension's `state.vscdb`-nested version. **[source]**, not independently re-verified against a
   live `sessions.db` schema dump.

Docs are silent on all of the above — this entire section is code-derived from the current `main`
branch, not from `docs.cline.bot`.

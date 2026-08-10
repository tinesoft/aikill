# GitHub Copilot — on-disk config, cache, logs & session state

Research for `.scratch/aikill/issues/03-agent-path-copilot.md`.

## Which surfaces actually leave meaningful on-disk state

GitHub Copilot is not one artifact, it's four separate on-disk footprints, three of which are worth
scanning:

| Surface | On-disk footprint? | Scope this ticket |
|---|---|---|
| **VS Code / VS Code Insiders extension** (`github.copilot-chat` + `github.copilot`) | Yes — large (tens of MB), grows unbounded (chat sessions, embeddings caches) | **In scope** |
| **Copilot CLI** (`@github/copilot` npm package, the `copilot` binary — GitHub's agentic terminal coding tool) | Yes — `~/.copilot` (config+sessions, ~10 MB) **and** a separate multi-hundred-MB versioned binary/package cache | **In scope** |
| **JetBrains plugin + other LSP-based editors** (Neovim, Vim, Zed, Xcode — anything using `copilot-language-server`/`copilot.vim`) sharing `~/.config/github-copilot` | Yes — small (under 1 MB typically) but holds a live OAuth token and per-IDE chat session data | **In scope** |
| **`gh copilot` (the old `gh-copilot` GitHub CLI extension: `gh copilot suggest` / `explain`)** | Effectively no persistent footprint of its own — thin wrapper over the Copilot API, only writes shell alias lines into the user's own shell rc file. **Deprecated Oct 25, 2025** in favor of the standalone Copilot CLI. | **Out of scope** — nothing to scan |

This supersedes the ticket's framing slightly: the ticket named "the `gh copilot` CLI extension," but as of
2026 GitHub has replaced it with a standalone, much heavier **GitHub Copilot CLI** (`@github/copilot` npm
package, binary `copilot`, repo [github/copilot-cli](https://github.com/github/copilot-cli)) that behaves like
an agentic coding tool (Claude Code / Codex CLI-shaped: sessions, checkpoints, plans, MCP servers, permissions).
That's the CLI surface aikill should target — the old `gh-copilot` extension leaves nothing worth a scanner
entry.

`copilot-language-server` (npm: `@github/copilot-language-server`, repo
[github/copilot-language-server-release](https://github.com/github/copilot-language-server-release)) is not a
fourth on-disk surface — it's the shared backend other editors' extensions launch over stdio/LSP. It has no
independent cache of its own; whatever state exists is written by/for the host editor integration:
`~/.config/github-copilot` for JetBrains and most other LSP-based editors (Neovim, Vim, Zed, Xcode), or
`globalStorage`/`workspaceStorage` when the host is VS Code (VS Code's Copilot Chat extension bundles its own
copy of the language server rather than driving the shared one).

**Primary sources used**: [Copilot CLI configuration directory reference](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference)
(docs.github.com), [Configuring Copilot CLI](https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/configure-copilot-cli),
[github/gh-copilot](https://github.com/github/gh-copilot) (deprecation notice), plus **direct inspection of a
real, populated installation** on this machine (VS Code + VS Code Insiders with `github.copilot-chat`, the
`copilot` CLI binary at v1.0.64, and the JetBrains plugin) — file trees, `sqlite3 .schema`, and JSON contents
were read directly as primary evidence where docs were silent (see per-row citations below; rows without a
docs.github.com citation are sourced from this on-machine inspection, done 2026-08-11).

---

## Path table

| OS | Surface | Purpose | Path | Verdict |
|---|---|---|---|---|
| macOS | Copilot CLI | Config, agents, hooks, MCP/LSP config, custom instructions | `~/.copilot/settings.json`, `mcp-config.json`, `lsp-config.json`, `copilot-instructions.md`, `instructions/`, `agents/`, `skills/`, `hooks/`, `extensions/` | **Keep** — user-authored personalization |
| Linux | Copilot CLI | same, `$COPILOT_HOME` overrides default | `~/.copilot/...` (or `$COPILOT_HOME`) | **Keep** |
| Windows | Copilot CLI | same | `%USERPROFILE%\.copilot\...` | **Keep** |
| all | Copilot CLI | Internal app state: auth, installed plugins, trusted-folder list | `~/.copilot/config.json` | **Keep** — re-auth required if deleted |
| all | Copilot CLI | Saved per-directory tool/permission approvals, keyed by absolute path | `~/.copilot/permissions-config.json` | **Review** — safe to reset (prompts reappear) but is the orphan-detection signal (see below) |
| all | Copilot CLI | Session transcripts/checkpoints, one dir per session UUID | `~/.copilot/session-state/<uuid>/{workspace.yaml,events.jsonl,plan.md,checkpoints/,rewind-snapshots/,files/,session.db}` | **Review** — conversation history; `workspace.yaml` carries `cwd`/`git_root`/`branch` (orphan signal, see below) |
| all | Copilot CLI | Cross-session index/checkpoint DB | `~/.copilot/session-store.db` | **Safe** — regenerable via `/chronicle reindex` |
| all | Copilot CLI | Command reverse-search history | `~/.copilot/command-history-state/` | **Review** — minor convenience data |
| all | Copilot CLI | Session process logs, `process-{ts}-{pid}.log` | `~/.copilot/logs/` | **Safe** — recreated every session |
| all | Copilot CLI | IDE-integration lock files | `~/.copilot/ide/` | **Safe** |
| all | Copilot CLI | MCP OAuth tokens (fallback when no OS keychain) | `~/.copilot/mcp-oauth-config/`, `~/.copilot/mcp-secrets/` | **Keep** — live credentials |
| all | Copilot CLI | Installed plugins + their persistent data | `~/.copilot/installed-plugins/`, `~/.copilot/plugin-data/` | **Review** (metadata is regenerable; plugin data may not be) |
| macOS | Copilot CLI | **Binary/package cache** — versioned, per-platform, extracted CLI runtime (tree-sitter WASM grammars, ripgrep, voice models, etc.); observed **121–166 MB per version**, multiple versions accumulate | `~/Library/Caches/copilot/pkg/<platform>/<version>/` | **Safe** — pure download cache, biggest reclaim target on this surface; old versions especially |
| Linux | Copilot CLI | same | `$XDG_CACHE_HOME/copilot` (typically `~/.cache/copilot`) | **Safe** |
| Windows | Copilot CLI | same | `%LOCALAPPDATA%\copilot` | **Safe** |
| all | Copilot CLI | Cache dir override | `$COPILOT_CACHE_HOME` env var, if set | n/a |
| repo | Copilot CLI | Repo-level settings (checked into git, not scanner state) | `.github/copilot/settings.json`, `.github/copilot/settings.local.json` | **Keep** — user/team content, usually version-controlled |
| macOS | VS Code / Insiders extension (`github.copilot-chat`) | Chat/agent state, embeddings caches, bundled CLI shim | `~/Library/Application Support/Code/User/globalStorage/github.copilot-chat/` (Insiders: `Code - Insiders`) | mixed, see below |
| Linux | same | same | `~/.config/Code/User/globalStorage/github.copilot-chat/` | mixed |
| Windows | same | same | `%APPDATA%\Code\User\globalStorage\github.copilot-chat\` | mixed |
| all | VS Code ext | Chat session DB — `sessions`(id, cwd, repository, branch, summary…), `turns`, `checkpoints`, `session_files`, `session_refs`, plus FTS `search_index*` tables | `.../github.copilot-chat/session-store.db` (+`-wal`/`-shm`) | **Review** — conversation history; `sessions.cwd`/`sessions.repository` is an orphan-detection signal |
| all | VS Code ext | Embeddings/semantic caches (workspace search index, command/setting embeddings, tool-search cache) | `.../commandEmbeddings.json`, `settingEmbeddings.json`, `toolEmbeddingsCache.bin` | **Safe** — pure regenerable cache |
| all | VS Code ext | Bundled Copilot CLI shim invoked from chat's terminal integration | `.../copilotCli/{copilot,copilotCLIShim.js,copilotCLIShim.ps1}` | **Safe** — reinstalled/updated by the extension |
| all | VS Code ext | Built-in agent definitions (Ask/Plan/Explore) | `.../ask-agent/Ask.agent.md`, `.../plan-agent/Plan.agent.md`, `.../explore-agent/Explore.agent.md` | **Safe** — shipped with the extension, not user data |
| all | VS Code ext | Debug-command helper scripts | `.../debugCommand/{copilot-debug,copilotDebugCommand.js}` | **Safe** |
| all | VS Code ext | Misc API/context caches, log-context recordings | `.../api.json`, `.../logContextRecordings/state.json` | **Safe** |
| all | VS Code ext | Legacy CLI session snapshot (pre-migration file) | `.../copilot.cli.oldGlobalSessions.json` | **Safe** — legacy/dead once migrated |
| all | VS Code core (not Copilot-specific, but where per-project Copilot Chat state lives) | Per-workspace chat sessions, one dir per workspace-folder-URI hash | `.../User/workspaceStorage/<hash>/chatSessions/` (+ a `state.vscdb` for the workspace's general extension KV state) | **Review** — conversation history, project-scoped |
| all | VS Code core | Hash → original folder link | `.../User/workspaceStorage/<hash>/workspace.json` — contains `"folder":"file:///…"` pointing at the original project path | **orphan-detection signal**, see below |
| macOS/Linux | JetBrains plugin + other LSP-editor integrations (shared home for anything driving `copilot-language-server` outside VS Code: JetBrains, Neovim, Vim, Zed, Xcode) | Auth (**live OAuth token**), plugin version, per-IDE chat/edit sessions, MCP config, global instructions | `~/.config/github-copilot/` | mixed, see below |
| Windows | same | same | `%LOCALAPPDATA%\github-copilot\` | mixed |
| all | JetBrains/LSP home | Live GitHub OAuth token, keyed by app+host | `~/.config/github-copilot/apps.json` | **Keep — never delete without explicit user confirmation; contains an active credential** |
| all | JetBrains/LSP home | Installed plugin version pin, e.g. `{"copilot-intellij":"1.5.62-243"}` | `~/.config/github-copilot/versions.json` | **Safe** — metadata, regenerated on next launch |
| all | JetBrains/LSP home | Global custom instructions (user-authored) | `~/.config/github-copilot/intellij/global-copilot-instructions.md`, `global-git-commit-instructions.md` | **Keep** — user content |
| all | JetBrains/LSP home | MCP server config (JetBrains) | `~/.config/github-copilot/intellij/mcp.json` | **Keep** — may hold server args/URLs the user configured |
| all | JetBrains/LSP home | Per-IDE chat/agent/edit session dirs, one subfolder per product code (e.g. `iu` = IntelliJ IDEA Ultimate) | `~/.config/github-copilot/<product-code>/{chat-sessions,chat-agent-sessions,chat-edit-sessions}/` | **Review** — conversation history |
| all | JetBrains/LSP home | Sampling/telemetry config | `~/.config/github-copilot/intellij/sampling.json` | **Safe** |
| macOS | Copilot for JetBrains (older/alt path seen in the wild) | Legacy IntelliJ Copilot DB | `~/.config/github-copilot/copilot-intellij.db` | **Safe/Review** — appears to be a legacy artifact; treat as Review pending confirmation it's unused |
| macOS | Any Copilot surface (CLI + JetBrains + editors sharing the "project context" indexer) | Per-project embeddings/context cache, one dir per project keyed by `<repo-basename>.<hash>`, one JSON file per source file indexed | `~/.cache/github-copilot/project-context/<basename>.<hash8>/` | **Safe** — pure regenerable index cache; **the directory name is `basename + truncated hash`, not a path**, so it cannot be resolved back to an absolute project path without a lookup table docs don't document — see orphan-detection notes |
| Linux | same | same, XDG convention | `$XDG_CACHE_HOME/github-copilot/project-context/` (docs silent on exact Linux path; inferred from XDG + observed macOS layout) | **Safe** |
| Windows | same | same | not directly observed; docs silent — likely `%LOCALAPPDATA%\github-copilot\project-context\` by analogy with `versions.json`'s location | **Safe** (unverified path) |

Notes on rows marked "docs silent" / "unverified": GitHub's official docs cover the **Copilot CLI** directory
in detail (the `cli-config-dir-reference` page) but say nothing about the JetBrains/`~/.config/github-copilot`
layout, the VS Code extension's `globalStorage` contents, or the `project-context` cache — those rows come
entirely from directly inspecting a real installation, not from official documentation. Where a Windows/Linux
path for those is asserted, it's inferred from OS convention (XDG on Linux, `%LOCALAPPDATA%` on Windows,
matching the one confirmed Windows path GitHub does document — `AppData\Local\github-copilot`) rather than
independently confirmed, and is flagged as such.

---

## Project-local state

Unlike Claude Code or Codex, Copilot does **not** drop a cache/session folder inside the repo itself. The only
project-local files are user-authored and git-tracked, so they're out of scope for a leftover-scanner in the
first place (same treatment aikill should give `CLAUDE.md`/`AGENTS.md`):

- `.github/copilot-instructions.md` — repo custom instructions.
- `.github/instructions/*.instructions.md` — scoped custom instructions.
- `.github/copilot/settings.json`, `.github/copilot/settings.local.json` — repo/local CLI settings (precedence
  order documented on the "Configuring GitHub Copilot CLI" page: built-in defaults → MDM → user `settings.json`
  → repo `settings.json` → repo `settings.local.json` → env vars → flags).

All genuinely orphanable Copilot **state** (sessions, embeddings, permissions) lives in global per-user
directories and merely *references* a project path — it is not physically inside the project. This matters for
aikill's scanner architecture: a filesystem walk rooted at a project directory will find nothing for Copilot:
the scanner has to walk the global directories above and cross-reference the path fields inside them.

---

## Orphan-detection signal

Three independent, directly-observed signals let aikill tell whether a piece of global Copilot state's project
still exists:

1. **Copilot CLI session state** — `~/.copilot/session-state/<uuid>/workspace.yaml` is plain YAML with:
   ```yaml
   id: <uuid>
   cwd: /absolute/path/to/project
   git_root: /absolute/path/to/project
   branch: main
   summary: ...
   created_at: ...
   updated_at: ...
   ```
   `git_root` (or `cwd` if `git_root` is absent, e.g. non-git dirs) is checked directly against the filesystem
   — if it doesn't exist, the session is orphaned. This is the cleanest signal of any surface researched so
   far: no hashing, no DB query needed, just a YAML field.

2. **Copilot CLI permissions** — `~/.copilot/permissions-config.json` has a top-level `locations` object keyed
   by absolute project path (e.g. `"/Users/tine/Documents/ai/spec-kit": {"tool_approvals": [...]}`). Same
   check: key not on disk ⇒ orphaned entry (prune the key, not a file/dir deletion).

3. **VS Code Copilot Chat session DB** — `github.copilot-chat/session-store.db` (SQLite) has a `sessions` table
   with `cwd` and `repository` columns directly queryable (`sqlite3 session-store.db "SELECT id, cwd FROM
   sessions"`), confirmed via `.schema` on this machine. Same orphan check as above, one query instead of a
   file field.

4. **VS Code workspaceStorage** (general VS Code mechanism, not Copilot-specific, but the only way to reach
   per-workspace `chatSessions/`) — each `workspaceStorage/<hash>/workspace.json` contains
   `"folder":"file:///…"`, the original workspace folder URI. Decode and check for existence. Per
   [microsoft/vscode#305818](https://github.com/microsoft/vscode/issues/305818), VS Code itself has **no
   built-in orphan detection or cleanup** for this — it silently accumulates one hash-dir per
   moved/renamed/deleted workspace, which is exactly the gap aikill can fill.

**No signal found** for the `~/.cache/github-copilot/project-context/<basename>.<hash8>/` cache — the directory
name embeds only the repo's basename plus a truncated hash, not a resolvable path, and no docs or on-disk
index maps that hash back to an absolute path. Treat entries here as **safe-to-delete by staleness (mtime)
alone**, not by orphan-matching — recomputing the hash from every candidate repo path to find a match is
possible in principle (hash likely derived from the repo root path) but unconfirmed and not worth building on
an undocumented internal format.

---

## Summary of verdicts by directory (roll-up)

| Directory | Risk |
|---|---|
| `~/.copilot/{settings,mcp-config,lsp-config,copilot-instructions,instructions/,agents/,skills/,hooks/,extensions/}` | Keep |
| `~/.copilot/config.json`, `mcp-oauth-config/`, `mcp-secrets/` | Keep (credentials) |
| `~/.copilot/session-state/`, `command-history-state/`, `permissions-config.json` | Review |
| `~/.copilot/session-store.db`, `logs/`, `ide/`, `installed-plugins/` | Safe |
| `~/Library/Caches/copilot/` (`~/.cache/copilot`, `%LOCALAPPDATA%\copilot`) | Safe — largest reclaim target |
| `.../github.copilot-chat/session-store.db` | Review |
| `.../github.copilot-chat/{*Embeddings*,toolEmbeddingsCache.bin,copilotCli/,*-agent/,debugCommand/,api.json,logContextRecordings/,copilot.cli.oldGlobalSessions.json}` | Safe |
| `.../workspaceStorage/<hash>/chatSessions/` | Review |
| `.../workspaceStorage/<hash>/workspace.json` | Keep (it's the orphan-detection key, not bulk — trivial size, don't offer for deletion even though technically "cache") |
| `~/.config/github-copilot/apps.json` (`%LOCALAPPDATA%\github-copilot\apps.json`) | Keep (credentials) |
| `~/.config/github-copilot/{versions.json,intellij/sampling.json,*/chat-sessions,*/chat-agent-sessions,*/chat-edit-sessions}` | Safe/Review (sessions=Review, metadata=Safe) |
| `~/.config/github-copilot/intellij/{global-copilot-instructions.md,mcp.json}` | Keep |
| `~/.cache/github-copilot/project-context/` | Safe |
| `.github/copilot-instructions.md`, `.github/copilot/settings*.json` | Keep (project-local, git-tracked, out of scanner scope) |

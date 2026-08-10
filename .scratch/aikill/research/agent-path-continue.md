# Continue (continue.dev) — on-disk paths

Status note (relevant context, not a path): as of this research, `continuedev/continue`'s README
states *"The `continuedev/continue` repository is no longer actively maintained and is read-only for
all users"*, following a "Final 2.0.0 Release" of the CLI, VS Code extension and JetBrains plugin. The
GitHub API still reports `archived: false` and the docs site is live, so the paths below remain
accurate for any existing install — but expect more users to be *uninstalling* than adopting, which
raises the odds aikill finds this directory as pure leftover.

Primary sources used (no blog posts): `docs.continue.dev`, and the `continuedev/continue` GitHub repo
source at commit-level via `gh api`/GitHub code search — specifically `core/util/paths.ts` (the single
source of truth for every global path), `core/config/getWorkspaceContinueRuleDotFiles.ts`,
`core/config/loadLocalAssistants.ts`, `core/config/markdown/loadCodebaseRules.vitest.ts`,
`core/config/types.ts` (`SessionMetadata`), `extensions/cli/src/session.ts`, and
`docs/customize/deep-dives/rules.mdx`.

## Global directory: `~/.continue`

All three surfaces (VS Code extension, JetBrains plugin, CLI) share one Node "core" package and one
path-resolution module (`core/util/paths.ts`), so the global directory is identical across IDEs. Its
location is `os.homedir()/.continue`, overridable via the `CONTINUE_GLOBAL_DIR` env var:

- **macOS / Linux**: `~/.continue`
- **Windows**: `%USERPROFILE%\.continue`

Confirmed contents, each backed by a specific `get*Path()` function in `paths.ts` (functions create the
file/dir on first access if missing, so an empty `~/.continue` with just a couple of these is normal on
a fresh install):

| Subpath | Purpose | Created by |
|---|---|---|
| `config.yaml` | primary user config (models, rules, tools, MCP servers) | `getConfigYamlPath` |
| `config.json` | legacy config format, still read if `config.yaml` absent | `getConfigJsonPath` |
| `config.ts` + `package.json` + `tsconfig.json` + `types/core/index.d.ts` | scaffolding for programmatic config extension | `getConfigTsPath` |
| `out/config.js` | compiled output of `config.ts` (not auto-created) | `getConfigJsPath` |
| `.env` | user-supplied secrets (API keys), read but never written by Continue | `getContinueDotEnv` |
| `.continuerc.json` | CLI/global behavior flags (e.g. `disableIndexing`) | `getContinueRcPath` |
| `.continueignore` | global indexing-ignore patterns (like `.gitignore`) | `getGlobalContinueIgnorePath` |
| `sharedConfig.json` | UI preferences + boolean flags mirrored from config (font size, telemetry opt-in, autocomplete cache toggle, etc.) | `sharedConfig.ts` |
| `sessions/sessions.json` | index of all sessions: `{sessionId, title, dateCreated, workspaceDirectory}[]` | `getSessionsListPath` |
| `sessions/<sessionId>.json` | one file per chat/agent session, full transcript | `getSessionFilePath` |
| `index/globalContext.json` | misc persisted app state | `getGlobalContextFilePath` |
| `index/index.sqlite` | codebase index metadata | `getIndexSqlitePath` |
| `index/lancedb/` | vector embeddings DB for codebase search | `getLanceDbPath` |
| `index/autocompleteCache.sqlite` | tab-autocomplete cache | `getTabAutocompleteCacheSqlitePath` |
| `index/docs.sqlite` | indexed documentation sites (`@docs` context provider) | `getDocsSqlitePath` |
| `logs/core.log`, `logs/prompt.log` | application + prompt logs | `getLogsDirPath`/`getCoreLogsPath`/`getPromptLogsPath` |
| `dev_data/devdata.sqlite`, `dev_data/<schemaVersion>/<event>.jsonl` | local usage/telemetry event log (tokens generated, chat feedback, autocomplete, quick-edit) | `getDevDataPath`/`getDevDataFilePath` |
| `.utils/` (`.chromium-browser-snapshots`, `esbuild`, `repo_map.txt`) | downloaded binaries + scratch cache | `getContinueUtilsPath` |
| `.configs/<hostname>/config.json` \| `config.js` | cached remote/team config pulled from a config server URL | `getRemoteConfigsFolderPath`/`getPathToRemoteConfig` |
| `.diffs/` | scratch dir for diff/edit operations | `getDiffsDirectoryPath` |
| `.migrations/<id>` | empty marker files recording which one-time migrations already ran | `getMigrationsFolderPath` |
| `.local`, `.staging` | empty marker dotfiles indicating environment (dev/staging build) | `getLocalEnvironmentDotFilePath`/`getStagingEnvironmentDotFilePath` |
| `agents/`, `rules/`, `prompts/` | global named agent configs, global rule files, global custom `.prompt` files | `getGlobalFolderWithName` |

Docs (`docs.continue.dev`, "How to Understand Configuration" / config reference pages) describe the
directory only at the "single YAML file in your home directory" level of detail — the docs do **not**
enumerate `sessions/`, `index/`, `logs/`, `dev_data/`, etc. All of the above is sourced from the actual
path-resolution code, which is authoritative and current as of the repo's final release.

## Project-local state

Continue supports a per-workspace `.continue/` folder at the repo root, discovered via
`ide.getWorkspaceDirs()` + `joinPathsToUri(dir, ".continue", subDirName)`
(`core/config/loadLocalAssistants.ts`, `core/config/getWorkspaceContinueRuleDotFiles.ts`). Contents
mirror the global folder's block types:

| Path (relative to repo root) | Purpose |
|---|---|
| `.continue/config.yaml` | project-local config (merges with/overrides global) |
| `.continue/rules/*.md` (or `.yaml`) | project-specific rules, loaded in lexicographic order |
| `.continue/prompts/*.prompt` | project-specific slash-command prompts |
| `.continue/models/`, `.continue/context/`, `.continue/docs/`, `.continue/mcpServers/` | other project-local config "blocks" (same schema as global) |
| `.continue/agents/`, `.continue/assistants/`, `.continue/configs/` | project-local named agent/assistant configs |
| `.continuerules` (repo root, no `.continue/` prefix) | legacy single-file system-prompt override (`SYSTEM_PROMPT_DOT_FILE`) |
| `.continueignore` (repo root) | project-local indexing-ignore file, same semantics as the global one |
| `<anywhere>/rules.md` | **colocated rules** — a `rules.md` file next to source in *any* directory of the repo (e.g. `src/redux/rules.md`) is auto-picked-up as a scoped rule (`core/config/markdown/loadCodebaseRules.ts`). This is ordinary tracked source content, not agent-generated cache — aikill must never treat it as a target. |

There is no separate project-local cache/log/index directory — indexing artifacts (embeddings, sqlite)
for a given workspace live inside the **global** `~/.continue/index/` store, keyed internally by
workspace, not in a per-repo folder. Docs are silent on whether `index/` shards by workspace on disk
(it does not appear to, based on the flat filenames in `paths.ts`); treat the whole `index/` folder as
one shared regenerable cache rather than something attributable to a single project.

## Session/chat history

- Location: `~/.continue/sessions/` (global, **not** per-project) for both IDE extensions and the CLI —
  `extensions/cli/src/session.ts`'s `getSessionDir()` resolves to the same `CONTINUE_GLOBAL_DIR`/`.continue/sessions`.
- Naming: one JSON file per session, named `<uuid>.json` (`getSessionFilePath`), e.g.
  `~/.continue/sessions/3fa4e2b1-....json`.
- Index: `sessions/sessions.json` holds a flat array of `SessionMetadata`:
  ```ts
  interface SessionMetadata {
    sessionId: string;
    title: string;
    dateCreated: string;
    workspaceDirectory: string;
  }
  ```
  (`core/config/types.ts`). The CLI's `Session` object (`extensions/cli/src/session.ts`) likewise carries
  `workspaceDirectory: process.cwd()` set at session-start time.
- An open GitHub issue (`#9936`, "isolate chat sessions by workspace directory") confirms sessions are
  **not** currently isolated or scoped per workspace at storage time — every session for every project
  a user has worked in accumulates in the same flat `sessions/` folder — so age/size accounting must
  read `sessions.json` (or each session file's `workspaceDirectory`) rather than assume directory layout
  implies project association.

## Safe / Review / Keep classification

| OS | Purpose | Path | Verdict | Why |
|---|---|---|---|---|
| all | codebase index (sqlite + lancedb + autocomplete + docs cache) | `~/.continue/index/` | **Safe** | Fully regenerable from the workspace on next index run |
| all | logs | `~/.continue/logs/` | **Safe** | Regenerated on next launch |
| all | telemetry/usage events | `~/.continue/dev_data/` | **Safe** | Local analytics log, not needed for function |
| all | remote/team config cache | `~/.continue/.configs/` | **Safe** | Re-fetched from server URL on next use |
| all | scratch diff dir | `~/.continue/.diffs/` | **Safe** | Transient working files |
| all | downloaded binaries/scratch | `~/.continue/.utils/` | **Safe** | Re-downloaded/regenerated (chromium snapshot, esbuild, repo map) |
| all | compiled config.ts output | `~/.continue/out/config.js` | **Safe** | Rebuilt from `config.ts` |
| all | migration marker files | `~/.continue/.migrations/` | **Safe**, low-value | Deleting just re-runs (idempotent) one-time migrations |
| all | environment marker dotfiles | `~/.continue/.local`, `~/.continue/.staging` | **Safe** | Empty markers, recreated as needed |
| all | chat/agent session transcripts | `~/.continue/sessions/` | **Review** | User conversation history; may be wanted, may be large/stale — use `sessions.json`'s `dateCreated`/`workspaceDirectory` for staleness + orphan signal |
| all | project-local `.continue/rules|prompts|models|...` | `<repo>/.continue/` | **Keep** (unless orphaned) | User-authored project config; only reclaim if the parent repo itself is gone |
| all | colocated `rules.md` anywhere in repo tree | `<repo>/**/rules.md` | **Keep** | Ordinary tracked source content, not agent output — do not touch |
| all | primary config | `~/.continue/config.yaml`, `config.json`, `config.ts` + scaffolding | **Keep** | Active user configuration (models, API routing, tools) |
| all | secrets | `~/.continue/.env` | **Keep** | User-supplied API keys, plaintext on disk |
| all | rc/ignore/shared-prefs | `~/.continue/.continuerc.json`, `.continueignore`, `sharedConfig.json` | **Keep** | Small, low-value-to-reclaim; hold live settings |
| all | global agents/rules/prompts | `~/.continue/agents/`, `rules/`, `prompts/` | **Keep** | User-authored, cross-project reusable content |

Note: VS Code's extension for Continue stores API keys via VS Code's own `SecretStorage` (OS
keychain), per `extensions/vscode/src/stubs/SecretStorage.ts` — not as plaintext in `~/.continue`. Only
keys the user manually placed in `.env` are visible on disk; aikill has no reliable way to see
keychain-stored secrets and should not claim `~/.continue` contains all credentials.

## Orphan-detection signal

Yes — better than several other agents. Two independent signals:

1. **`~/.continue/sessions/sessions.json`** — a flat, cheap-to-parse index of every session with an
   explicit `workspaceDirectory: string` field pointing at the absolute path of the project the session
   was started in. aikill can `stat()` each `workspaceDirectory` (and optionally check for a `.git`
   inside it) to determine "repo gone" without opening every session transcript.
2. **Individual session files** (`sessions/<uuid>.json`) and the CLI's in-memory `Session` object both
   also carry `workspaceDirectory`, as a fallback if `sessions.json` is stale/missing an entry.
3. **Project-local `<repo>/.continue/`** itself is trivially orphan-detectable the normal way aikill
   already handles project-local folders for other agents: if the containing repo directory no longer
   exists, the folder is definitionally orphaned (it can only be found by walking existing directories,
   so in practice this only matters if `.continue/` survives inside a repo whose `.git` was removed but
   directory kept — check for `.git` presence as the "still a live repo" signal, consistent with other
   agent tickets).

Caveat: because sessions are stored **globally**, not nested under the project, an orphaned project's
sessions are physically indistinguishable from any other session file except via the
`workspaceDirectory` field — there is no directory-nesting shortcut like some other agents provide.
Docs do not document this field at all (it only appears in source); this finding is code-derived, not
doc-derived.

# Gemini CLI — on-disk config/cache/log/session paths

Researched for: `.scratch/aikill/issues/05-agent-path-gemini.md`
Primary sources: `google-gemini/gemini-cli` GitHub repo (docs + source), checked against both
the latest stable tag `v0.54.4` and `main` (nightly `0.56.0-nightly.*` as of this research). The
path-and-registry design described below is present in **both** — i.e. it's not bleeding-edge-only
behavior, it's what ships today.

Key files read directly from source (most authoritative signal — these are the actual path
constructors, not docs prose):

- [`packages/core/src/config/storage.ts`](https://github.com/google-gemini/gemini-cli/blob/v0.54.4/packages/core/src/config/storage.ts)
  — the single class that constructs every on-disk path Gemini CLI uses. All paths below trace to
  a method on `Storage`.
- [`packages/core/src/config/projectRegistry.ts`](https://github.com/google-gemini/gemini-cli/blob/v0.54.4/packages/core/src/config/projectRegistry.ts)
  — maps an absolute project path to a short slug id, and is the orphan-detection signal (see below).
- [`packages/core/src/utils/paths.ts`](https://github.com/google-gemini/gemini-cli/blob/v0.54.4/packages/core/src/utils/paths.ts)
  — `GEMINI_DIR = '.gemini'`, `homedir()` helper.
- [`packages/core/src/services/gitService.ts`](https://github.com/google-gemini/gemini-cli/blob/v0.54.4/packages/core/src/services/gitService.ts)
  — checkpointing's shadow git repo.
- Docs: [`docs/reference/configuration.md`](https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md),
  [`docs/cli/session-management.md`](https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/session-management.md),
  [`docs/cli/checkpointing.md`](https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/checkpointing.md),
  [`docs/cli/telemetry.md`](https://github.com/google-gemini/gemini-cli/blob/main/docs/cli/telemetry.md).

Gemini CLI was not installed locally in the research environment, so no filesystem inspection was
possible — everything below is doc- and source-derived.

## Big picture

Gemini CLI keeps essentially everything under one root: `~/.gemini/` (global) — there is no
separate OS-conventional cache/log directory (no `~/Library/Caches/...`, no `$XDG_CACHE_HOME`, no
`%LOCALAPPDATA%`). This holds uniformly across macOS, Linux and Windows because the CLI resolves
home via Node's `os.homedir()` (overridable wholesale via `GEMINI_CLI_HOME`), not per-OS
special-folder APIs. The only genuinely OS-specific paths are the **system-wide** (all-users)
settings/policy files, which are irrelevant to a per-user cleanup tool like aikill.

Project-local state lives under `<project>/.gemini/` (settings, custom sandbox profiles,
project-scoped commands/skills/agents) — separate from the *session/cache* data for that same
project, which actually lives back under the global `~/.gemini/tmp/<slug>/...` and
`~/.gemini/history/<slug>/...`, keyed by a **slug id**, not stored in the project directory itself.

## Global (`~/.gemini/`) — path table

| Purpose | Path | Verdict | Notes |
|---|---|---|---|
| User settings | `~/.gemini/settings.json` | **Keep** | Theme, model prefs, MCP servers, everything in `general.*`/`ui.*`/etc. Deleting resets all user prefs; not safe to auto-delete, but tiny (KB-scale). |
| OAuth credentials | `~/.gemini/oauth_creds.json` | **Keep** | Login session. Deleting forces re-auth (annoying but not destructive — treat as Review at most, default Keep). |
| Google account cache | `~/.gemini/google_accounts.json` | **Keep** | Cached account info tied to login. |
| MCP OAuth tokens | `~/.gemini/mcp-oauth-tokens.json` | **Keep** | Tokens for configured MCP servers; deleting forces MCP re-auth. |
| A2A OAuth tokens | `~/.gemini/a2a-oauth-tokens.json` | **Keep** | Same category as above. |
| Installation id | `~/.gemini/installation_id` | **Keep** | Anonymous telemetry id, plain-text file, trivial size; harmless either way but no reason to flag it as reclaimable space. |
| Trusted folders | `~/.gemini/trustedFolders.json` | **Keep** | Security-relevant trust decisions per folder; override path via `GEMINI_CLI_TRUSTED_FOLDERS_PATH`. |
| Project registry | `~/.gemini/projects.json` | **Keep** | Slug↔absolute-path map for *every* project ever used. Small JSON, but load-bearing for orphan detection (see below) — read it, don't delete it. |
| User commands | `~/.gemini/commands/` | **Keep** | User-authored custom slash commands. |
| User skills | `~/.gemini/skills/` | **Keep** | User-authored skills. |
| User agents | `~/.gemini/agents/`, `~/.gemini/.agents/skills/` | **Keep** | User-authored subagent defs. |
| User policies | `~/.gemini/policies/`, `~/.gemini/acknowledgments/agents.json`, `~/.gemini/policy_integrity.json` | **Keep** | Security policy config/state. |
| Keybindings | `~/.gemini/keybindings.json` | **Keep** | User customization. |
| Extensions | `~/.gemini/extensions/<name>/` | **Review** | Installed extensions (often git clones). User-installed, potentially large (git history), but re-installable via `gemini extensions install`. Treat like a package cache: Review, not auto-Safe. |
| Global temp root | `~/.gemini/tmp/` | see below | Container for all per-project ephemeral state; see per-project rows. |
| Global temp bin | `~/.gemini/tmp/bin/` | **Safe** | Downloaded/sandboxed helper binaries. Re-fetched on demand. |
| Shadow-git history root | `~/.gemini/history/` | see below | Container for per-project checkpointing shadow git repos. |

## Per-project state (keyed by slug, under the global root)

Every project gets a **slug id** — a filesystem-safe, human-readable identifier (e.g. `my-app`,
`my-app-1` on collision), derived from `path.basename(projectRoot)` and disambiguated on
collision. This is a **recent change**: older versions used a raw `sha256(absoluteProjectPath)`
hex hash for the same purpose, and `storage.ts`'s `performMigration()` (called on every init)
auto-migrates old hash-named directories to the new slug name the first time a project is opened
post-upgrade. **aikill should expect to find both naming schemes on a real disk** (leftover
un-migrated hash dirs from projects that haven't been reopened since the user's Gemini CLI was
upgraded).

| Purpose | Path pattern | Verdict | Notes |
|---|---|---|---|
| Per-project temp root | `~/.gemini/tmp/<slug>/` | see children | Contains everything below. |
| Ownership marker | `~/.gemini/tmp/<slug>/.project_root` | **Keep** (but read, don't show as content) | Plain-text file containing the normalized absolute project path. **This is the orphan-detection signal** — see dedicated section below. |
| Shell history | `~/.gemini/tmp/<slug>/shell_history` | **Safe** | Per-project shell command history for the CLI's shell tool. Small, low value once stale. |
| Chat/session transcripts | `~/.gemini/tmp/<slug>/chats/*.json` (also `.jsonl`) | **Review** | The actual conversation history — see Sessions section. This is the "delete but maybe the user wants to keep transcripts" case. |
| Checkpoint metadata | `~/.gemini/tmp/<slug>/checkpoints/*.json` | **Safe** (if checkpointing feature is off, which is default) / **Review** if recently used | Named `<timestamp>-<filename>-<tool_name>`, holds conversation+tool-call state paired with a shadow git commit. Feature is opt-in (`general.checkpointing.enabled`, default `false`), so on most machines this dir is empty or absent. |
| Logs | `~/.gemini/tmp/<slug>/logs/` | **Safe** | Project-scoped log output. |
| Plans | `~/.gemini/tmp/<slug>/plans/` or `~/.gemini/tmp/<slug>/<sessionId>/plans/` | **Safe** | Plan-mode scratch artifacts; relocatable via `general.plan.directory`. |
| Task tracker scratch | `~/.gemini/tmp/<slug>/tracker/` or `.../{sessionId}/tracker/` | **Safe** | Internal task-tracking scratch state. |
| Tasks | `~/.gemini/tmp/<slug>/<sessionId>/tasks/` | **Safe** | Ephemeral per-session task state. |
| Memory dir | `~/.gemini/tmp/<slug>/memory/` (and `.../memory/skills/`) | **Review** | Derived/session memory context; regenerable but may reflect user customization. |
| Shadow git checkpoint repo | `~/.gemini/history/<slug>/` | **Review** | A **full git repository** (via `simple-git`) used exclusively by the checkpointing feature to snapshot file state before each agent edit. Can grow large (it's a real repo with history) if checkpointing has been enabled and heavily used. Safe to delete once you accept losing checkpoint/revert history; not needed for anything else. |

## Project-local (`<project>/.gemini/`)

| Purpose | Path | Verdict | Notes |
|---|---|---|---|
| Project settings | `<project>/.gemini/settings.json` | **Review/Keep** | Committed-or-not project config (MCP servers, project-specific overrides). Often checked into the repo itself — if so, aikill should never touch it (it's source, not agent leftovers, and lives inside a tracked repo). If untracked/gitignored, treat like a config file: Review. |
| Custom sandbox profiles | `<project>/.gemini/sandbox-macos-custom.sb`, `<project>/.gemini/sandbox.Dockerfile` | **Review/Keep** | Same reasoning — usually intentionally committed. |
| Project commands/skills/agents | `<project>/.gemini/commands/`, `<project>/.gemini/skills/`, `<project>/.gemini/agents/` | **Review/Keep** | User-authored, project-scoped; typically committed. |
| Project extensions | `<project>/.gemini/extensions/` | **Review** | Workspace-local extension overrides. |
| Telemetry log (if configured) | `<project>/.gemini/telemetry.log` (relative `outfile` example from docs; telemetry is **disabled by default**) | **Safe** | Only exists if the user opted into file-based OTEL telemetry in settings. |

**Important scope note:** aikill's scanner logic should *not* treat `<project>/.gemini/` as
"leftover junk" the way it treats `~/.claude`-style global dirs — this directory is frequently
version-controlled (committed project config), unlike the purely-ephemeral global
`~/.gemini/tmp/<slug>/...` tree. If aikill walks project trees looking for agent leftovers, it
should flag `<project>/.gemini/` for Review at most (and probably skip it entirely if it's
git-tracked), while treating the global per-project state as the primary deletion target.

## Sessions / conversation transcripts (detail)

- Location: `~/.gemini/tmp/<slug>/chats/`, one file per session (`.json` or `.jsonl`), auto-saved
  continuously (no manual save step required). `/chat save <tag>` additionally creates a named
  checkpoint tag file directly under `~/.gemini/tmp/<slug>/`.
- Listing is done in-source via `Storage.listProjectChatFiles()`, which reads the `chats/`
  directory, filters `*.json`/`*.jsonl`, and sorts by mtime descending — confirms these are the
  canonical transcript files (not a separate `logs.json`; some secondary sources referenced a
  `logs.json` of "everything typed" but this was **not found** in the current source and may
  describe an older/different version — treat that claim as unverified).
- Resume with `gemini --resume` / `-r` (loads most recent session for the current project).
- **Built-in staleness pruning already exists**: `general.sessionRetention` (default `enabled:
  true`, `maxAge: "30d"`, `minRetention: "1d"`) means Gemini CLI itself auto-deletes old chat
  sessions after 30 days by default. aikill's "stale session" heuristic should account for the
  fact that anything aikill finds here has *already survived* the tool's own retention policy (or
  the user disabled it) — i.e., surviving old sessions are either recent, or retention was turned
  off, or `maxCount` policy was used instead of `maxAge`.

## Orphan-detection signal

This is Gemini CLI's strongest orphan signal of any agent researched so far, because the tool
ships its own explicit reverse-mapping mechanism:

1. **`~/.gemini/projects.json`** — a JSON object `{ "projects": { "<normalized-absolute-path>":
   "<slug>", ... } }`. Every project the user has ever opened with Gemini CLI has an entry here.
   aikill can load this file once, and for every entry, `stat()` the key (the absolute project
   path). If the path no longer exists on disk (repo deleted/moved), the project is an orphan and
   **every** `~/.gemini/tmp/<slug>/` and `~/.gemini/history/<slug>/` directory for that slug is
   safe to delete in full — nothing else references it.
2. **`.project_root` marker files** — inside `~/.gemini/tmp/<slug>/.project_root` (and mirrored
   under `~/.gemini/history/<slug>/.project_root`), a plain-text file holds the normalized
   absolute project path that owns that slug. This is a **second, independent** orphan check that
   doesn't even require parsing `projects.json`: aikill can walk `~/.gemini/tmp/*/`, read each
   `.project_root` file, and `stat()` the path it names. This is robust even if `projects.json`
   is missing/corrupted (the CLI's own `ProjectRegistry.findExistingSlugForPath()` uses exactly
   this fallback-scan strategy for self-healing).
3. **Migration leftovers** — because of the sha256-hash → slug migration described above, aikill
   may find *hash-named* directories (64 hex chars) under `~/.gemini/tmp/` or `~/.gemini/history/`
   that have no corresponding `projects.json` entry (the entry would be keyed by the *new* slug,
   not the old hash) and no `.project_root` marker (older versions predate that marker file).
   These are near-certainly orphaned pre-migration artifacts if their mtime is old and no
   directory of that exact hash-name shows up as a live-and-referenced slug; treat unmatched
   64-hex-char directory names under `~/.gemini/tmp/`/`~/.gemini/history/` as a heuristic orphan
   signal on their own (Review, since you can't 100%-confirm the owning path without the marker).
4. **Windows path-casing:** `ProjectRegistry.normalizePath()` lowercases the path on `win32` before
   comparison/storage — aikill's own orphan check on Windows should similarly case-fold before
   comparing a live filesystem path to the registry/marker value, or it will false-negative on
   case differences.

## Windows / macOS / Linux differences summary

| Aspect | macOS | Linux | Windows |
|---|---|---|---|
| Global root | `~/.gemini/` (via `os.homedir()`) | same | same — `os.homedir()` resolves to `%USERPROFILE%`, i.e. `C:\Users\<user>\.gemini\` |
| Override | `$GEMINI_CLI_HOME` | same | `$env:GEMINI_CLI_HOME` (PowerShell) |
| System (all-user) settings | `/Library/Application Support/GeminiCli/{settings,system-defaults}.json` | `/etc/gemini-cli/{settings,system-defaults}.json` | `C:\ProgramData\gemini-cli\{settings,system-defaults}.json` |
| Path normalization for registry | case-sensitive as-is | case-sensitive as-is | lower-cased before hashing/comparison |

System-level files above are **out of scope for aikill** (they're admin-owned, all-users config,
not per-user leftovers; typically require elevated permissions to touch and aren't "this user's AI
agent cruft").

## Answer to the ticket's specific questions

- **Global config/settings dir**: `~/.gemini/` (all platforms, same relative layout).
- **Cache/log dirs if separate from config**: not separate — logs (`.../tmp/<slug>/logs/`) and all
  ephemeral state live inside the same `~/.gemini/` tree, just under `tmp/`.
- **Project-local dir**: `<project>/.gemini/` for config/extensions/commands (frequently
  git-tracked, so Review/Keep by default), completely distinct from the project's *ephemeral*
  state which is global-side under a slug.
- **Session/transcript location + naming**: `~/.gemini/tmp/<slug>/chats/*.json[l]`, one file per
  session, filename not otherwise documented as human-meaningful (treat as opaque, sort/select by
  mtime as the CLI itself does).
- **Safe/Review/Keep**: see path tables above; short version — `tmp/` ephemera (shell history,
  logs, plans, tracker/task scratch, checkpoint bin) is Safe; chat transcripts, extensions, and the
  checkpoint shadow-git `history/<slug>/` repo are Review; everything credential/identity/registry
  related (`settings.json`, `oauth_creds.json`, `google_accounts.json`, `*-oauth-tokens.json`,
  `projects.json`, `trustedFolders.json`, policy/keybindings files, user commands/skills/agents) is
  Keep.
- **Orphan-detection signal**: yes, strong — `projects.json` + per-slug `.project_root` marker
  files give aikill a direct, first-party slug→absolute-project-path mapping to check against the
  live filesystem, no path-guessing required. Docs are silent on the *file format guarantee*
  (schema is enforced by a zod validator in source, not documented in prose) — treat the JSON
  shape (`{"projects": {"<path>": "<slug-matching-/^[a-z0-9-]+$/>"}}`) as sourced from code, not
  from official docs, since docs don't mention `projects.json` at all.

## Open / unverified

- Docs (secondary, non-GitHub-source) mention a `logs.json` under the per-project chats directory
  said to capture "everything you ever typed." This was **not corroborated** in the current
  `storage.ts`/session-management source and may be stale/version-drifted; do not rely on it.
- Exact `.jsonl` vs `.json` split for chat transcript files (both extensions are accepted by
  `listProjectChatFiles()`, but which mode is default was not pinned down from docs).
- No confirmation of a distinct "cache" concept the CLI itself would ever label as safe-to-clear
  (e.g. no `gemini cache clear` command was found in the docs surveyed) — `~/.gemini/tmp/` is the
  closest analog and functions as one in practice.

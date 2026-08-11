# Qwen Code — on-disk config/cache/log/session paths

Researched for: `.scratch/aikill/issues/25-agent-path-qwen.md`
Primary source: `QwenLM/qwen-code` GitHub repo, source-inspected directly via a local clone
(`git clone https://github.com/QwenLM/qwen-code.git`), checked out at the latest stable tag
**`v0.21.10`** (released 2026-08-11, one day behind `main` at research time — the same
path/storage design is present on both, this is not bleeding-edge-only behavior). Qwen Code was
**not installed locally** in the research sandbox (`qwen` binary not found), so there was no live
filesystem to inspect — everything below is source-derived, read directly from the actual path
constructors (most authoritative signal, same method used for the Gemini CLI research).

Confirmed via its own `package.json`/README: Qwen Code (`@qwen-code/qwen-code` on npm) **is a fork
of Gemini CLI** — most core files still carry `Copyright 2025 Google LLC` headers even where the
logic has been substantially rewritten by the Qwen team (files with `Copyright 2025 Qwen
Team`/`Copyright 2025 Qwen` are the clearly-Qwen-authored additions, e.g. worktrees, arena/team
mode, auto-memory, auto-skills, housekeeping).

Key files read directly from source:

- [`packages/core/src/config/storage.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/config/storage.ts)
  — the `Storage` class; single source of truth for every global/per-project path.
- [`packages/core/src/utils/paths.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/utils/paths.ts)
  — `QWEN_DIR = '.qwen'`, `getProjectHash()` (SHA256), `sanitizeCwd()` (lossy path→id transform).
- [`packages/core/src/services/chatRecordingService.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/services/chatRecordingService.ts)
  — session transcript writer; confirms `chats/<sessionId>.jsonl` and that each session's metadata
  record embeds the literal `cwd` (see Orphan-detection section).
- [`packages/core/src/agents/agent-transcript.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/agents/agent-transcript.ts)
  — background-subagent transcript layout.
- [`packages/core/src/memory/paths.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/memory/paths.ts)
  — Auto-Memory path layout (Qwen-only feature, no Gemini equivalent).
- [`packages/core/src/skills/skill-paths.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/skills/skill-paths.ts)
  — Auto-Skills project-local paths.
- [`packages/core/src/services/gitWorktreeService.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/services/gitWorktreeService.ts)
  — two distinct worktree layouts (Arena/session-scoped vs. user-facing).
- [`packages/cli/src/utils/housekeeping/cleanup.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/cli/src/utils/housekeeping/cleanup.ts) +
  [`scheduler.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/cli/src/utils/housekeeping/scheduler.ts)
  — Qwen Code's own background retention sweep (age-based, runs at most once/day).
- [`packages/cli/src/config/settingsSchema.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/cli/src/config/settingsSchema.ts) —
  `general.cleanupPeriodDays` (default 30) documents exactly which dirs it prunes, in its own words.
- [`packages/cli/src/config/storage-paths-lite.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/cli/src/config/storage-paths-lite.ts) —
  system-wide (all-users) settings paths, per OS.
- [`packages/core/src/mcp/token-storage/keychain-token-storage.ts`](https://github.com/QwenLM/qwen-code/blob/v0.21.10/packages/core/src/mcp/token-storage/keychain-token-storage.ts) +
  `hybrid-token-storage.ts` — MCP OAuth tokens prefer OS keychain (via `keytar`) over the plain
  JSON file, unlike Gemini CLI which is file-only.
- `packages/core/src/services/fileHistoryService.ts` (`FILE_HISTORY_DIR = 'file-history'`),
  `packages/core/src/services/session-organization-service.ts`,
  `packages/core/src/services/usageHistoryService.ts`, `packages/cli/src/config/trustedFolders.ts`,
  `packages/core/src/extension/storage.ts`, `packages/core/src/qwen/qwenOAuth2.ts`.

## Big picture — same root convention as Gemini, but the per-project keying has diverged

Like Gemini CLI, Qwen Code keeps essentially everything under one root, `~/.qwen/`, resolved via
Node's `os.homedir()` (not per-OS special-folder APIs), overridable wholesale via `QWEN_HOME`
(equivalent of Gemini's `GEMINI_CLI_HOME`). There is **no OS-conventional cache/log dir** — no
`~/Library/Caches/…`, no `$XDG_CACHE_HOME`, no `%LOCALAPPDATA%` — confirmed by grepping the whole
source tree for those env vars/paths: zero matches outside of unrelated UI code (mermaid image
renderer, an env-var allowlist, a lint script). This holds on macOS, Linux, and Windows alike.

Where it diverges from Gemini is **how project state is keyed**. Gemini CLI settled on a single
per-project **slug** (`path.basename`, disambiguated on collision) backed by an explicit
`projects.json` registry and `.project_root` marker files — a first-party reverse-mapping
mechanism. Qwen Code instead uses **two different, independent path-derivation functions for two
different kinds of per-project state, and ships no registry or marker file at all**:

1. **`sanitizeCwd(absolutePath)`** — replaces every non-alphanumeric character in the *full
   absolute path* with a hyphen (Windows: lowercased first for case-insensitivity). Used for the
   "durable" per-project directory: `~/.qwen/projects/<sanitized-path>/` (chats, workflows, memory,
   subagents, session-organization state). This is **lossy but human-decodable at a glance** —
   e.g. `/Users/alice/dev/my-app` → `-Users-alice-dev-my-app` — since path separators and hyphens
   both become hyphens, aikill can compute this *forward* (given a live path, guess its directory)
   but **cannot losslessly reverse an existing directory name back to a path** (ambiguous where the
   original had a real hyphen vs. a separator).
2. **`getProjectHash(absolutePath)`** — a plain `sha256(path)` hex digest (Windows: lowercased
   first). Used for the "ephemeral" per-project directory: `~/.qwen/tmp/<sha256-hex>/` (shell
   history, checkpoints, tool-results). This is **completely opaque** — forward-computable only,
   zero readability, no partial reverse possible.

No `projects.json`-equivalent registry and no `.project_root`-equivalent marker file exist anywhere
in the source (confirmed by grepping for `ProjectRegistry`, `ProjectRegistry`, `project_root`,
`projects.json` across `packages/core/src` and `packages/cli/src` — zero hits other than the
literal string `'projects'` as a directory-name constant). See **Orphan-detection signal** below
for what aikill can use instead.

A third wrinkle: Auto-Memory (`getAutoMemoryRoot()` in `memory/paths.ts`) keys its
`~/.qwen/projects/<slug>/memory/` location by the **git root** of the project by default (not the
cwd `Storage.getProjectDir()` uses) — so a monorepo where the user runs `qwen` from a
subdirectory gets **two different `<slug>` values** under `~/.qwen/projects/` for the same logical
project: one for chats/workflows (keyed by cwd) and one for memory (keyed by git root). This is
new relative to Gemini CLI and worth encoding in aikill's project-discovery logic — don't assume
one slug per project.

## Global (`~/.qwen/`) — path table

| Purpose | Path | Verdict | Notes |
|---|---|---|---|
| User settings | `~/.qwen/settings.json` | **Keep** | Merged with workspace + system-defaults + system settings at load; deleting resets prefs. |
| Qwen OAuth credentials | `~/.qwen/oauth_creds.json` | **Keep** | Qwen's own login session (qwen.ai/DashScope OAuth) — written by `packages/core/src/qwen/qwenOAuth2.ts` (which independently re-declares the same filename rather than importing `Storage.getOAuthCredsPath()` — functionally identical path, just duplicated in source). Deleting forces re-auth. |
| "Google account cache" | `~/.qwen/google_accounts.json` | **N/A — vestigial** | `Storage.getGoogleAccountsPath()` is defined but **never called anywhere else in the codebase** (grepped `packages/core/src` + `packages/cli/src`). Leftover from the Gemini-CLI fork; this file should never actually appear on a Qwen Code user's disk. If aikill ever finds it, treat as harmless dead weight, **Safe**. |
| MCP OAuth tokens (file fallback) | `~/.qwen/mcp-oauth-tokens.json` | **Keep** | Only used when OS keychain access fails/unavailable (`hybrid-token-storage.ts` prefers `keytar` → macOS Keychain / Windows Credential Manager / Linux libsecret first). If keychain succeeds, tokens live **outside the filesystem entirely** — aikill cannot see or reclaim them via file scanning; note this as a documented blind spot, not a bug. |
| Installation id | `~/.qwen/installation_id` | **Keep** | Anonymous telemetry id, trivial size. |
| Trusted folders | `~/.qwen/trustedFolders.json` | **Keep** | Security-relevant trust decisions; path overridable via `QWEN_CODE_TRUSTED_FOLDERS_PATH`. |
| System settings (all-users) | macOS `/Library/Application Support/QwenCode/settings.json`, Linux `/etc/qwen-code/settings.json`, Windows `C:\ProgramData\qwen-code\settings.json` | **Out of scope** | Admin-owned, not per-user leftovers; overridable via `QWEN_CODE_SYSTEM_SETTINGS_PATH`. Same treatment as Gemini's system-settings files. |
| User commands | `~/.qwen/commands/` | **Keep** | User-authored custom slash commands. |
| User workflows | `~/.qwen/workflows/` | **Keep** | Saved `<name>.js` workflow scripts (`Storage.getUserWorkflowsDir()`), lower precedence than project-scoped `<project>/.qwen/workflows/`. |
| Global memory file | `~/.qwen/memory.md` | **Keep** | User-level static memory (distinct from the newer Auto-Memory feature below). |
| User-level Auto-Memory | `~/.qwen/memories/` | **Review** | Cross-project facts about the user learned automatically (`USER_AUTO_MEMORY_DIRNAME`). Regenerable but reflects accumulated personalization; not pure cache. |
| User extensions | `~/.qwen/extensions/<name>/` | **Review** | Same reasoning as Gemini: re-installable via `qwen extensions install`, but often a git clone with real size. |
| Extension env/config sidecar | `~/.qwen/extensions/<name>/{qwen-extension.json,.env}` | **Keep** (part of extension) | Small config paired with each extension dir. |
| Skills-provider dirs | `~/.qwen/skills/` **and** `~/.agents/skills/` | **Keep** | `SKILL_PROVIDER_CONFIG_DIRS = ['.qwen', '.agents']` — Qwen Code reads user skills from **both** its own dir and a shared cross-tool `~/.agents/skills/` convention. aikill should know `~/.agents/` is not Qwen-exclusive if it ever considers touching it. |
| IDE companion lock dir | `~/.qwen/ide/` | **Safe** | VS Code companion connection info; pinned to the global dir even under `QWEN_RUNTIME_DIR` overrides so the companion can always find it. |
| Global bin dir | `~/.qwen/bin/` | **Safe** | Downloaded/sandboxed helper binaries, re-fetched on demand. |
| Global debug dir | `~/.qwen/debug/<sessionId>.txt` (or under `$QWEN_RUNTIME_DIR/debug/` if set) | **Safe** | Debug-mode session logs. |
| Global plans dir (default) | `~/.qwen/plans/<sanitized-sessionId>.md` | **Safe** | Only when no `plansDirectory` override is configured; otherwise plans live under `<projectRoot>/<configured-dir>/`. |
| Arena dir | `~/.qwen/arena/` | **Review** | `Storage.getGlobalArenaDir()` — backs the multi-model "Agent Teams"/arena comparison feature; scope of contents not fully traced in this pass (see Open/unverified). |
| Global worktrees (Arena-session-scoped) | `~/.qwen/worktrees/<sessionId>/` (contains `config.json` + `worktrees/<name>/`) | **Review→Safe** | Ephemeral git worktrees created by `AgentTool isolation:'worktree'` or Arena multi-model runs; cleaned up via `GitWorktreeService.cleanupSession()` in normal operation. A leftover `<sessionId>/` dir here (process killed mid-run) is a **real git worktree** — must be removed via `git worktree remove`/`prune`, not a bare `rm -rf`, or the source repo's `.git/worktrees/` registry goes stale. |
| Global temp root | `~/.qwen/tmp/` | see per-project rows | Container for per-project *ephemeral* state, keyed by SHA256 hash (see Big picture). |
| Durable per-project root | `~/.qwen/projects/` | see per-project rows | Container for per-project *durable* state, keyed by `sanitizeCwd()` (see Big picture). |
| File-history backups | `~/.qwen/file-history/<sessionId>/` | **Safe (age-gated by the tool itself)** | Backing store for `/rewind`. Age-swept by Qwen Code's own housekeeping (`general.cleanupPeriodDays`, default 30d) — see Built-in retention section. |
| Housekeeping markers | `~/.qwen/.file-history-cleanup`, `~/.qwen/.openai-logs-cleanup-<hash>` | **Safe** | Tiny sentinel files (mtime-only) the housekeeping scheduler uses to throttle itself to ~once/day; harmless to delete (just re-triggers a sweep). |

## Per-project *durable* state — `~/.qwen/projects/<sanitizeCwd(path)>/`

| Purpose | Path pattern | Verdict | Notes |
|---|---|---|---|
| Chat/session transcripts | `.../projects/<slug>/chats/<sessionId>.jsonl` | **Review** | One file per session, JSONL, auto-saved continuously. **This is also the orphan-detection signal** — see dedicated section. `<sessionId>` is a `randomUUID()`. |
| Live-session marker | `.../projects/<slug>/chats/<sessionId>.runtime.json` | **Safe** | Sidecar written next to an in-progress session's transcript so external tools (tmux status lines, IDE integrations) can detect a live session; stale ones (process gone) are junk. |
| Workflow run snapshots | `.../projects/<slug>/workflows/<runId>.json` | **Safe** | Completed workflow-run records for the `/workflows` recent list. |
| Workflow resume journals | `.../projects/<slug>/workflows/<runId>/journal.jsonl` | **Safe** | In-progress/resumable workflow state. |
| Background subagent transcripts | `.../projects/<slug>/subagents/<sessionId>/agent-<id>.jsonl` (+ `.meta.json`, transient `.jsonl.stream`) | **Safe (age-gated by the tool itself)** | Age-swept by the same `general.cleanupPeriodDays` housekeeping pass as file-history, but this root itself is **never removed** even when empty (kept stable for file watchers). |
| Auto-Memory (per-project) | `.../projects/<git-root-slug>/memory/{MEMORY.md,pinned/,meta.json,extract-cursor.json,consolidation.lock}` | **Review** | **Keyed by git root, not cwd** — can differ from the chats/workflows slug for the same project if `qwen` is run from a subdirectory. `MEMORY.md`/`pinned/` reflect real accumulated context (Review); `meta.json`/`extract-cursor.json`/`consolidation.lock` are pure bookkeeping (Safe). |
| Session organization | `.../projects/<slug>/session-organization.v1.json` | **Keep/Review** | Per-project session folders/tags the user has manually organized; small, but reflects user curation, not cache. |
| Prompt stash | `.../projects/<slug>/<PROMPT_STASH_FILE>` | **Safe** | Per-project stashed-prompt state (exact filename constant not fully resolved in this pass — see Open/unverified). |

## Per-project *ephemeral* state — `~/.qwen/tmp/<sha256(path)>/`

| Purpose | Path pattern | Verdict | Notes |
|---|---|---|---|
| Shell history | `.../tmp/<hash>/shell_history` | **Safe** | Per-project shell command history for the CLI's shell tool. |
| Checkpoints | `.../tmp/<hash>/checkpoints/*.json` | **Safe** | Snapshot metadata for the tool-call checkpoint feature. |
| Tool-results dir | `.../tmp/<hash>/tool-results/` | **Safe** | `Storage.getToolResultsDir()` — scratch space for large tool outputs. |
| Logger dir (misc) | `.../tmp/<hash>/…` | **Safe** | `core/logger.ts` treats `getProjectTempDir()` as its base; exact sub-layout not further decomposed in this pass. |

**No shadow-git checkpoint repo was found.** Unlike Gemini CLI's `~/.gemini/history/<slug>/` (a
full `simple-git` repository per project for the checkpointing/revert feature), Qwen Code's
`/rewind` feature is backed by **flat file-history backups** (`~/.qwen/file-history/<sessionId>/`,
global-not-per-project, age-swept — see above) rather than a per-project git repo. This is a
genuine architectural divergence, not just a rename.

## Project-local (`<project>/.qwen/`)

| Purpose | Path | Verdict | Notes |
|---|---|---|---|
| Project settings | `<project>/.qwen/settings.json` | **Review/Keep** | Often committed; same reasoning as Gemini CLI — never treat as leftover junk. |
| Project commands/workflows | `<project>/.qwen/commands/`, `<project>/.qwen/workflows/` | **Review/Keep** | Project-scoped, typically committed, higher precedence than user-level equivalents. |
| Project extensions | `<project>/.qwen/extensions/` | **Review** | Workspace-local extension overrides. |
| Project skills (Auto-Skills) | `<project>/.qwen/skills/` | **Review/Keep** | Confirmed skills root read by `loadSkillsFromDir` (`skill-paths.ts`). Mix of user-authored (commit-worthy) and auto-generated skills. |
| Archived skills | `<project>/.qwen/archived-skills/` | **Safe** | Explicit archive location for retired auto-skills. |
| Pending skills (staging) | `<project>/.qwen/pending-skills/` | **Safe** | Deliberately a *sibling* of `skills/` so unconfirmed auto-skills never get auto-loaded; awaiting user confirmation. Stale entries here (never confirmed) are pure scratch. |
| Team Auto-Memory | `<project>/.qwen/team-memory/` | **Keep** | Explicitly **tracked-by-git** shared project memory (the repo itself is the sync transport) — never touch, same rule as committed `.qwen/settings.json`. |
| User-facing git worktrees | `<project>/.qwen/worktrees/<slug>/` | **Review→Safe** | Created by the `EnterWorktree`/`ExitWorktree` tools (slug pattern `{adj}-{noun}-{6hex}` or `pr-<N>`). Like the Arena-scoped worktrees, these are **real git worktrees** — clean up via `git worktree remove`, not `rm -rf`, to avoid orphaning the entry in `.git/worktrees/`. A `.qwen/worktrees/.gitignore` is auto-created alongside them. |
| OpenAI-format request logs (default location) | `<project>/logs/openai/openai-<ISO8601>-<8hex>[-label].json` | **Safe (age-gated by the tool itself)** | Opt-in (`enableOpenAILogging`), default dir is **inside the project**, not global; overridable via `openAILoggingDir`. Age-swept by housekeeping using `general.openAILogRetentionDays` (default **7 days** — shorter than the 30-day default for file-history/subagents). |

**Same scope caveat as Gemini CLI applies**: `<project>/.qwen/` mixes git-tracked, intentionally
committed config (settings, commands, skills, team-memory) with genuinely ephemeral state
(worktrees, pending-skills, openai logs). aikill should not blanket-flag this directory; treat
individual known subpaths per the table above, and skip anything that turns out to be git-tracked.

## Built-in retention (Qwen Code prunes some of this itself)

Qwen Code ships a background housekeeping scheduler (`packages/cli/src/utils/housekeeping/`),
functionally similar to Gemini CLI's `sessionRetention` but broader in scope and **on by default**:

- **`general.cleanupPeriodDays`** (default **30**, `0` = minimum retention ~1h) governs two
  independent sweeps: `~/.qwen/file-history/<sessionId>/` (global) and
  `<projectDir>/subagents/<sessionId>/` (per-project). Runs at most once per day, 10 minutes after
  startup (or 60s if a 7-day-old marker indicates a backlog).
- **`general.openAILogRetentionDays`** (default **7**) independently governs the OpenAI-format
  request-log sweep described above.
- **Chat transcripts (`chats/*.jsonl`) are NOT covered by any auto-pruning found in source.**
  Unlike Gemini CLI (which has `general.sessionRetention` explicitly pruning old chat sessions),
  Qwen Code's housekeeping code touches file-history, subagent transcripts, and OpenAI logs only —
  no code path was found that ages out `chats/` files. **Any chat transcript aikill finds has NOT
  already survived a first-party retention policy** — treat "old" transcripts here as fully aikill's
  call, unlike the Gemini case where old survivors were already a self-selected minority.

## Orphan-detection signal

This is **meaningfully weaker than Gemini CLI's**, and aikill's design should treat it as a lower-
confidence signal:

1. **No registry file.** Nothing in the source resembles Gemini's `projects.json`
   (path→slug map). Confirmed by exhaustive grep across `packages/core/src` and `packages/cli/src`
   for `ProjectRegistry`, `projects.json`, `project_root` — zero hits besides the literal string
   `'projects'` used as a plain directory-name constant.
2. **No marker file.** Nothing resembling Gemini's `.project_root` sentinel exists inside either
   `~/.qwen/projects/<slug>/` or `~/.qwen/tmp/<hash>/`.
3. **The durable per-project slug (`sanitizeCwd`) is forward-computable, not reliably reversible.**
   Given a live filesystem path P that aikill is scanning as part of a repo/project sweep, it CAN
   compute `sanitizeCwd(P)` and check whether `~/.qwen/projects/<that-slug>/` exists — a legitimate
   **positive-confirmation** check ("this specific known project has Qwen state"). But going the
   *other* direction — enumerating `~/.qwen/projects/*` and asking "does the project that owns this
   directory still exist?" — cannot be done from the directory name alone: hyphens in the slug are
   ambiguous between "was a path separator" and "was a literal hyphen in a folder name," so
   `-Users-alice-my-app` cannot be losslessly unsanitized back to `/Users/alice/my-app` vs.
   `/Users/alice/my/app` vs. other candidates.
4. **The practical workaround: read the `cwd` field out of a session transcript.** Every chat
   session's metadata record (written once per session, re-anchored to end-of-file periodically —
   see `chatRecordingService.ts`) embeds the **literal absolute project path** as `cwd: string` at
   the time that session was recorded. Since a given `~/.qwen/projects/<slug>/` directory's `chats/`
   subfolder holds sessions that were all recorded from the *same* sanitized cwd, aikill only needs
   to open **one** `.jsonl` file per project directory (any file, e.g. the most recent by mtime),
   locate the `"cwd":"..."` field (`sessionStorageUtils.ts`'s own head/tail-scan helpers show this
   is meant to be cheap — max 128KB read per file, no full parse), and `stat()` that path. If it no
   longer exists, the whole `~/.qwen/projects/<slug>/` directory (chats, workflows, memory,
   subagents, session-organization file) is an orphan and safe to delete in full.
   **Caveat**: this only works if `chats/` is non-empty. A project directory with only
   `workflows/`/`memory/`/`subagents/` and no chat transcripts (possible but presumably rare) has
   no readable path-recovery mechanism at all in the current source.
5. **`~/.qwen/tmp/<sha256-hash>/` has NO recovery path whatsoever.** SHA256 is not reversible, and
   no file inside `tmp/<hash>/` (`shell_history`, `checkpoints/*.json`, `tool-results/`) was found
   to embed the source path. The only way to orphan-check this directory is the same *forward*
   check as #3: if aikill already knows a live project path from elsewhere (e.g. it just confirmed
   `~/.qwen/projects/<slug>/` is orphaned via the `cwd` field), it can compute
   `sha256(thatSamePath)` and treat the matching `~/.qwen/tmp/<hash>/` as orphaned too — the two
   trees are correlated by construction (same input path, two different derivation functions), just
   not independently invertible. A `tmp/<hash>/` with no corresponding live `projects/*` match after
   this cross-check is a case aikill cannot resolve with certainty; treat as Review, weighted by
   mtime staleness, same as Gemini's unmatched-hash-directory fallback heuristic.
6. **Windows case-folding**: both `sanitizeCwd()` and `getProjectHash()` lowercase the path on
   `win32` before transforming — aikill's own path comparisons must case-fold identically on
   Windows or genuine matches will be missed.

## Windows / macOS / Linux differences summary

| Aspect | macOS | Linux | Windows |
|---|---|---|---|
| Global root | `~/.qwen/` (`os.homedir()`) | same | `C:\Users\<user>\.qwen\` |
| Override | `$QWEN_HOME` | same | `$env:QWEN_HOME` |
| Runtime-output override (temp/session/debug only) | `$QWEN_RUNTIME_DIR` | same | same |
| System (all-user) settings | `/Library/Application Support/QwenCode/settings.json` | `/etc/qwen-code/settings.json` | `C:\ProgramData\qwen-code\settings.json` |
| `sanitizeCwd()` / `getProjectHash()` case handling | case-sensitive as-is | case-sensitive as-is | lower-cased before transform |
| MCP OAuth token storage | Keychain (via `keytar`) preferred, file fallback | libsecret (via `keytar`) preferred, file fallback | Credential Manager (via `keytar`) preferred, file fallback |

System-level files are **out of scope for aikill** — same reasoning as the Gemini research
(admin-owned, not per-user agent cruft).

## Answer to the ticket's specific questions

- **Global config/settings dir**: `~/.qwen/` on all platforms — same single-root pattern as Gemini
  CLI (`~/.gemini/`), confirming the fork lineage held for this design decision.
- **Cache/log dirs if separate**: not separate, same as Gemini — everything lives inside `~/.qwen/`
  (ephemeral state under `tmp/`, durable per-project state under `projects/`). One partial exception:
  OpenAI-format request logs default to `<project>/logs/openai/` (project-local, not global) when
  that opt-in feature is enabled.
- **Project-local dir**: `<project>/.qwen/` for config/extensions/commands/skills/team-memory
  (frequently git-tracked) — same pattern as Gemini, plus new Qwen-only subpaths (`worktrees/`,
  `pending-skills/`, `archived-skills/`, `team-memory/`).
- **Session/transcript location + naming**: `~/.qwen/projects/<sanitizeCwd(cwd)>/chats/<uuid>.jsonl`,
  one file per session — structurally identical to Gemini's `chats/*.json[l]` but keyed differently
  (see Big picture).
- **Safe/Review/Keep**: see path tables above. Short version: `tmp/<hash>/` ephemera and
  age-gated `file-history/`/`subagents/`/OpenAI-logs are Safe (or Safe-once-past-the-tool's-own-
  retention-window); chat transcripts, Auto-Memory, extensions, team-memory, and worktrees are
  Review (worktrees need `git worktree remove`, not raw deletion); credentials, settings,
  trusted-folders, commands/skills, session-organization are Keep.
- **Orphan-detection signal**: present but **weaker than Gemini's** — no registry file, no marker
  file. The practical signal is the `cwd` field embedded in each session's chat-transcript JSONL,
  requiring a bounded file read per project directory rather than one cheap registry lookup for the
  whole machine. `tmp/<hash>/` dirs are only orphan-checkable by cross-reference once a
  corresponding `projects/<slug>/` orphan has already been confirmed via its `cwd` field.

## Open / unverified

- **`arena/` directory contents** (`Storage.getGlobalArenaDir()`) — confirmed to exist and be used
  by the multi-model "Agent Teams"/arena comparison feature mentioned in the README, but this pass
  did not trace its full internal file layout. Likely Review-tier (comparison run artifacts), but
  unconfirmed — flag as a gap if aikill needs to handle it precisely.
- **`PROMPT_STASH_FILE` exact constant/filename** — referenced via
  `packages/cli/src/services/prompt-stash.ts` (`path.join(new Storage(targetDir).getProjectDir(), PROMPT_STASH_FILE)`)
  but the constant's literal value was not read in this pass.
- **`core/logger.ts`'s exact sub-layout inside `getProjectTempDir()`** — confirmed it treats the
  per-project tmp dir as its base but the specific file(s)/subdir(s) it writes were not enumerated.
- **`keytar` availability in practice** — MCP OAuth tokens prefer the OS keychain when `keytar`
  loads successfully; this is an optional native dependency and may not always be present
  (bundling/packaging-dependent). When absent, everything falls back to the plain
  `~/.qwen/mcp-oauth-tokens.json` file, so aikill's filesystem-only view is complete in that case,
  but **incomplete when the keychain path is active** — worth a one-line caveat in aikill's own docs
  since this is a genuine blind spot for a pure-filesystem cleanup tool, not something aikill can
  fix by scanning harder.

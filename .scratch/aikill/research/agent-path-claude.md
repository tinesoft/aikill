# Claude Code — on-disk footprint

Researched by inspecting a live `~/.claude/` (macOS, this machine) and cross-checked against
Anthropic's official docs at `code.claude.com` (docs.claude.com 301-redirects there). Primary
docs used:

- https://code.claude.com/docs/en/claude-directory — directory layout, "Application data" section
  (this is the authoritative source for the cleanup/retention table below)
- https://code.claude.com/docs/en/sessions — transcript storage, naming, `CLAUDE_CONFIG_DIR`,
  `cleanupPeriodDays`, `CLAUDE_CODE_SKIP_PROMPT_HISTORY`
- https://code.claude.com/docs/en/authentication — credential storage per OS
- https://code.claude.com/docs/en/settings — settings file precedence, global vs project

Everything under "Global (`~/.claude/`)" below was also directly observed on disk on this
machine (macOS, Claude Code as installed for this session). Windows paths are doc-only (not
observable from this session) but are stated explicitly and unambiguously in the docs, so
confidence is high; anywhere the docs are silent, that's called out.

## Directory identity

`~/.claude/` is $HOME/.claude on macOS/Linux and `%USERPROFILE%\.claude` on Windows, unless the
`CLAUDE_CONFIG_DIR` environment variable is set, in which case **every** path below (including
`.credentials.json` on Linux/Windows, but the docs are explicit that on Linux/Windows this
relocates too) moves under that directory instead. aikill should read `CLAUDE_CONFIG_DIR` before
assuming the default location. There is no XDG_CONFIG_HOME-style opt-in on Linux — the default is
always `~/.claude`, not `~/.config/claude`.

There are two global roots, not one:
- `~/.claude/` — a directory of config, cache, logs, transcripts (see table).
- `~/.claude.json` — a single ~sibling JSON file (not inside `~/.claude/`) holding app state,
  OAuth session pointers, per-project trust/MCP state, and misc caches. On this machine it's
  63 KB with keys including `projects` (see Orphan detection below), `cachedGrowthBookFeatures`,
  `cachedStatsigGates`, `anonymousId`, etc. This file is **not** a cache — it holds live state
  (onboarding flags, per-project trust decisions) alongside disposable caches, so treat it as a
  single opaque `Keep`, not something to prune internally.

## Project-local `.claude/`

Dropped into a repo root (observed in this repo, `/Users/tine/Documents/ai/aikill/.claude/`):

```
.claude/
  settings.json         # committed — permissions, hooks, statusLine, env, enabledPlugins
  settings.local.json   # gitignored — personal overrides, auto-added to git excludes
  statusline.sh          # example: a custom statusline script referenced from settings.json
  agents/                # optional — project subagents
  rules/                 # optional — topic-scoped instructions
  skills/                # optional — project skills
  commands/               # optional — legacy single-file /commands
  agent-memory/           # optional, committed — subagent persistent memory (memory: project)
  agent-memory-local/     # optional, gitignored — subagent memory (memory: local)
  workflows/               # optional — dynamic workflow .js files
```

Also at the **repo root** (not inside `.claude/`): `CLAUDE.md`, `CLAUDE.local.md` (gitignored),
`.mcp.json` (team-shared MCP servers), `.worktreeinclude`.

This project-local directory holds **no session transcripts and no caches of consequence** — it's
essentially all authored/committed config plus small local overrides. It does not scale with
usage the way the global directory does; a project-local `.claude/` is typically a few KB to a
few hundred KB (mostly `agent-memory/` and scripts), regardless of how much work has happened in
the repo. All the bulk (transcripts, indexes, snapshots) lives in the *global* directory, keyed by
the absolute project path — this is important for aikill's sizing logic: don't expect project-
local `.claude/` size to correlate with how much disk the project has used; look at
`~/.claude/projects/<sanitized-path>/` for that instead.

## Session/transcript storage and naming

Transcripts live at:

```
~/.claude/projects/<project>/<session-id>.jsonl
~/.claude/projects/<project>/<session-id>/subagents/      # subagent transcripts
~/.claude/projects/<project>/<session-id>/tool-results/    # large tool outputs spilled out
~/.claude/projects/<project>/<session-id>/memory/           # auto-memory (MEMORY.md + topic files)
```

- `<project>` is the working-directory **absolute path with every non-alphanumeric character
  replaced by `-`** (docs' own wording). Observed: `/Users/tine/Documents/ai/aikill` →
  `-Users-tine-Documents-ai-aikill`. This mapping is lossy (a literal `-` in a path directory name
  is indistinguishable from a replaced `/`), so it is a *secondary* signal only — see Orphan
  detection.
- `<session-id>` is a UUID v4. `mtime` on the `.jsonl` file is a reliable "last active" signal —
  observed sizes from a few KB (short session) up to ~11 MB (long session with large tool
  outputs) in this machine's real data.
- Each `.jsonl` line is one JSON object (message, tool call/result, or metadata entry). The
  format is explicitly **internal and can change between releases** (docs' own warning) — aikill
  should never parse the line schema for anything beyond byte size / line count / first-line
  peek; use `/export` or the documented script interfaces if content is ever needed, not ad hoc
  parsing.
- Sibling `~/.claude/history.jsonl` (one file, global, append-only) stores every prompt typed
  across *all* projects with timestamp + project path, used for shell-style up-arrow recall — not
  session content, but still reveals prompt text, so treat it like session data for privacy
  purposes even though it isn't per-project.

## Full path table

| OS | Purpose | Path | Verdict |
|---|---|---|---|
| all | Global settings (user defaults, shared across projects) | `~/.claude/settings.json` | **Keep** |
| all | Global settings backup (pre-migration) | `~/.claude/settings.json.bak` | Safe |
| all | Global instructions loaded every session | `~/.claude/CLAUDE.md` | **Keep** |
| all | App state: OAuth session pointer, per-project trust/MCP config, UI toggles, misc caches | `~/.claude.json` | **Keep** |
| all | Timestamped backups of `~/.claude.json` before config migrations (5 most recent, auto-rotated) | `~/.claude/backups/` | Safe |
| macOS | OAuth/auth credentials | macOS Keychain, service `"Claude Code-credentials"` (not a file) | **Keep** — outside aikill's filesystem scope entirely |
| Linux | OAuth/auth credentials | `~/.claude/.credentials.json` (mode 0600) | **Keep** — never delete |
| Windows | OAuth/auth credentials | `%USERPROFILE%\.claude\.credentials.json` | **Keep** — never delete |
| all (Linux/Win only) | Relocated config root | `$CLAUDE_CONFIG_DIR` env var, if set | n/a — re-root all paths above |
| all | Conversation transcripts (per project, per session) | `~/.claude/projects/<project>/<session>.jsonl` | **Review** — user's conversation history |
| all | Subagent transcripts | `~/.claude/projects/<project>/<session>/subagents/` | **Review** (tied to parent session) |
| all | Large tool outputs spilled from a transcript | `~/.claude/projects/<project>/<session>/tool-results/` | **Review** (tied to parent session) |
| all | Auto-memory notes Claude wrote about a project | `~/.claude/projects/<project>/memory/` (MEMORY.md + topic files) | **Review** — useful accumulated knowledge, but regenerable; user-editable |
| all | Pre-edit file snapshots for checkpoint/rewind | `~/.claude/file-history/<session>/` | Safe — loses only checkpoint-restore for past sessions |
| all | Plan-mode plan files | `~/.claude/plans/` | Safe |
| all | Per-session debug logs (only with `--debug`) | `~/.claude/debug/` | Safe |
| all | Pasted-text / attached-image cache | `~/.claude/paste-cache/`, `~/.claude/image-cache/` | Safe — loses paste recall only |
| all | Per-session environment metadata | `~/.claude/session-env/` | Safe |
| all | Per-session task lists | `~/.claude/tasks/` | Safe |
| all | Shell alias/function snapshot per shell session | `~/.claude/shell-snapshots/` | Safe — auto-removed on clean exit anyway |
| all | Redacted transcript bundles from `/feedback` | `~/.claude/feedback-bundles/` | Safe (user-initiated exports, but disposable copies) |
| all | Legacy, unused in current versions | `~/.claude/todos/`, `~/.claude/statsig/`, `~/.claude/logs/` | Safe — dead directories |
| all | One file per *running* session (crash/concurrency detection) | `~/.claude/sessions/` | Safe if stale (no matching live process); avoid deleting for a live session |
| all | Every prompt ever typed, with project path (up-arrow recall) | `~/.claude/history.jsonl` | **Review** — reveals prompt text/history but not tool output; not auto-cleaned |
| all | Aggregated token/cost totals for `/usage` | `~/.claude/stats-cache.json` | Safe |
| all | Cached org-managed settings | `~/.claude/remote-settings.json` | Safe — refetched on launch |
| all | Cached changelog markdown | `~/.claude/cache/changelog.md` | Safe |
| all | Misc small cache file (issue tracker cache observed) | `~/.claude/cache/my-closed-issues.json` | Safe |
| all | Cached org feature-policy limits | `~/.claude/policy-limits.json` | Safe |
| all | Installed plugins: cloned marketplaces, plugin versions, per-plugin data | `~/.claude/plugins/` | **Keep** the active/installed parts; orphaned plugin *versions* self-delete 14 days after update/uninstall, so treat as mostly self-managing — don't blanket-delete |
| all | Custom keybindings | `~/.claude/keybindings.json` | **Keep** (small, user-authored) |
| all | Custom terminal themes | `~/.claude/themes/*.json` | **Keep** (user-authored) |
| all | Personal skills/rules/agents/commands/output-styles/workflows (global) | `~/.claude/{skills,rules,agents,commands,output-styles,workflows}/` | **Keep** (user-authored) |
| all | Cross-project subagent memory (`memory: user`) | `~/.claude/agent-memory/` | **Review**/Keep — accumulated knowledge, user-editable, regenerable but valuable |
| all | MCP-auth prompt suppression cache | `~/.claude/mcp-needs-auth-cache.json` | Safe |
| all | Last cleanup-sweep timestamp | `~/.claude/.last-cleanup` | Safe |
| all | IDE integration lock file(s) | `~/.claude/ide/*.lock` | Safe if stale |
| project (any) | Team-shared project config | `.claude/settings.json` (repo root) | **Keep** (source-controlled) |
| project (any) | Personal project overrides | `.claude/settings.local.json` (repo root) | **Keep** (small, personal, gitignored) |
| project (any) | Project instructions | `CLAUDE.md`, `CLAUDE.local.md` (repo root) | **Keep** |
| project (any) | Project-scoped MCP servers | `.mcp.json` (repo root) | **Keep** |
| project (any) | Committed subagent memory | `.claude/agent-memory/` | **Review**/Keep (source-controlled but regenerable) |
| project (any) | Gitignored subagent memory | `.claude/agent-memory-local/` | Safe/Review — regenerable, but reflects recent work |
| all | Enterprise-enforced settings (admin, not user data) | see "Managed settings" row below | **Keep** — not user-owned, out of aikill's scope |
| macOS (managed) | Enterprise managed settings | `/Library/Application Support/ClaudeCode/managed-settings.json` | **Keep** / out of scope (needs root; not per-user) |
| Linux/WSL (managed) | Enterprise managed settings | `/etc/claude-code/managed-settings.json` | **Keep** / out of scope |
| Windows (managed) | Enterprise managed settings | `C:\Program Files\ClaudeCode\managed-settings.json` (+ `managed-settings.d\`) | **Keep** / out of scope |

Retention detail (from docs): files under the "Cleaned up automatically" rows above are deleted
by Claude Code itself on startup once older than `cleanupPeriodDays` (`settings.json`, default
30, minimum 1). This means aikill deleting them early is low-risk — Claude Code was going to
delete them anyway — but deleting them *before* the user has had a chance to `/resume` an old
session is still a `Review`-level action for the transcript-shaped ones specifically, hence the
verdict split between "regenerable/no user content" (Safe) and "conversation content" (Review)
even though both categories are technically covered by the same auto-sweep.

Also documented: `claude project purge <path>` is Claude Code's own built-in equivalent of what
aikill does for one project — it deletes `~/.claude/projects/<sanitized-path>/` transcripts +
memory, the project's `tasks/`/`debug/`/`file-history/` entries, matching lines in
`history.jsonl`, and the project's entry in `~/.claude.json`. It explicitly does **not** touch
`shell-snapshots/` or `backups/` (not project-scoped). This is a good reference implementation
for aikill's own per-project delete plan and confirms which paths are project-keyed vs global.

## Orphan detection signal

Two independent signals, both keyed by absolute project path — use both, they catch different
failure modes:

1. **`~/.claude.json` → `projects` object.** Keys are the literal, unambiguous absolute path of
   every project Claude Code has ever been run in on this machine (confirmed by direct
   inspection: 11 entries on this machine, e.g.
   `"/Users/tine/Documents/ai/figma-to-angular-v2": { ...lastSessionId, lastSessionModified,
   hasTrustDialogAccepted, ... }`). **This is the best orphan-detection signal**: for each key,
   `stat()` the path; if it doesn't exist (or exists but `.git` is gone / it's not a directory),
   the project is orphaned — its global session data under `~/.claude/projects/<sanitized>/` can
   be flagged for cleanup, and (per Claude Code's own `project purge` behavior) so can its entry
   in this very file, its `tasks/`/`debug/`/`file-history/` subtrees, and its lines in
   `history.jsonl`.

2. **`~/.claude/projects/<sanitized-name>/` directory name itself**, reverse-sanitized (strip
   leading `-`, replace `-` with `/`, prepend `/`). This is a **fallback only** — the
   sanitization (non-alphanumeric → `-`) is lossy for any path segment that legitimately contains
   a hyphen (e.g. `figma-to-angular-v2` vs `figma/to/angular/v2` are the same sanitized string
   modulo separators, and paths with literal dashes are ambiguous to reverse). Cross-check
   candidate reversed paths against signal #1 where possible; only fall back to directory-name
   reversal + `stat()` for sessions whose project path isn't (or is no longer) a key in
   `~/.claude.json` — that can happen if `~/.claude.json` itself was reset/migrated separately
   from the transcripts directory.

Neither signal distinguishes "repo deleted" from "repo moved" — both look identical (path no
longer exists). aikill should surface this as "project path no longer exists on disk" rather than
claim certainty about deletion vs. rename/move.

There is no equivalent signal in the *project-local* `.claude/` directory pointing back to
"this repo's canonical path" — a project-local `.claude/` is only ever found by aikill's own
filesystem walk, so orphan detection for project-local dirs isn't meaningful in the same way (if
aikill is walking a filesystem and finds `.claude/`, the parent repo is by definition still
there). The orphan-detection problem is specific to the *global* per-project session data whose
only link to a project is the path string recorded at session time.

## Practical sizing note

On the machine used for this research, `~/.claude/projects/-Users-tine-Documents-certifications-cca-f/`
alone held ~16 MB across 12 transcripts (largest single file ~10.9 MB) for one project — this is
representative of where aikill's biggest wins live: `projects/`, `file-history/`, and stale
`plugins/cache/` entries dominate total size, while the project-local `.claude/` directories are
comparatively tiny.

## Where docs are silent

- No documented mechanism to detect "this session's process is still running" other than the
  presence of a per-session file in `~/.claude/sessions/`, which the docs say Claude Code itself
  removes on clean exit and sweeps on next launch after a crash — so a stale file there is a weak
  "orphaned/crashed session" signal, not formally documented as such.
- No documented Linux `~/.config/claude` fallback or XDG compliance — confirmed absent by both
  observation (this machine uses `~/.claude` exclusively) and by the docs never mentioning
  XDG_CONFIG_HOME.
- Exact byte-for-byte Windows directory listing wasn't observable from this (macOS) session;
  Windows paths above are taken verbatim from the docs, which are explicit and specific enough
  (`%USERPROFILE%\.claude\...`) to be treated as reliable without independent verification.

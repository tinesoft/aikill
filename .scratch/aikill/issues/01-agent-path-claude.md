Type: research
Status: resolved

## Question

What on-disk paths does **Claude Code** use for config, cache, logs, and session/conversation
history, on macOS, Linux, and Windows? Specifically:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory (e.g. a `.claude/`-style folder dropped into a repo) — what lives in it,
  and does its presence/size differ from the global one?
- Where do session/conversation transcripts live, and how are they named (so age/size can be read
  without parsing content)?
- Any files/subpaths that must never be deleted (active credentials, `settings.json`-equivalents)
  vs. ones that are safely regenerable (caches, indexes) vs. ones the user probably wants to review
  before deleting (session history) — i.e. enough signal to assign each subpath a `Safe`/`Review`/
  `Keep` verdict per `design/README.md`'s `Risk` enum.
- Any signal usable for **orphan detection**: does a project-local config reference the repo it
  belongs to in a way that lets aikill tell the repo is gone (vs. the config being global)?

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full path table, session-naming details, and orphan-detection design are in
`.scratch/aikill/research/agent-path-claude.md`. Summary:

- **Two global roots**: `~/.claude/` (dir, `%USERPROFILE%\.claude` on Windows) and a sibling
  `~/.claude.json` (single file — app state, OAuth pointer, per-project trust/MCP config, caches).
  A `CLAUDE_CONFIG_DIR` env var relocates `~/.claude/` (and, on Linux/Windows, `.credentials.json`
  too) — check it before assuming the default path. No XDG fallback on Linux.
- **Credentials** (never delete): macOS → encrypted Keychain, service `"Claude Code-credentials"`
  (not a file at all); Linux → `~/.claude/.credentials.json` (mode 0600); Windows →
  `%USERPROFILE%\.claude\.credentials.json`.
- **Transcripts**: `~/.claude/projects/<project>/<session-id>.jsonl`, where `<project>` is the
  absolute working-dir path with non-alphanumeric chars replaced by `-` (confirmed both on disk
  and in docs) and `<session-id>` is a UUID. Sidecar `subagents/`, `tool-results/`, `memory/` per
  session. JSONL schema is explicitly internal/version-unstable per docs — treat as opaque, use
  size/mtime/line-count only. → **Review** (user's conversation history).
- **Project-local `.claude/`** (repo root) is small and almost entirely authored config
  (`settings.json` **Keep**, `settings.local.json` **Keep**, `agents/`, `rules/`, `skills/`,
  `agent-memory/`); it holds no transcripts and doesn't scale with usage — all the bulk lives in
  the global `~/.claude/projects/<sanitized-path>/` tree instead.
- **Safe-to-delete** (regenerable, Claude Code's own `cleanupPeriodDays` sweep — default 30 days —
  already deletes most of these on startup): `file-history/`, `plans/`, `debug/`, `paste-cache/`,
  `image-cache/`, `session-env/`, `tasks/`, `shell-snapshots/`, `feedback-bundles/`, legacy
  `todos/`/`statsig/`/`logs/`, `stats-cache.json`, `remote-settings.json`, `cache/`,
  `policy-limits.json`, `backups/` (rotates itself, keeps 5).
- **Never delete**: `~/.claude.json`, `~/.claude/settings.json`, `~/.claude/plugins/`,
  credentials (wherever they live per-OS), any `.claude/settings*.json` at a project root,
  `CLAUDE.md`/`CLAUDE.local.md`/`.mcp.json`.
- **Orphan detection**: `~/.claude.json`'s `projects` object keys are literal absolute paths of
  every project ever opened on this machine (verified: 11 real entries on this machine) — `stat()`
  each key; a missing path means that project's global session data
  (`~/.claude/projects/<sanitized>/`, its `tasks/`/`debug/`/`file-history/` entries, its lines in
  `history.jsonl`, its `~/.claude.json` entry) is orphaned. This mirrors exactly what Claude
  Code's own `claude project purge <path>` command deletes, which doubles as a reference
  implementation. A secondary, lossier fallback signal is reverse-sanitizing the
  `~/.claude/projects/<name>/` directory name itself, but literal hyphens in real paths make that
  ambiguous, so prefer the `~/.claude.json` keys. Project-local `.claude/` dirs have no reverse
  pointer to "canonical repo path" — orphan detection doesn't apply to them the same way, since
  aikill only finds them via a live filesystem walk.
- **Docs gaps** (called out explicitly, not guessed): no documented signal for "is this session's
  process still alive" beyond an undocumented-as-such stale file in `~/.claude/sessions/`; no
  Linux XDG path; Windows layout is doc-only, not independently verified on this machine.


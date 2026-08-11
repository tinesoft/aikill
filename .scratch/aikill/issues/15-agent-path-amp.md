Type: research
Status: resolved

## Question

What on-disk paths does **Amp** (Sourcegraph's CLI coding agent) use for config, cache, logs, and
session/thread history, on macOS, Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/thread transcript location and naming (Amp calls conversations "threads" — confirm
  whether that terminology maps to a distinct on-disk file per thread).
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at ampcode.com, changelogs, or the tool's own source/config-
loading code) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full findings: `.scratch/aikill/research/agent-path-amp.md`. No live Amp install was available on
the research machine, so everything below is sourced from `ampcode.com`'s official docs plus two
GitHub sources that read/reverse-engineer Amp's actual on-disk formats (`block/thread-manager-for-amp`
and `ben-vargas/ai-amp-cli`) — see the research file for per-row confidence tags.

- **Global config**: `~/.config/amp/settings.json[c]` (Windows: `%USERPROFILE%\.config\amp\settings.json`).
  **Keep.** Workspace override: `<repo>/.amp/settings.json[c]`, searched upward to repo root.
  Notable: Amp uses the *same* `~/.config/...` / `~/.local/share/...` dotfile layout on all three
  OSes (Windows just prefixes `%USERPROFILE%`) rather than switching to `AppData`/`Application
  Support` conventions — unlike the Electron-based agents researched in sibling tickets.
- **Credentials**: `~/.local/share/amp/secrets.json` (plaintext JSON, keyed `apiKey@{url}/`) —
  **Keep**, never delete. MCP OAuth tokens live separately at `~/.amp/oauth/` — **Keep**.
- **Threads = one JSON file per conversation**: `~/.local/share/amp/threads/T-<uuid>.json`,
  confirmed via `thread-manager`'s source (`THREADS_DIR = join(AMP_HOME, '.local','share','amp','threads')`).
  **Review**, not Safe/Keep — session history the user may want, but note threads are primarily
  server-side (synced to ampcode.com); the local file is a cache/mirror, recoverable via `amp
  threads export` if it was ever synced.
- **Cache directory and default log file path: docs-silent.** `AMP_LOG_FILE`/`AMP_MAX_LOG_FILE_SIZE`
  env vars exist (confirmed via bundle-extraction analysis) implying a default log sink, but no
  path is documented anywhere and none was found in the third-party source either.
- **Orphan-detection signal: strong.** Each thread JSON embeds the absolute workspace path as a
  `file://` URI at `env.initial.trees[0].uri` (plus a git remote URL at
  `env.initial.trees[0].repository.url`). If that parsed path no longer exists on disk, the
  thread's project is gone — a direct, per-thread orphan check aikill can implement by reading the
  JSON, no heuristics needed. Project-local files (`AGENTS.md`, `.amp/settings.json`,
  `.agents/skills|checks/`) need no separate orphan check — they die with the repo.
- Project-local: `AGENTS.md` (+ subdirectory-level copies, legacy `AGENT.md`/`CLAUDE.md` fallback),
  `.amp/plugins/`, `.agents/skills/` (current) / `.claude/skills/` (documented legacy fallback),
  `.agents/checks/` — all **Keep**, user-authored and meant to be committed.


Type: research
Status: resolved

## Question

What on-disk paths does **Factory Droid** (Factory AI's CLI agent, binary `droid`) use for config,
cache, logs, and session history, on macOS, Linux, and Windows? Same breakdown as the other agent
tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. `.factory/`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at docs.factory.ai, changelogs, or the tool's own config-
loading code if source is available) over blog posts. Where docs are silent, say so explicitly
rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-factory-droid.md`.

No `droid` install or usable source code was available (Factory-AI's only public "factory" GitHub
repo is confirmed empty at the git level). Findings are sourced directly from docs.factory.ai, with
one third-party docs-derived sandbox report used only for cross-checking.

- **Global config** (macOS/Linux `~/.factory/`, Windows `%USERPROFILE%\.factory\`): `settings.json`
  + `settings.local.json` (Keep), `hooks.json` (Keep), `mcp.json` (Keep, may hold secrets),
  `skills/<name>/SKILL.md` and `droids/<name>.md` and `commands/<name>.md` (Keep, user-authored),
  `specs/` and `docs/` (Review — spec-mode/Missions plan output, fallback location only),
  `worktrees/` (Review — real git worktrees), `logs/` (Safe — self-rotating since v0.148.0).
- **Session transcripts**: `~/.factory/projects/<project-id>/<session-id>.jsonl` (Review), confirmed
  via the official hooks-reference example `transcript_path`. **The `<project-id>` directory-naming
  scheme is undocumented** — docs elide it with `...` in their own example — so this is the one
  orphan-detection gap requiring a live install to resolve.
- **Project-local** (`<repo>/.factory/`): `settings.json`, `settings.local.json`, `mcp.json`,
  `hooks.json`, `skills/`, `droids/`, `docs/` (all Keep/Review as above); repo root also has
  `AGENTS.md` (Keep) and a deprecated `.droid.yaml` (Keep if present, legacy).
- **System/enterprise-managed** settings (`/Library/Application Support/Factory/settings.json`,
  `/etc/factory/settings.json`, `C:\Program Files\Factory\settings.json`) are out of aikill's scan
  scope — admin-deployed, machine-wide.
- **Orphan detection**: project-local `.factory/` needs no separate check (dies with the repo).
  `~/.factory/worktrees/<name>/` is a real git worktree, checkable via standard git worktree
  metadata. The global session-transcript path is **not currently resolvable** without a live
  install to reverse-engineer the `<project-id>` encoding — flagged as the top open question.
- Also flagged as unconfirmed/docs-silent: exact log filenames (sourced only from a secondary
  report), a `~/.factory/config.json` claim from low-quality secondary hits that contradicts the
  official docs (which put BYOK's `customModels` in `settings.json`), the OAuth keyring
  file-fallback path, and the Windows binary install location.


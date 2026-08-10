Type: research
Status: resolved

## Question

What on-disk paths does **Continue** (the open-source IDE extension) use for config, cache, logs,
and session/chat history, on macOS, Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory (Continue is known for a `~/.continue` directory —
  confirm exact contents/subpaths), and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-continue.md`. Sourced from `docs.continue.dev` plus
the `continuedev/continue` GitHub source (`core/util/paths.ts` and related config-loading modules),
which are authoritative — the docs site only documents `config.yaml` at the "one file in your home dir"
level and is silent on everything else below.

**Global** (`~/.continue` on macOS/Linux, `%USERPROFILE%\.continue` on Windows — identical across VS
Code, JetBrains and CLI since all three share one core path module; overridable via `CONTINUE_GLOBAL_DIR`):
`config.yaml`/`config.json`/`config.ts` (Keep — active config), `.env` (Keep — plaintext secrets, if the
user put any there; VS Code otherwise stores keys in OS keychain via `SecretStorage`), `.continuerc.json`,
`.continueignore`, `sharedConfig.json` (Keep — small settings), `agents/`, `rules/`, `prompts/` (Keep —
user-authored), `sessions/sessions.json` + `sessions/<uuid>.json` (Review — chat/agent transcripts),
`index/` (sqlite + `lancedb/` + autocomplete/docs caches — Safe, fully regenerable), `logs/` (Safe),
`dev_data/` (Safe — local telemetry), `.utils/`, `.configs/`, `.diffs/`, `.migrations/`, `.local`/`.staging`,
`out/config.js` (all Safe — scratch/cache/rebuildable).

**Project-local**: `<repo>/.continue/` (config.yaml, `rules/`, `prompts/`, `models/`, `context/`, `docs/`,
`mcpServers/`, `agents/` — Keep, user-authored, project-scoped) and a legacy root-level `.continuerules`
file. Also watch for colocated `**/rules.md` anywhere in the tree — that's tracked source content, not
agent output; never a deletion target. No project-local cache/log/index directory exists — all indexing
artifacts for every workspace live in the single global `~/.continue/index/`.

**Sessions**: one JSON file per session at `~/.continue/sessions/<uuid>.json`, indexed by
`sessions/sessions.json`. Sessions are stored **globally, not nested per project** (confirmed by an open
upstream issue, #9936, requesting per-workspace isolation as a future feature) — critically, each
`SessionMetadata` entry (and each session file) carries an explicit `workspaceDirectory: string` field
(source: `core/config/types.ts`, `extensions/cli/src/session.ts`), which is exactly the orphan-detection
signal: aikill can check whether that path (and/or its `.git`) still exists to flag a session as orphaned,
without needing directory nesting.

**Status caveat**: `continuedev/continue`'s README currently states the repo "is no longer actively
maintained and is read-only for all users" after a "Final 2.0.0 Release" — GitHub's `archived` flag is
still `false` and docs remain live, so none of the above paths are stale, but it raises the likelihood
users are uninstalling rather than adopting, i.e. good aikill-target material.


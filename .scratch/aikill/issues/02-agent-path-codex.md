Type: research
Status: resolved

## Question

What on-disk paths does **OpenAI Codex (CLI)** use for config, cache, logs, and session/conversation
history, on macOS, Linux, and Windows? Same breakdown as the Claude Code ticket:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full writeup: `.scratch/aikill/research/agent-path-codex.md`. Codex CLI was not locally installed, so
this is doc/source-derived (primary: `openai/codex` GitHub repo + OpenAI's Codex docs site, which now
redirects `developers.openai.com/codex/*` → `learn.chatgpt.com/docs/config-file/*`).

- **Everything lives under one root**, `CODEX_HOME` (default `~/.codex`, or `%USERPROFILE%\.codex` on
  Windows; overridable via the `CODEX_HOME` env var). Confirmed directly in
  `codex-rs/core/src/config/mod.rs`. No XDG split on Linux — that's an open feature request
  (#1980, #4407), not current behavior.
- **Keep** (never delete): `config.toml`, `auth.json` (credentials — sensitive), `<profile>.config.toml`,
  `AGENTS.md`/`AGENTS.override.md`, `hooks.json` — all under `$CODEX_HOME`, plus their project-local
  mirrors under `<repo>/.codex/`.
- **Review** (user data, ask first): `history.jsonl` (command-only log), `sessions/YYYY/MM/DD/rollout-*.jsonl[.zst]`
  (full transcripts — `codex resume` replays these), and `rules/*.rules` (learned command approvals).
- **Safe** (regenerable): `log/codex-tui.log` / `logs/codex-tui-<ts>.log` (docs state explicitly these
  "can be safely deleted"), and `state_5.sqlite`/`logs_2.sqlite` (a search index re-derived from the
  rollout files, not source of truth). Real-world issues show both can balloon (log to 67 GB, a single
  session `.jsonl` to 700 MB–2 GB) — good targets for aikill's value prop.
- **Project-local** footprint is small and config/rules-only: `<repo>/.codex/{config.toml,hooks.json,rules/}`,
  loaded only when the project is marked "trusted" in the *global* `~/.codex/config.toml`'s
  `[projects."<abs-path>"]` table. No project-local session/cache/log directory found in any source —
  all of that stays global, tagged with `cwd`/git metadata per session instead. `<repo>/AGENTS.md`
  (repo root, not inside `.codex/`) is a normal tracked file, out of scanner scope.
- **Orphan-detection signal — two, both pointing at the global tree**: (A) parse `~/.codex/config.toml`'s
  `[projects."<abs-path>"]` keys and check `Path::exists()` — cheap, structured, official. (B) each
  session rollout's first JSONL line (`SessionMeta`) reportedly records `cwd`, `git_sha`, `git_branch`,
  `git_origin_url` — read line 1 of each `rollout-*.jsonl` and test if `cwd` still exists, without
  parsing the full transcript. Signal B's field names come from a secondary source (DeepWiki's
  code-derived analysis, not a source quote I could fetch directly) and should be spot-checked against
  a real rollout file before implementation; it's corroborated by GH issue #22075 confirming Codex
  persists per-session "workspace root and cwd" metadata that can go stale.


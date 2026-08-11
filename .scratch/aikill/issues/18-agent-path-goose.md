Type: research
Status: resolved

## Question

What on-disk paths does **Goose** (Block's open-source CLI coding agent) use for config, cache,
logs, and session history, on macOS, Linux, and Windows? Goose is known for a YAML "recipe" format
under `.goose/recipes/` (per spec-kit's integration notes) — confirm whether that's project-local
or global, and what else lives alongside it. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at block.github.io/goose, the `block/goose` GitHub repo/source,
or changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-goose.md`.

Goose resolves all state through the Rust `etcetera` crate's `choose_app_strategy` (confirmed in
`crates/goose/src/config/paths.rs`), which uses the **XDG strategy on both macOS and Linux** (not
Apple-style `~/Library/Application Support/...`) and the Windows strategy on Windows:

- **macOS/Linux config**: `~/.config/goose/config.yaml`, plus `permission.yaml`, `secrets.yaml`
  (plaintext API keys only when no OS keyring is available), `permissions/tool_permissions.json`,
  `prompts/`, `.goosehints` (global hints), `settings.json`, and `recipes/` (global recipe library).
- **macOS/Linux data/sessions**: `~/.local/share/goose/sessions/sessions.db` (unified SQLite store,
  since v1.10.0; legacy per-session `.jsonl` files under the same directory are pre-migration and no
  longer managed by goose). Command history: `~/.config/goose/history.txt`.
- **macOS/Linux logs**: `~/.local/state/goose/logs/{cli,server}/YYYY-MM-DD/` (auto-purged by goose
  itself after 2 weeks) and `~/.local/state/goose/logs/llm_request.0-9.jsonl` (self-rotating).
- **Windows**: everything mirrors under `%APPDATA%\Block\goose\{config,data,logs}\...`.
- **`.goose/recipes/` (the ticket's core question)**: confirmed **dual-scope** — global at
  `~/.config/goose/recipes/` ("all projects and sessions") and project-local at
  `<project>/.goose/recipes/` ("only when working in that project"), with a documented discovery
  order (cwd → `$GOOSE_RECIPE_PATH` → global → local `.goose/recipes/` → optional GitHub repo via
  `$GOOSE_RECIPE_GITHUB_REPO`). Recipes are `.yaml`/`.json`, schema has `title`/`description`
  required, `instructions` and/or `prompt` required, plus optional `parameters`/`extensions`/
  `activities`/`settings`/`response`/`retry`/`sub_recipes`. Recommend **Review** risk (user-authored
  automation, not disposable cache).
- **Orphan detection**: `sessions.db` has a documented `working_dir` column per session (shown in an
  official example query) — checking whether that directory still exists is a clean, doc-confirmed
  per-session orphan signal, directly analogous to Codex's per-rollout `cwd` check. No equivalent of
  Codex's central `[projects."<path>"]` trust registry exists for Goose (confirmed absent from
  `config-files.md`/`environment-variables.md`/`paths.rs`) — docs are silent here, not just quiet.
- **Notable finding**: as of April 2026 Block donated Goose to the Agentic AI Foundation (Linux
  Foundation); repo moved `block/goose` → `aaif-goose/goose` and docs moved
  `block.github.io/goose` → `goose-docs.ai` (old guide URLs now 404). On-disk naming (`Block`/`goose`,
  `~/.config/goose`) is unaffected. Also found and flagged a genuine inconsistency in Goose's own
  docs: the `GOOSE_PATH_ROOT` env-var page's "default locations" table lists Apple-style macOS paths
  that are **not** actually the default (that table only applies once `GOOSE_PATH_ROOT` is set) —
  three other docs pages plus the `etcetera`-XDG behavior confirm the real default is `~/.config/goose`.

Goose was not installed in the research sandbox, so all of the above is doc/source-derived
(primary: `block/goose` repo docs + `paths.rs` source); recommend a spot-check against a real
install (`goose info -v`) before hard-coding these paths into the scanner.


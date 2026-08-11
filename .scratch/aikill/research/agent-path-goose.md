# Goose (Block / AAIF) — on-disk paths (config, cache, logs, sessions)

Research for `.scratch/aikill/issues/18-agent-path-goose.md`. Goose was not installed in the
research sandbox (`which goose` → not found, `~/.goose`, `~/.config/goose`,
`~/Library/Application Support/goose` all absent), so this is doc/source-derived, not directly
observed. Primary sources: the `block/goose` GitHub repo (`documentation/docs/guides/*.md` and
`crates/goose/src/config/paths.rs`), cross-checked against the current docs site.

**Project-move note (relevant to the ticket's premise):** as of April 2026, Block donated Goose to
the Agentic AI Foundation (AAIF) at the Linux Foundation. The repo now redirects
`block/goose` → `aaif-goose/goose`, and the docs site moved from `block.github.io/goose` (which
404s on direct guide URLs now) to **`goose-docs.ai`**. The GitHub raw content under
`block/goose`/`documentation/docs/guides/*.md` is still live and was used as the primary source
here since it's identical content and the redirect preserves history/blame. Product/binary/config
naming (`Block`/`goose`, `~/.config/goose`, etc.) is unchanged by the org move — Goose does not
appear to have rebranded on disk.

## 1. Path-resolution mechanism (confirmed from source)

`crates/goose/src/config/paths.rs` resolves every directory through the Rust `etcetera` crate's
`choose_app_strategy(AppStrategyArgs { top_level_domain: "Block", author: "Block", app_name: "goose" })`,
unless overridden by `GOOSE_PATH_ROOT` (see §6). `choose_app_strategy` (as opposed to etcetera's
"native" strategy) resolves to the **XDG strategy on both macOS and Linux**, and the Windows
strategy on Windows — confirmed via the `etcetera` crate docs/source (v0.11, pinned in Goose's
`Cargo.toml`). This is why Goose's macOS behavior differs from most GUI macOS apps (no
`~/Library/Application Support/...` for config) and matches the docs below.

A source comment on the `AppStrategyArgs` explicitly flags a **documented inconsistency worth
knowing about**: the `GOOSE_PATH_ROOT` section of `environment-variables.md` lists "Default
locations" as `~/Library/Application Support/Block/goose/` (macOS) / `~/.local/share/goose/`
(Linux) / `%APPDATA%\Block\goose\` (Windows) — but that table describes only what happens **if**
`GOOSE_PATH_ROOT` is set (it then gets `config/`, `data/`, `state/` subdirs appended), and is
misleadingly labeled. The *actual* unset-default paths (confirmed by three independent docs pages —
`config-files.md`, `logs.md`, `sessions/session-management.md` — plus the XDG behavior above) are
the `~/.config/goose`, `~/.local/share/goose`, `~/.local/state/goose` paths in the table below.
**Do not use the `~/Library/Application Support/Block/goose/` path as the macOS default** — it's
only reachable via `GOOSE_PATH_ROOT` or a legacy/pre-XDG-migration install (the source comment
mentions it only as a backwards-compat concern, not the current default).

## 2. Path table

| OS | Purpose | Path | Kind | Risk |
|---|---|---|---|---|
| macOS/Linux | Config root | `~/.config/goose/` | — | — |
| macOS/Linux | Primary config | `~/.config/goose/config.yaml` | Config | **Keep** |
| macOS/Linux | Runtime tool-permission decisions | `~/.config/goose/permission.yaml` | Config | **Keep** |
| macOS/Linux | Plaintext secrets (only when keyring unavailable/disabled) | `~/.config/goose/secrets.yaml` | Config | **Keep** (sensitive) |
| macOS/Linux | Auto-managed tool permissions | `~/.config/goose/permissions/tool_permissions.json` | Config | **Keep** |
| macOS/Linux | Custom prompt templates | `~/.config/goose/prompts/` | Config | **Keep** |
| macOS/Linux | Global recipe library | `~/.config/goose/recipes/*.yaml` | Config | **Review** (user-authored content, but easy to re-export/back up; treat like Claude's custom commands) |
| macOS/Linux | Global `.goosehints` (legacy hint file) | `~/.config/goose/.goosehints` | Config | **Keep** |
| macOS/Linux | Plugin settings | `~/.config/goose/settings.json` | Config | **Keep** |
| macOS/Linux | Shell/session command history | `~/.config/goose/history.txt` | Sessions | **Review** |
| macOS/Linux | Session transcripts (SQLite, v1.10.0+) | `~/.local/share/goose/sessions/sessions.db` | Sessions | **Review** |
| macOS/Linux | Legacy per-session transcripts (pre-1.10.0, orphaned by the DB migration but left on disk) | `~/.local/share/goose/sessions/*.jsonl` | Sessions | **Safe**-leaning **Review** (superseded data; goose no longer reads or manages these once migrated) |
| macOS/Linux | CLI logs | `~/.local/state/goose/logs/cli/YYYY-MM-DD/` | Logs | **Safe** (auto-purged by goose itself after 2 weeks) |
| macOS/Linux | Server (`goosed`) logs | `~/.local/state/goose/logs/server/YYYY-MM-DD/` | Logs | **Safe** (auto-purged after 2 weeks) |
| macOS/Linux | Raw LLM request/response logs | `~/.local/state/goose/logs/llm_request.0.jsonl` … `.9.jsonl` | Logs | **Safe** (self-rotating, 10-file cap; may contain prompt/response content, so still worth surfacing before mass-delete) |
| macOS/Linux | Extension-specific logs (structure varies per extension) | `~/.local/state/goose/logs/<extension-defined subdir>` | Logs | **Safe** |
| macOS (Desktop app only) | Desktop app's own operational log (not conversations) | `~/Library/Application Support/Goose/logs/main.log` | Logs | **Safe** |
| all (global) | Global skills | `~/.agents/skills/<name>/SKILL.md` | Config | **Keep** |
| all (global) | Global plugins (skills+hooks bundles) | `~/.agents/plugins/<plugin-name>/` | Config | **Keep** |
| Windows | Config root | `%APPDATA%\Block\goose\config\` | — | — |
| Windows | Primary config | `%APPDATA%\Block\goose\config\config.yaml` | Config | **Keep** |
| Windows | Command history | `%APPDATA%\Block\goose\data\history.txt` | Sessions | **Review** |
| Windows | Session transcripts (SQLite) | `%APPDATA%\Block\goose\data\sessions\sessions.db` | Sessions | **Review** |
| Windows | System logs (cli/server/llm_request, same structure as Unix) | `%APPDATA%\Block\goose\data\logs\` | Logs | **Safe** (auto-purged after 2 weeks, except llm_request rotation) |
| Windows | Desktop app log | `%APPDATA%\Block\goose\logs\main.log` | Logs | **Safe** |
| project-local | Local recipes | `<project>/.goose/recipes/*.yaml` | Config | **Review** |
| project-local | Legacy/back-compat skills location | `<project>/.goose/skills/` | Config | **Keep** |
| project-local | Modern project skills | `<project>/.agents/skills/<name>/SKILL.md` | Config | **Keep** |
| project-local | Project plugins | `<project>/.agents/plugins/<plugin-name>/` | Config | **Keep** |
| project-local | Project hint/instruction files (tracked source, not agent litter) | `<project>/AGENTS.md`, `<project>/.goosehints` (+ same names in any nested dir) | — | out of scope — tracked project file, same status as Codex's `AGENTS.md` |
| override | Root override for config/data/state | `$GOOSE_PATH_ROOT` (must be absolute; creates `config/`, `data/`, `state/`, `.agents/` subdirs under it) | — | — |

## 3. `.goose/recipes/` YAML format — confirmed answer to the ticket's core question

**It is dual-scope, not project-local-only**, and it's exactly as spec-kit's integration notes
implied but the ticket asked to confirm:

- **Global**: `~/.config/goose/recipes/` — "All projects and sessions" (`storing-recipes.md`,
  verbatim table).
- **Local/project**: `<cwd>/.goose/recipes/` — "Only when working in that project."
- Recipe discovery order (`goose recipe list`, confirmed in `storing-recipes.md`):
  1. current directory (`*.yaml`/`*.json`)
  2. `$GOOSE_RECIPE_PATH` (colon-separated on Unix, semicolon on Windows)
  3. `~/.config/goose/recipes/` (global)
  4. `./.goose/recipes/` (local)
  5. GitHub repo via `$GOOSE_RECIPE_GITHUB_REPO` (needs `gh` CLI authenticated)
- File format: `.yaml` (recommended, what the CLI writes) or `.json`. `.yml` is accepted by Desktop
  imports but **not supported by the CLI** — worth noting if aikill ever needs to distinguish
  "goose-writable" recipe files from ones only usable via Desktop.
- Recipe YAML schema (top-level keys, from `recipe-reference.md`): `title` (required), `description`
  (required), `instructions` and/or `prompt` (at least one required; `prompt` required for headless
  mode), `version` (optional, defaults `"1.0.0"`), `parameters[]`, `extensions[]`, `activities[]`
  (Desktop-only clickable bubbles), `settings{}` (provider/model overrides), `response{}` (structured
  output schema), `retry{}`, `sub_recipes[]`. Minimal example:
  ```yaml
  version: "1.0.0"
  title: "Example Recipe"
  description: "A sample recipe demonstrating the format"
  instructions: "Process {{ file_count }} files using {{ required_param }}"
  prompt: "Start processing with the provided parameters"
  parameters:
    - key: required_param
      input_type: string
      requirement: required
      description: "A required text parameter"
  extensions:
    - type: stdio
      name: codesearch
      cmd: uvx
      args: [mcp_codesearch@latest]
      timeout: 300
  settings:
    goose_provider: "anthropic"
    goose_model: "claude-sonnet-4-20250514"
  ```
- Recipes are user-authored automation, not agent-generated cache — closer in spirit to Claude
  Code's custom slash commands or Cursor's `.cursor/rules` than to a session transcript. Recommend
  **Review** risk (not Safe, not Keep) so aikill surfaces them but never bulk-deletes without
  confirmation; a user who's forgotten about an old project's `.goose/recipes/` folder may still
  want to keep specific recipes even if the project itself is gone.

## 4. Orphan-detection signal

Two independent signals, mirroring the pattern used for other agents in this project (see
`agent-path-codex.md` §"Recommendation for aikill"):

**Signal A — project-local `.goose/` directory vs. its containing project.** Because
`.goose/recipes/`, `.goose/skills/` (legacy), and the newer `.agents/skills/` /
`.agents/plugins/` are all created *inside* the project working directory (not registered in any
central manifest the way Codex records `[projects."<path>"]` trust entries in `config.toml`), aikill
has no built-in registry to consult — it must rely on the general "found a dotfolder whose parent
project directory shows no other recent activity / isn't a git repo / has no sibling source files"
heuristic already used for other project-local scanners in this codebase. **Docs do not describe any
central list of known project directories that goose maintains** (no equivalent of Codex's
`~/.codex/config.toml` `[projects.*]` table was found in `config-files.md`, `environment-variables.md`,
or `paths.rs`) — this is a case where the docs are silent, stated explicitly rather than guessed.

**Signal B — SQLite `sessions.db` `working_dir` column.** `session-management.md` documents that the
sessions database schema includes "Session metadata (ID, name, **working directory**, timestamps)"
and shows a direct example query:
```sql
sqlite3 ~/.local/share/goose/sessions/sessions.db \
  "SELECT id, description, working_dir FROM sessions WHERE working_dir LIKE '%project-name%';"
```
This is a strong, doc-confirmed signal: aikill can open `sessions.db` (read-only) and, for each
row, check whether `working_dir` still exists on disk. A session whose `working_dir` is gone is a
clean **orphaned-Review** flag — same posture as Codex's per-rollout `cwd` staleness check, but
better-sourced here since it's an explicit, named database column in first-party docs rather than
inferred from a GitHub issue title. Recommend querying `sessions.db` directly with a bundled SQLite
reader (it's the unified, current-format store post-1.10.0; the legacy `.jsonl` files predate this
column's reliability and should just be treated as unconditionally-orphaned leftovers once
`sessions.db` exists, per the "Legacy per-session transcripts" row in §2).

**Recommendation for aikill:** use Signal B as the primary, per-session orphan flag (cheap single
SQLite query, directly analogous to Codex's approach); there is no equivalent of Signal A (a
structured global project registry) for Goose, so skip building one and rely on the general
"parent directory looks abandoned" heuristic only as a fallback for the `.goose/recipes/` /
`.agents/skills/` local dirs themselves.

## 5. Secrets / keyring note (safety-relevant, not a path but affects "safe to delete")

Goose does **not** store provider API keys in `config.yaml`. Per `config-files.md`: keys go either
into the OS keyring (macOS Keychain, etc. — off-disk, not aikill's concern) or, when no keyring is
available (headless/CI/containers, or `GOOSE_DISABLE_KEYRING` set), into a **plaintext**
`~/.config/goose/secrets.yaml`. This file should be flagged **Keep**/sensitive if aikill ever
surfaces config-dir contents in a "what's inside" preview, same treatment as Codex's `auth.json`.

## 6. `$GOOSE_PATH_ROOT` override

Documented in `environment-variables.md` as a dev/test/CI override: "Override the root directory for
all goose data, config, and state files." Must be an absolute path (validated in `paths.rs`,
`validated_path_root`); when set, Goose creates `config/`, `data/`, `state/`, and `.agents/`
subdirectories directly under it, replacing *all* of §1's XDG-derived paths at once. Relevant for
aikill only as a "if this env var is set for a given install, the whole layout moves" caveat — same
category as Codex's `CODEX_HOME`.

## Sources

- https://github.com/block/goose (repo; redirects to `aaif-goose/goose` post the April 2026 AAIF donation, content unchanged)
- https://github.com/block/goose/blob/main/crates/goose/src/config/paths.rs (primary source — `Paths` struct, `choose_app_strategy` call, `GOOSE_PATH_ROOT` validation, the `.agents` subdir logic)
- https://github.com/block/goose/blob/main/documentation/docs/guides/config-files.md (config.yaml location table, `secrets.yaml`/`permission.yaml`/`prompts/` contents, keyring guidance)
- https://github.com/block/goose/blob/main/documentation/docs/guides/environment-variables.md (`GOOSE_PATH_ROOT`, `GOOSE_RECIPE_PATH`, `GOOSE_DISABLE_KEYRING`, `GOOSE_DISABLE_SESSION_NAMING`, `CONTEXT_FILE_NAMES`)
- https://github.com/block/goose/blob/main/documentation/docs/guides/logs.md (unified logging/session-storage overview: `history.txt`, `sessions.db`, `~/.local/state/goose/logs/{cli,server}/YYYY-MM-DD/`, `llm_request.*.jsonl` rotation, 2-week auto-purge, Desktop `main.log`)
- https://github.com/block/goose/blob/main/documentation/docs/guides/sessions/session-management.md (`sessions.db` schema incl. `working_dir` column, session ID format `YYYYMMDD_<COUNT>`, legacy `.jsonl` migration note)
- https://github.com/block/goose/blob/main/documentation/docs/guides/recipes/storing-recipes.md (global vs. local `.goose/recipes/` table, recipe discovery order, `goose recipe list` examples)
- https://github.com/block/goose/blob/main/documentation/docs/guides/recipes/recipe-reference.md (recipe YAML schema, field table, extensions sub-schema)
- https://github.com/block/goose/blob/main/documentation/docs/guides/recipes/subrecipes.md (`sub_recipes` field, `summon` extension auto-injection)
- https://github.com/block/goose/blob/main/documentation/docs/guides/context-engineering/using-goosehints.md (`.goosehints` global path `~/.config/goose/.goosehints`, local/nested project files, `AGENTS.md`/`CONTEXT_FILE_NAMES`)
- https://github.com/block/goose/blob/main/documentation/docs/guides/context-engineering/using-skills.md (`~/.agents/skills/`, `.agents/skills/`, plugin skills, back-compat with `.goose/skills/`, `.claude/skills/`)
- https://github.com/block/goose/blob/main/documentation/docs/guides/context-engineering/hooks.md (`~/.agents/plugins/`, `<project>/.agents/plugins/` for hook-bearing plugins)
- https://github.com/block/goose/blob/main/documentation/docs/guides/context-engineering/plugins.md (`~/.config/goose/settings.json` for `disabledPlugins`)
- https://github.com/block/goose/blob/main/documentation/docs/guides/goose-cli-commands.md (`goose info [-v]` shows config/session/log locations)
- https://goose-docs.ai/ (current docs site; homepage confirmed via `gh repo view block/goose --json homepageUrl`)
- https://goose-docs.ai/blog/2026/04/07/goose-moves-to-aaif/ (AAIF/Linux Foundation donation announcement — explains the `block/goose` → `aaif-goose/goose` and `block.github.io/goose` → `goose-docs.ai` moves)
- https://docs.rs/etcetera (crate docs — confirms `choose_app_strategy()` uses the XDG strategy on both Linux and macOS, Windows strategy on Windows; Goose pins `etcetera = "0.11"`)

## Open questions / where docs are silent

- No official doc or source file describes a central "known projects" registry analogous to Codex's
  `[projects."<path>"]` trust table in `config.toml` — confirmed absent from `config-files.md`,
  `environment-variables.md`, and `paths.rs`, not merely unmentioned in one page. If one exists it
  would likely live in `config.yaml` under an undocumented key; not verified against a live install
  since Goose wasn't available locally.
- Exact retention/cleanup story for `sessions.db` itself (does goose ever prune old rows, or does it
  grow unbounded like Codex's rollout directory?) is not addressed in any of the docs pages read —
  only the *log files* (`cli/`, `server/`) have a documented 2-week auto-purge; the session database
  is not mentioned as having any auto-cleanup.
- Whether `~/.config/goose/recipes/` and `<project>/.goose/recipes/` can contain subdirectories
  (nested categories) or are expected flat — `storing-recipes.md` only shows flat filename examples
  (`hello-world.yaml`, `job-finder.yaml`); not confirmed either way.
- Could not verify any of this against a live install (`goose` not present in the research sandbox);
  everything here is doc/source-derived. Recommend a quick spot-check with a real install (`goose
  info -v`) before hard-coding path literals into the scanner, per this project's convention.

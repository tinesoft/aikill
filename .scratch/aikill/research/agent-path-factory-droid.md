# Research: Factory Droid on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/22-agent-path-factory-droid.md`

## Method & sourcing notes

- **No local install available**: `droid` is not installed on this research machine (`which droid`,
  `command -v droid`, `~/.factory`, `~/.config/factory` all absent). All findings below come from
  **docs.factory.ai** (fetched directly) plus targeted web search, not direct filesystem inspection.
  Where a path could not be confirmed against an official doc page, it is flagged explicitly.
- **No usable source code**: `github.com/Factory-AI/factory` (the org's only public "factory" repo)
  is confirmed **empty** at the git level (`gh api repos/Factory-AI/factory/contents/` →
  `"This repository is empty."`, `size: 0`) despite having 9 open community-filed issues. `droid` is
  a closed-source binary (Bun-based single-executable-application, per changelog references to Bun
  GC/SEA builds) distributed via installer script / Homebrew / npm / Windows installer — there is no
  public source to read for config-loading logic.
- **Primary source used**: direct `WebFetch` of the following docs.factory.ai pages (all fetched and
  quoted below): `/droid-cli/settings`, `/droid-cli/cli-reference`, `/reference/cli-reference`,
  `/enterprise/hierarchical-settings-and-org-control`, `/harness/subagents`, `/cli/configuration/mcp`,
  `/cli/configuration/skills`, `/cli/configuration/agents-md`, `/cli/configuration/hooks-guide`,
  `/reference/hooks-reference`, `/droid-exec/overview`, `/cli/features/missions`,
  `/changelog/release-notes`.
- **One secondary source used for cross-checking, not as primary evidence**:
  [agent-safehouse.dev's Droid sandbox-analysis report](https://agent-safehouse.dev/docs/agent-investigations/droid)
  (dated 2026-02-12, itself explicitly derived "from public documentation only — no source code was
  available"). It independently reconstructed the same `~/.factory/` tree from a slightly older docs
  snapshot and added a few filenames (`droid-log-single.log`, `console.log`) that I could not find
  confirmed on any current docs.factory.ai page. Those are marked **[secondary, unconfirmed]** below
  — treat them as plausible, not certain.
- **Windows and Linux**: no dedicated per-OS docs page exists. The one place Windows is given
  explicitly is the settings-hierarchy path (`%USERPROFILE%\.factory\settings.json`) and the
  installer command. Everything else Windows/Linux-specific below is the documented
  cross-platform `~/.factory/...` path translated by convention (`%USERPROFILE%` for `~`), not a
  separately-confirmed Windows doc.

## Path table

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes, logs),
**Review** (session/conversation history the user may want to keep), **Keep** (live config,
credentials, anything matching a keep-list; never delete without `--force`).

### Global / per-user (macOS & Linux: `~/.factory/`; Windows: `%USERPROFILE%\.factory\`)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| User settings (model, autonomy, sounds, hooks, `customModels` for BYOK, `commandAllowlist`/`commandDenylist`) | `~/.factory/settings.json` | **Keep** | [docs: `/droid-cli/settings`, `/model-independence/byok` — created with defaults on first `droid` run or first `/settings` edit] |
| Local override, merges on top of `settings.json` | `~/.factory/settings.local.json` | **Keep** | [docs: `/droid-cli/settings`] |
| User-level hook definitions | `~/.factory/hooks.json` | **Keep** | [docs: `/cli/configuration/hooks-guide`] |
| User-level MCP server config (secrets belong here, *not* in the project-level file) | `~/.factory/mcp.json` | **Keep** — may hold API keys/headers | [docs: `/cli/configuration/mcp` — "User config (`~/.factory/mcp.json`) takes priority over project config"] |
| Personal repo-briefing override | `~/.factory/AGENTS.md` | **Keep** (user-authored) | [secondary — inferred from the project-level `AGENTS.md` doc pattern (`/cli/configuration/agents-md`) plus safehouse corroboration; not itself confirmed on an official page] |
| Personal skills | `~/.factory/skills/<name>/SKILL.md` | **Keep** (user-authored) | [docs: `/cli/configuration/skills`] |
| Personal custom subagents ("droids") | `~/.factory/droids/<name>.md` | **Keep** (user-authored; CLI writes `<name>.md`, lowercased/hyphenated) | [docs: `/harness/subagents`] |
| Personal custom slash commands (legacy — "now merged into skills") | `~/.factory/commands/<name>.md` | **Keep** (user-authored, but superseded feature) | [docs: `/droid-cli/settings` mentions the dir; "legacy" framing from safehouse, plausible given skills' stated role as successor] |
| Spec-mode plan output (configurable via `specSaveDir`) | `~/.factory/specs/` (used only when no project-level `.factory/` exists) | **Review** (agent-authored planning docs the user may want) | [docs: `/droid-cli/settings`] |
| Missions plan output fallback (used only when no project-level `.factory/` exists) | `~/.factory/docs/` | **Review** | [docs: `/cli/features/missions` — "plans are saved to `.factory/docs` inside the nearest project-level `.factory` directory. If none exists, the CLI falls back to `~/.factory/docs`"] |
| Git-worktree parent dir for the `-w/--worktree` exec feature (configurable via `worktreeDirectory`) | `~/.factory/worktrees/` | **Review** — contains real git worktrees (working trees with a branch, possibly uncommitted work); "clean worktrees are auto-removed on exit, dirty ones are preserved" | [docs: `/droid-cli/settings`, `/droid-exec/overview`] |
| CLI logs (rotation added v0.148.0, June 14 2026, "to avoid filling up disk space") | `~/.factory/logs/` | **Safe** | [docs: `/changelog/release-notes` confirms the directory's existence and self-pruning behavior; exact filenames below are unconfirmed] |
| Primary/console log files (exact names) | `~/.factory/logs/droid-log-single.log`, `~/.factory/logs/console.log` | **Safe** | [secondary, unconfirmed — named by agent-safehouse.dev, not found verbatim on any current docs.factory.ai page; treat filenames as best-guess, the parent `logs/` directory itself is confirmed] |
| **Session/conversation transcripts** | `~/.factory/projects/<project-id>/<session-id>.jsonl` | **Review** | [docs: `/reference/hooks-reference` — the hook-input JSON schema's example `transcript_path` is literally `"/Users/.../.factory/projects/.../session.jsonl"`, i.e. the docs themselves elide the exact `<project-id>` segment with `...`. The `.jsonl` (JSON-lines) format and the `<session-id>.jsonl` leaf are confirmed; the `<project-id>` directory-naming scheme is **not** documented anywhere found] |
| Example-only hook log destination (not created by default; only exists if a user wires up the documented example hook) | `~/.factory/bash-command-log.txt` | **Safe/N-A** — opt-in, user-configured | [docs: `/cli/configuration/hooks-guide` — literal example command `jq -r '.tool_input.command' >> ~/.factory/bash-command-log.txt`; do not assume this file exists on a typical install] |
| OAuth token storage | OS keychain/keyring; "file fallback" when keyring unavailable | **Keep** | [docs: safehouse summary of auth docs cites a `FACTORY_DISABLE_KEYRING` env var and a file fallback; **exact fallback file path is not documented anywhere found** — treat as unknown/unconfirmed] |
| Claude Code compatibility import (read-only, not owned by Droid) | `~/.claude/agents/`, `~/.claude/skills/` | **n/a — foreign to aikill's Droid adapter** | [secondary — Droid explicitly scans these for importable agents/skills per safehouse; not independently confirmed against an official doc page, but architecturally consistent with `/harness/subagents`' import framing] |

### System / enterprise-managed (outside `$HOME`, outside any project — **out of scope for aikill's scan roots**, listed for completeness only)

| OS | Path |
|---|---|
| macOS | `/Library/Application Support/Factory/settings.json` |
| Linux & WSL | `/etc/factory/settings.json` |
| Windows | `C:\Program Files\Factory\settings.json` |

[docs: `/enterprise/hierarchical-settings-and-org-control` — "when this file is present it is the
authoritative source for org-level settings on that machine"; corroborated by changelog v0.134.0,
"System-managed settings are now loaded from standard platform paths"]. These are admin-deployed,
machine-wide, and pre-authentication — aikill should never touch them regardless of Risk tier.

### Project-local (`<repo>/.factory/`, plus repo-root files outside `.factory/`)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Project settings (intended to be committed) | `<repo>/.factory/settings.json` | **Keep** | [docs: `/droid-cli/settings`, `/enterprise/hierarchical-settings-and-org-control`] |
| Local project override (intended **not** committed) | `<repo>/.factory/settings.local.json` | **Keep** | [docs: `/droid-cli/settings`] |
| Project hook definitions | `<repo>/.factory/hooks.json` (also a legacy `<repo>/.factory/hooks/` dir referenced once) | **Keep** | [docs: `/cli/configuration/hooks-guide`] |
| Project MCP server config (committed; docs explicitly warn never to put secrets here) | `<repo>/.factory/mcp.json` | **Keep** — "project servers cannot be removed via CLI/UI, must edit file directly" | [docs: `/cli/configuration/mcp`] |
| Team-shared skills | `<repo>/.factory/skills/<name>/SKILL.md` | **Keep** (user-authored, meant to be committed) | [docs: `/cli/configuration/skills`] |
| Project custom subagents | `<repo>/.factory/droids/<name>.md` | **Keep** — "when a project droid and personal droid share a name, the project definition wins" | [docs: `/harness/subagents`] |
| Nested/folder-level settings (monorepo sub-packages) | `<repo>/<subfolder>/.factory/` (same file shape as project level, one precedence step below project) | **Keep** | [docs: `/enterprise/hierarchical-settings-and-org-control`] |
| Spec-mode / Missions plan output (default location whenever a project-level `.factory/` exists) | `<repo>/.factory/docs/` | **Review** — agent-authored planning artifacts, may be committed intentionally | [docs: `/cli/features/missions`, `/droid-cli/settings`] |
| Compatibility skills-folder aliases | `<repo>/.agents/skills/**/SKILL.md`, `<repo>/.agent/skills/**/SKILL.md` | **Keep** | [docs: `/cli/configuration/skills`] |
| Repo-briefing file (Droid's equivalent of `CLAUDE.md`/system prompt) | `<repo>/AGENTS.md` | **Keep** | [docs: `/cli/configuration/agents-md` — "add AGENTS.md at the repository root... add nested files only where a package/app/service needs different rules", so nested `<repo>/<pkg>/AGENTS.md` is also valid] |
| Also recognized alongside `AGENTS.md` | `<repo>/CLAUDE.md` | **Keep** | [secondary — safehouse states Droid recognizes `CLAUDE.md` "alongside AGENTS.md for system reminders"; plausible given the explicit Claude-Code-compatibility framing elsewhere in the docs, but not independently confirmed on an official page] |
| Legacy project config format, explicitly deprecated | `<repo>/.droid.yaml` | **Keep** if present, but flag as legacy | [docs: `/droid-cli/settings` — "`.droid.yaml` was an older project configuration surface... should be replaced with `settings.json`, `settings.local.json`, `AGENTS.md`, MCP servers, hooks, and skills"] |

## Session/conversation transcript summary

Session transcripts are JSON-lines files at
`~/.factory/projects/<project-id>/<session-id>.jsonl` — this is a **global** location (under the
user's home directory), not project-local; a project only ever holds its own `.factory/` config, not
its own session history. This mirrors the pattern used by Claude Code (`~/.claude/projects/<encoded
cwd>/<session-id>.jsonl`) and several other agent CLIs researched in this ticket series.

The one documented example (`/reference/hooks-reference`'s hook-input JSON schema) gives
`transcript_path` as `"/Users/.../.factory/projects/.../session.jsonl"` — **the docs themselves elide
the `<project-id>` segment with an ellipsis**, meaning the exact encoding (sanitized absolute path?
hash? slug + hash, as Windsurf's undocumented `database/<hash>` uses?) is not published anywhere
found. `droid --debug` and the `/sessions` and `/rename`/`/favorite`/`/fork` slash commands all imply
sessions carry enough metadata to be listed and associated with a project in the UI, but no doc
describes the on-disk directory-naming algorithm.

Sessions can be resumed (`droid --resume [sessionId]` / `droid -r`, or `droid exec -s <id>`) or
forked (`droid --fork <sessionId>` / `/fork`), and there's a session-favorite feature (`/favorite`)
— none of which reveal the storage path, only the CLI-facing session-ID surface.

## Orphan-detection signal

**Not currently resolvable without a live install.** The single biggest gap in this research: the
`<project-id>` directory-naming scheme under `~/.factory/projects/` is undocumented, and no live
`droid` install was available on this research machine to reverse-engineer it empirically (unlike
this ticket series' Windsurf/Claude/Cursor research, which inspected real `workspaceStorage/<hash>`
or `projects/<path>` directories directly). **Recommendation for the aikill Droid adapter**: before
shipping orphan-detection for this path, get a real `~/.factory/projects/` tree from a machine with
`droid` installed and check whether the `<project-id>` segment is a plain sanitized absolute path
(directly checkable against the filesystem, the cheap case — this is what Claude Code does) or an
opaque hash (requiring either reverse-engineering the hash function or falling back to a
size/mtime-only heuristic, as this series' Windsurf research had to do for `~/.codeium/windsurf/database/<hash>/`).

**Likely usable once the naming scheme is confirmed**: hook payloads carry both `cwd` (absolute
project path) and `transcript_path` together at runtime (`/reference/hooks-reference`), which
strongly suggests the two are derivable from each other by the CLI's own logic — i.e. there probably
*is* a deterministic mapping, just not a published one.

**Reliable, no reverse-engineering needed**: project-local `<repo>/.factory/` (settings, MCP config,
skills, droids, hooks, spec/mission docs) needs no separate orphan check — it lives inside the
project directory itself, so if the repo is deleted, this state is already gone with it. Same for
`<repo>/AGENTS.md`, `<repo>/CLAUDE.md`, `<repo>/.droid.yaml`.

**Weak signal, but usable today**: `~/.factory/worktrees/<name>/` is a real git worktree, so aikill
can check it the same way any generic "stale git worktree" detector would — `git worktree list`
against the worktree's recorded parent repo (stored in the worktree's own `.git` file pointing back
at the origin repo's `.git/worktrees/<name>` administrative directory). If the parent repo no longer
exists, the worktree is definitively orphaned. This is generic git behavior, not Droid-specific
metadata, so it's a solid signal independent of anything Factory documents.

**No project association at all (by design)**: `~/.factory/droids/`, `~/.factory/skills/`,
`~/.factory/commands/`, `~/.factory/settings.json`, `~/.factory/mcp.json` are global/personal —
correctly out of scope for any per-project orphan check.

## Open questions / docs-silent areas

- **`<project-id>` encoding under `~/.factory/projects/`** — the single most important unresolved
  question for aikill's orphan detection on this adapter; see above. Needs a live install to answer.
- **Exact filenames inside `~/.factory/logs/`** (`droid-log-single.log`, `console.log`) are sourced
  only from a secondary (docs-derived, not source-derived) third-party report, not confirmed on any
  current docs.factory.ai page directly.
- **`config.json`**: several low-quality secondary hits (aggregated web-search summaries, one
  GitHub-issue-shaped citation that could not be verified — `Factory-AI/factory` only has 9 issues
  total, numbered nowhere near the #169/#787 cited by a search summarizer, so that citation is
  almost certainly a hallucinated/mismatched reference) suggested a `~/.factory/config.json` distinct
  from `settings.json`, possibly for BYOK model config. The **actual official docs consistently and
  only** describe BYOK's `customModels` array as living in `settings.json`
  (`/model-independence/byok`, `/droid-cli/settings`). Treat `config.json` as **unconfirmed — do not
  add it as a real path** until verified against a live install.
- **OAuth token file-fallback path** (used when the OS keyring is unavailable) is referenced by name
  (`FACTORY_DISABLE_KEYRING`) but its on-disk location is not documented anywhere found.
- **Windows install location for the `droid.exe` binary itself** is not documented — only the
  installer command (`irm https://app.factory.ai/cli/windows | iex`) is given; macOS/Linux at least
  document `~/.local/bin/droid` as the installer's target (and this is also what Factory's own
  GitHub Action uses: "Installs CLI to `$HOME/.local/bin/droid`"). The binary itself is out of scope
  for aikill regardless (it's the running program, not leftover state), but this means aikill cannot
  assume a specific Windows binary path when trying to detect "is Droid installed."
  Note this ticket already covers user *state* not the binary, so this is a minor gap.
  Additionally, no Windows-specific `AppData`/cache directory was found documented at all; Droid is a
  Bun-based single-binary CLI (not an Electron app like Windsurf/Cursor), so it likely has **no**
  separate OS-level cache directory (`~/Library/Caches/...`, `%LOCALAPPDATA%`) the way Electron
  editors do — everything appears to live under the one `~/.factory/` (or `%USERPROFILE%\.factory\`)
  tree. This could not be positively confirmed (absence-of-evidence), but no doc or secondary source
  anywhere mentioned a second cache location, which is itself a meaningfully different shape from
  the Windsurf/Cursor adapters in this same ticket series.
- No dedicated Linux XDG-override documentation was found (no evidence Droid honors
  `XDG_CONFIG_HOME`/`XDG_CACHE_HOME`); community uninstall notes describe deleting a flat
  `~/.factory` regardless of XDG variables, consistent with the fixed-`$HOME`-relative pattern also
  seen in this series' Windsurf/Codeium research, but this is inferred, not confirmed by an official
  Factory doc.

## Sources

- https://docs.factory.ai/droid-cli/settings — settings file hierarchy, `specSaveDir`,
  `worktreeDirectory` defaults, `.droid.yaml` deprecation note, global vs. project vs. local-override
  paths incl. explicit Windows `%USERPROFILE%\.factory\settings.json`
- https://docs.factory.ai/droid-cli/cli-reference and https://docs.factory.ai/reference/cli-reference
  — `--resume`/`-r`, `--fork`, `/sessions`, `/bug`, env vars (`FACTORY_API_KEY`,
  `FACTORY_DROID_AUTO_UPDATE_ENABLED`), confirms no on-disk session/log paths are given on these
  pages specifically
- https://docs.factory.ai/enterprise/hierarchical-settings-and-org-control — four-level settings
  hierarchy (org > folder > project > user), system-managed settings paths for macOS/Linux+WSL/Windows,
  hard-controls-vs-session-defaults precedence model
- https://docs.factory.ai/harness/subagents — custom droids (`droids/<name>.md`) storage, naming
  rules, project-wins-over-personal precedence
- https://docs.factory.ai/cli/configuration/mcp — `mcp.json` schema, user-vs-project precedence,
  explicit secrets-belong-in-user-config warning
- https://docs.factory.ai/cli/configuration/skills — skills directory paths (project, personal,
  folder-specific, and `.agents`/`.agent` compatibility aliases), `SKILL.md` naming rules
- https://docs.factory.ai/cli/configuration/agents-md — `AGENTS.md` location and authoring guidance
- https://docs.factory.ai/cli/configuration/hooks-guide — `hooks.json` locations (user + project),
  the literal `~/.factory/bash-command-log.txt` example hook command
- https://docs.factory.ai/reference/hooks-reference — hook-input JSON schema; the `transcript_path`
  example that confirms the `~/.factory/projects/.../session.jsonl` shape (and that the docs
  themselves elide the project-id segment)
- https://docs.factory.ai/droid-exec/overview — headless mode, `--cwd`, `-w/--worktree`,
  `--worktree-dir`, clean-vs-dirty worktree auto-removal
- https://docs.factory.ai/cli/features/missions — Missions plan-output fallback path
  (`.factory/docs` project-level, `~/.factory/docs` global fallback)
- https://docs.factory.ai/model-independence/byok — confirms `customModels` lives in `settings.json`,
  not a separate `config.json`
- https://docs.factory.ai/changelog/release-notes — v0.148.0 (2026-06-14) log rotation; v0.134.0
  (2026-05-26) system-managed settings from standard platform paths; v0.108.0 (2026-04-21) Missions
  files consolidated under `~/.factory`
- https://agent-safehouse.dev/docs/agent-investigations/droid — third-party, docs-derived (not
  source-derived) sandbox-analysis report; used only to cross-check the shape of the `~/.factory/`
  tree and to source the two unconfirmed log filenames, flagged as secondary throughout
- `gh api repos/Factory-AI/factory/contents/` and `gh api repos/Factory-AI/factory/issues` — used to
  confirm the org's public "factory" repo has no code (`"This repository is empty"`) and only 9 total
  issues, which debunks a search-summarizer citation of a `~/.factory/config.json`-related issue
  numbered #169/#787 that does not exist in the repo

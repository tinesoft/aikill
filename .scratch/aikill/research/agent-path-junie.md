# Research: Junie (JetBrains) on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/20-agent-path-junie.md`

## Method & sourcing notes

Junie is **not** a standalone application — it ships as part of the `ml-llm` plugin (marketplace
listing "Junie, the AI coding agent by JetBrains", plugin ID `com.intellij.ml.llm` / internal
codename **`matterhorn`**) bundled into IntelliJ-platform IDEs (IntelliJ IDEA, PyCharm, WebStorm,
GoLand, PhpStorm, RubyMine, RustRover, Rider, Android Studio, …), and also ships as a separate
**Junie CLI** binary with its own home directory. So "Junie's paths" are a Junie-specific subset of
each IDE's standard per-product JetBrains directories, plus a dedicated `~/.junie/` tree shared by
the IDE plugin and the CLI.

- **Primary source used directly**: IntelliJ IDEA is installed on this research machine (macOS),
  five product versions present (`IntelliJIdea2025.2`, `2025.3`, `2026.1`, `2026.2`, plus a
  `2024.1-backup`), with the `ml-llm` plugin (containing Junie) active in the two newest. Findings
  below marked **[verified]** were inspected directly on disk (`find`, `du`, log grep) rather than
  guessed from docs. Junie has not yet been used to run an actual coding task on this machine, so
  the *per-project* session/log structure below (`matterhorn/.matterhorn/...`) could not be
  verified locally — it is sourced from JetBrains' own privacy KB article plus a community log
  browser built specifically to parse it (`dmeehan1968/junie-explorer`), and is marked accordingly.
- **Docs**: `junie.jetbrains.com/docs/*` (official Junie docs site) and
  `jetbrains.com/help/idea/directories-used-by-the-ide-*` (official, product-agnostic JetBrains
  directory-convention doc — this is the canonical source the ticket asked to start from).
- **What's genuinely undocumented**: Junie's IDE-plugin *session/task log* on-disk format and the
  exact `.idea/*.xml` component name for project settings are not covered by any official page
  found; those are flagged explicitly below rather than guessed.

## Standard JetBrains per-product directories (the frame Junie's paths sit inside)

Per the official directory-conventions doc, every JetBrains IDE product (`<product><version>`,
e.g. `IntelliJIdea2026.2`) gets four separate directories per OS:

| Purpose | macOS | Linux | Windows |
|---|---|---|---|
| Config | `~/Library/Application Support/JetBrains/<product><version>/` | `~/.config/JetBrains/<product><version>/` | `%APPDATA%\JetBrains\<product><version>\` |
| System (index + most caches) | `~/Library/Caches/JetBrains/<product><version>/` | `~/.cache/JetBrains/<product><version>/` | `%LOCALAPPDATA%\JetBrains\<product><version>\` |
| Plugins | `~/Library/Application Support/JetBrains/<product><version>/plugins/` | `~/.local/share/JetBrains/<product><version>/` | `%APPDATA%\JetBrains\<product><version>\plugins\` |
| Logs | `~/Library/Logs/JetBrains/<product><version>/` | `~/.cache/JetBrains/<product><version>/log/` | `%LOCALAPPDATA%\JetBrains\<product><version>\log\` |

[docs: jetbrains.com/help/idea/directories-used-by-the-ide-to-store-settings-caches-plugins-and-logs.html]
— [verified] on this machine for macOS: all four directories exist for `IntelliJIdea2026.2`
(Config and Plugins share the same `Application Support/JetBrains/IntelliJIdea2026.2/` root, as
the table implies).

Junie contributes files inside these per-product directories (below), **plus** a separate
product-independent `~/.junie/` home directory shared across every JetBrains IDE and the Junie CLI.

## Path table

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes, logs),
**Review** (session/conversation history the user may want), **Keep** (live config/credentials,
never delete without `--force`).

### Global / per-user, inside the standard per-product directories

| OS | Purpose | Path | Verdict | Confidence |
|---|---|---|---|---|
| macOS | Junie bundled as part of the `ml-llm` plugin (not a separate top-level plugin dir) | `~/Library/Application Support/JetBrains/<product><version>/plugins/ml-llm/lib/modules/intellij.ml.llm.junie.*.jar` | **Safe** — reinstallable from Marketplace | [verified] |
| Linux | same, XDG plugins location | `~/.local/share/JetBrains/<product><version>/ml-llm/...` | **Safe** | [docs+inferred] |
| Windows | same | `%APPDATA%\JetBrains\<product><version>\plugins\ml-llm\...` | **Safe** | [docs+inferred] |
| macOS | Tiny per-IDE UI-state flag (whether the "Install Junie" nag badge was dismissed) | `~/Library/Application Support/JetBrains/<product><version>/options/InstallJunieHubActionManager.xml` | **Safe** — a few bytes, worst case the badge reappears | [verified — content: `<option name="wasBadgeRead" value="true"/>`] |
| Linux/Windows | same, standard `options/` subfolder of the Config dir | `~/.config/JetBrains/<product><version>/options/InstallJunieHubActionManager.xml` / `%APPDATA%\JetBrains\<product><version>\options\...` | **Safe** | [docs+inferred] |
| macOS | Per-project Junie/"matterhorn" task logs, event trace and issue/task chain — the closest thing to a session transcript for the **IDE plugin** (as opposed to the CLI) | `~/Library/Caches/JetBrains/<product><version>/projects/<Project Name>/matterhorn/.matterhorn/{events/<issueId> <taskId>-events.jsonl, issues/chain-<issueId>.json, issues/chain-<issueId>/task-<index>.json}` | **Review** — contains prompts, agent actions, and reasoning trajectories | [docs: JetBrains privacy KB article confirms `Library/Caches/JetBrains` holds "Project logs with issues, tasks, events, trajectories, and steps"; exact subtree from community tool `dmeehan1968/junie-explorer` (built specifically to parse this structure) — **not independently verified on this machine**, since no Junie task has run here yet] |
| Linux | same structure, System dir | `~/.cache/JetBrains/<product><version>/projects/<Project Name>/matterhorn/.matterhorn/...` | **Review** | [docs+inferred] |
| Windows | same structure, System dir | `%LOCALAPPDATA%\JetBrains\<product><version>\projects\<Project Name>\matterhorn\.matterhorn\...` | **Review** | [docs+inferred] |
| macOS | Junie telemetry/event outbox (undocumented purpose; name implies a queued-events-for-upload buffer) | `~/Library/Caches/JetBrains/<product><version>/junie-jcp-outbox/event-logs/` | **Safe** — telemetry-shaped, regenerable | [verified — directory exists (empty at inspection time); no official doc found explaining "jcp"] |
| Linux/Windows | same | `~/.cache/JetBrains/<product><version>/junie-jcp-outbox/...` / `%LOCALAPPDATA%\JetBrains\<product><version>\junie-jcp-outbox\...` | **Safe** | [inferred only] |
| macOS | Standard IDE log — contains Junie plugin-load lines and internal `matterhorn`-namespaced module diagnostics, but is not Junie-specific (whole-IDE `idea.log`) | `~/Library/Logs/JetBrains/<product><version>/idea.log` | **Safe** | [verified — grepped `junie`/`matterhorn` hits directly in this file] |
| Linux | same | `~/.cache/JetBrains/<product><version>/log/idea.log` | **Safe** | [docs+inferred] |
| Windows | same | `%LOCALAPPDATA%\JetBrains\<product><version>\log\idea.log` | **Safe** | [docs+inferred] |

### Global / per-user, product-independent `~/.junie/` home (shared by every IDE + the Junie CLI)

This directory is **not** under any `<product><version>` folder — it is a single shared home used
by the Junie CLI and, per the IDE-plugin doc, by the IDE plugin's global MCP config too.

| OS | Purpose | Path | Verdict | Confidence |
|---|---|---|---|---|
| macOS/Linux | Junie CLI global config (personal defaults for all projects) | `~/.junie/config.json` | **Keep** | [docs: junie.jetbrains.com/docs/junie-cli-configuration.html] |
| Windows | same | `%USERPROFILE%\.junie\config.json` | **Keep** | [docs+inferred] |
| macOS/Linux | Junie CLI user settings | `~/.junie/settings.json` | **Keep** | [docs — mentioned but not detailed] |
| macOS/Linux | Global personal/org-wide guidelines, applied to every project | `~/.junie/AGENTS.md` | **Keep** — user-authored | [docs: junie.jetbrains.com/docs/guidelines-and-memory.html] |
| Windows | same | `%USERPROFILE%\.junie\AGENTS.md` | **Keep** | [docs — explicit Windows path given] |
| macOS/Linux | Allowlist of shell commands/patterns Junie may run without asking | `~/.junie/allowlist.json` | **Keep** — encodes user trust decisions, not regenerable to the same state | [docs: junie.jetbrains.com/docs/junie-cli.html] |
| macOS/Linux | Global MCP server configuration (used by both IDE plugin and CLI) | `~/.junie/mcp/mcp.json` | **Keep** — may reference secrets/env vars for MCP servers | [docs: junie.jetbrains.com/docs/junie-ide-plugin.html — path confirmed **[verified]**: the empty `~/.junie/mcp/` directory exists on this machine (no MCP servers configured yet, so no `mcp.json` written)] |
| macOS/Linux | Authentication trust markers (one per project/parent-directory scope) | `~/.junie/trust/` | **Keep** — re-authenticating is a user-facing friction cost even though it's "just" cache | [docs: junie-cli-configuration.html] |
| macOS/Linux | Fallback auth-key file when OS secure storage (Keychain/Credential Manager/Secret Service) is unavailable (headless/containers) | `~/.junie/trust/authentication-key` (owner-only permissions) | **Keep** — literal credential material | [docs] |
| Windows | trust dir | `%USERPROFILE%\.junie\trust\` | **Keep** | [docs+inferred] |
| macOS/Linux | **Junie CLI session/conversation transcripts** — one folder per session | `~/.junie/sessions/<session-id>/{events.jsonl, transcript.md, subagents/}` | **Review** | [docs: junie.jetbrains.com/docs/junie-cli.html and slash-commands.html (`/history`, `/export`, Ctrl+O transcript view); retention: CLI keeps full context for **the last 10 sessions**, older ones pruned automatically] |
| Windows | same | `%USERPROFILE%\.junie\sessions\<session-id>\...` | **Review** | [docs+inferred] |

### Project-local

| OS (path is repo-relative, same on all OSes) | Purpose | Path | Verdict | Confidence |
|---|---|---|---|---|
| all | Preferred guidelines file (current format, `AGENTS.md` open standard) | `<repo>/.junie/AGENTS.md` | **Keep** — user-authored, meant to be committed | [docs: guidelines-and-memory.html — discovery order is `.junie/AGENTS.md` → root `AGENTS.md` → legacy `.junie/guidelines.md` or `.junie/guidelines/`] |
| all | Root-level fallback (no `.junie/` prefix) | `<repo>/AGENTS.md` | **Keep** | [docs] |
| all | Legacy guidelines format, still supported | `<repo>/.junie/guidelines.md` or `<repo>/.junie/guidelines/` | **Keep** | [docs] |
| all | Project-scoped config (team-shared, e.g. via VCS) | `<repo>/.junie/config.json` | **Keep** | [docs: junie-cli-configuration.html] |
| all | Project-level MCP server config | `<repo>/.junie/mcp/mcp.json` | **Keep** — may hold secrets/env references | [docs: junie-ide-plugin.html] |
| all | File-access restriction rules (gitignore syntax) | `<repo>/.aiignore` | **Keep** — user-authored security boundary | [docs: junie-ide-plugin.html, junie-plugin-project-settings.html] |
| all | IDE-plugin **project settings** (project path scope, guidelines-path override, enabled technologies, question frequency, semantic-indexing toggle) | somewhere in `<repo>/.idea/*.xml` | **Keep** (if it's the shared/committed kind) or **Review** (if it lands in the per-user, un-shared `.idea/workspace.xml`) | **docs-silent on the exact file/component name** — junie-plugin-project-settings.html documents *what* the settings are and confirms in general terms that IntelliJ project settings "are stored in `.xml` format together with other project files in the `.idea` directory," but does not name a `JunieProjectSettings`-style component or specific filename. No such component was found by search. Treat any `.idea/*.xml` file as **Keep** by aikill's general "don't touch `.idea/`" policy rather than trying to single out a Junie-specific file. |

## Session/conversation transcript summary

There are **two distinct, non-overlapping** session stores, because Junie ships as both an
IDE plugin and a standalone CLI:

1. **Junie CLI** (`junie` binary, incl. remote/terminal usage) — plain, mostly-readable files:
   `~/.junie/sessions/<session-id>/events.jsonl` (structured event log) plus a continuously-updated
   `transcript.md` written alongside it, and a `subagents/` folder for any sub-agent transcripts
   spawned during the session. Retention is **auto-pruned to the last 10 sessions** by the CLI
   itself — older session folders are already being cleaned up by Junie, which is a useful
   staleness/eligibility signal for aikill (folders beyond the 10 most recent by mtime that
   somehow survived, e.g. from a version that pruned differently, are unambiguously stale).
   [docs: junie.jetbrains.com/docs/junie-cli.html, slash-commands.html]
2. **Junie IDE plugin** (in-editor Junie panel) — per-project, binary-adjacent-but-actually-JSON
   logs under the *product's* System/Caches directory:
   `.../Caches/JetBrains/<product><version>/projects/<Project Name>/matterhorn/.matterhorn/events/<issueId> <taskId>-events.jsonl`
   plus `issues/chain-<issueId>.json` and `issues/chain-<issueId>/task-<index>.json` for
   issue/task-chain metadata and planning state. This is corroborated by (a) JetBrains' own privacy
   KB article confirming project logs with "issues, tasks, events, trajectories, and steps" live
   under `Library/Caches/JetBrains`, and (b) direct inspection of this machine's `idea.log`, which
   shows the Junie plugin's internal module namespace is literally `org.jetbrains.junie_$implicit`
   and its packaging codename is `matterhorn` — matching the community tool's directory names
   exactly. **Not independently verified against a live example** on this machine (no Junie task
   has been run here), so treat the exact key/field names as second-hand until confirmed.

Both stores are keyed differently for orphan-detection purposes — see below.

## Orphan-detection signal

**IDE-plugin per-project logs** (`.../projects/<Project Name>/matterhorn/.matterhorn/...`):
**weak signal only**. The directory is keyed by **project *name*, not an absolute path or hash**
(per the community tool's directory structure, `projects/<Project Name>/...`). A project name
alone is not unique or stable enough to reliably confirm the source repo is gone — a deleted repo
could share a name with an unrelated project, and a renamed/moved repo would orphan its logs
without the name changing to signal it. This is different from VS-Code-fork-style tools (Cursor,
Windsurf, etc.) which key workspace storage by an absolute-path-bearing `workspace.json` — no
equivalent per-project manifest naming the original filesystem path was found documented for
Junie's `matterhorn` tree. Until/unless such a manifest is found, aikill should treat these
directories as **global, cross-project cache** for orphan purposes (Safe to offer for cleanup based
on staleness/mtime) rather than claiming a definitive "repo is gone" verdict.

**Junie CLI sessions** (`~/.junie/sessions/<session-id>/`): **no orphan signal at all** — session
IDs are opaque and the docs found do not describe an embedded project-path field in
`events.jsonl`/`transcript.md`. aikill would need to grep the transcript/event contents for a
working-directory or repo-path mention to attempt project attribution; this is not a filesystem-level
signal and wasn't verified. Treat as global/unattributed **Review** items, gated by the CLI's own
10-session retention rather than aikill's orphan logic.

**Project-local `.junie/`, `AGENTS.md`, `.aiignore`, `.idea/*.xml`**: no separate orphan-detection
need — these live inside the project directory itself, so if the repo is gone, they're gone with
it. Nothing is left on disk to detect as "orphaned" on that side.

## Open questions / docs-silent areas

- The exact `.idea/*.xml` filename/component Junie's **project settings** (project path scope,
  guidelines-path override, enabled technologies, question frequency, semantic-indexing toggle) are
  persisted under is not documented anywhere found, and wasn't produced on this machine (no project
  has had Junie's project settings touched yet, only the plugin installed). aikill should treat
  `.idea/` uniformly as **Keep** rather than trying to isolate a Junie-specific sub-file.
- The IDE-plugin's per-project `matterhorn/.matterhorn/...` log tree could not be verified directly
  (no Junie task run on this research machine); the field/file names above come from a community
  log browser (`dmeehan1968/junie-explorer`) built specifically to read this structure, corroborated
  only indirectly (privacy KB article's general description + this machine's `idea.log` confirming
  the `matterhorn` codename and module namespace). Treat the exact filenames as second-hand.
  **`aikill` should verify this tree against a live post-task install before shipping a Junie
  adapter that targets specific filenames inside it** — right now only the *parent* path
  (`Caches/JetBrains/<product><version>/projects/<Project Name>/`) is doc-confirmed with
  confidence; the `matterhorn/.matterhorn/events|issues` subtree is not.
- `junie-jcp-outbox/event-logs/` — directory confirmed present on disk, but no official
  documentation of what "jcp" stands for or what triggers files to appear/clear from it was found.
  Treated as Safe (telemetry-shaped) on the strength of the name and location alone, not a doc.
- No official page enumerates a **Linux-specific** or **Windows-specific** Junie path beyond the
  generic JetBrains directory-convention substitution and the two docs that give an explicit
  Windows `%USERPROFILE%\.junie\...` path (`AGENTS.md`, and implicitly `config.json`/`sessions`
  by the same convention). All Linux/Windows rows above not backed by an explicit doc path are
  marked `[docs+inferred]` or `[inferred only]` and should be treated as best guesses.
- Semantic indexing (a per-project toggle mentioned in the project-settings docs) is presumed to
  reuse the IDE's existing shared index infrastructure under the product's System/Caches directory
  rather than a separate Junie-specific index directory, but no doc explicitly confirms this, and it
  wasn't independently verified (no such index has been built on this machine's projects).

## Sources

- https://www.jetbrains.com/help/idea/directories-used-by-the-ide-to-store-settings-caches-plugins-and-logs.html
  — canonical, product-agnostic JetBrains directory-convention doc (Config/System/Plugins/Logs ×
  macOS/Linux/Windows) that this whole research is layered on top of.
- https://junie.jetbrains.com/docs/junie-cli-configuration.html — `~/.junie/config.json` (user
  scope) vs. `<project>/.junie/config.json` (project scope), `~/.junie/trust/` and
  `~/.junie/trust/authentication-key` fallback, `~/.junie/settings.json` mention.
- https://junie.jetbrains.com/docs/junie-cli.html — `~/.junie/allowlist.json`, session
  `events.jsonl` / `transcript.md` / `subagents/` folder, `/history`, Ctrl+O transcript view,
  10-session retention.
- https://junie.jetbrains.com/docs/slash-commands.html — `/history`, `/export`, `/settings`
  transcript-view toggle, corroborates session storage under `~/.junie/sessions/`.
- https://junie.jetbrains.com/docs/guidelines-and-memory.html — guidelines discovery order
  (`.junie/AGENTS.md` → root `AGENTS.md` → legacy `.junie/guidelines.md`/`guidelines/`), global
  `~/.junie/AGENTS.md` / `%USERPROFILE%\.junie\AGENTS.md`, precedence/dedup rules.
- https://junie.jetbrains.com/docs/junie-ide-plugin.html — project `.junie/mcp/mcp.json` vs.
  global `~/.junie/mcp/mcp.json`, `.aiignore` (gitignore-syntax access restriction).
- https://junie.jetbrains.com/docs/junie-plugin-project-settings.html — project-settings fields
  (project path, guidelines path override, enabled technologies, question frequency, semantic
  indexing), default `.junie/guidelines.md`, `.aiignore`; confirms in general terms that project
  settings live in `.idea/*.xml` without naming the specific component.
- https://youtrack.jetbrains.com/articles/SUPPORT-A-659/AI-Assistant-data-privacy-storage-and-transmission-what-information-is-sent-to-the-cloud-and-how-it-is-stored
  — JetBrains KB article confirming `Library/Caches/JetBrains` holds per-project logs (issues,
  tasks, events, trajectories, steps) and raw JSON.
- https://youtrack.jetbrains.com/projects/JUNIE/issues/JUNIE-1662 and
  https://youtrack.jetbrains.com/projects/JUNIE/issues/JUNIE-3012 (referenced by the former) —
  history of the global-guidelines feature, confirms it shipped as `~/.junie/AGENTS.md` rather than
  the originally-requested `~/.junie/JUNIE.md`.
- https://github.com/dmeehan1968/junie-explorer — third-party/community log browser built
  specifically to parse Junie's per-project log tree; source for the
  `projects/<Project Name>/matterhorn/.matterhorn/{events,issues}/...` structure. Flagged
  throughout as secondary/unofficial and not independently verified on this machine.
- Direct inspection of a live JetBrains IntelliJ IDEA install on this research machine (macOS):
  `find`/`du`/`grep` against `~/Library/Application Support/JetBrains/`,
  `~/Library/Caches/JetBrains/`, `~/Library/Logs/JetBrains/`, and `~/.junie/` — primary source for
  every row marked **[verified]** above, including confirming the `ml-llm` plugin bundling, the
  `junie-jcp-outbox` directory's existence, the `InstallJunieHubActionManager.xml` options file, the
  `~/.junie/mcp/` directory's existence, and the `matterhorn` internal codename via `idea.log`.

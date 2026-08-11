# RovoDev CLI — on-disk config/cache/log/session paths

Researched for: `.scratch/aikill/issues/23-agent-path-rovodev.md`

Primary sources: official Atlassian Support docs for Rovo Dev CLI (`support.atlassian.com/rovo/docs/...`)
and the Atlassian CLI (`acli`) reference (`developer.atlassian.com/cloud/acli/...`), supplemented by
Atlassian's own engineering blog posts for the event-hooks feature and GitHub's `spec-kit` docs for the
integration behavior named in the ticket. RovoDev/`acli` were **not installed in the research environment**
(`which rovodev` / `which acli` both failed, `~/.rovodev` does not exist locally), so nothing below could be
verified by direct filesystem inspection or source-code reading — everything is doc-derived. Where the docs
were silent or a source was low-trust (community forum, marketing blog), that is called out explicitly rather
than presented as fact.

Docs consulted directly:
- [Manage Rovo Dev CLI settings](https://support.atlassian.com/rovo/docs/manage-rovo-dev-cli-settings/) — `config.yml`, `mcp.json`, `atlassian_local_overrides`, `logs/rovodev.log`.
- [Manage sessions in Rovo Dev CLI](https://support.atlassian.com/rovo/docs/manage-sessions-in-rovo-dev-cli/) — `sessions/`, `session_context.json`, `metadata.json`.
- [Save and reuse a prompt in Rovo Dev CLI](https://support.atlassian.com/rovo/docs/save-and-reuse-a-prompt-in-rovo-dev-cli/) — `prompts.yml` search order and format.
- [Extend Rovo Dev CLI with Agent Skills](https://support.atlassian.com/rovo/docs/extend-rovo-dev-cli-with-agent-skills/) — `skills/<name>/SKILL.md`, project vs. user precedence.
- [Use subagents in Rovo Dev CLI](https://support.atlassian.com/rovo/docs/use-subagents-in-rovo-dev-cli/) — `subagents/` directories.
- [Use memory in Rovo Dev CLI](https://support.atlassian.com/rovo/docs/use-memory-in-rovo-dev-cli/) — `AGENTS.md` / `AGENTS.local.md` memory files.
- [Connect to an MCP server in Rovo Dev CLI](https://support.atlassian.com/rovo/docs/connect-to-an-mcp-server-in-rovo-dev-cli/) — confirms `~/.rovodev/mcp.json` as the canonical MCP config path.
- [Rovo Dev CLI commands](https://support.atlassian.com/rovo/docs/rovo-dev-cli-commands/) — full command surface (`/hooks`, `/memory`, `/prompts`, `/subagents`, `/clear`, `/prune`, `/directories`, etc.).
- [Install and run Rovo Dev CLI on your device](https://support.atlassian.com/rovo/docs/install-and-run-rovo-dev-cli-on-your-device/) — auth flow; **silent** on install directory and OS-specific paths.
- [acli rovodev command reference](https://developer.atlassian.com/cloud/acli/reference/commands/rovodev/) — command surface only, no path detail.
- [Streamlining your Rovo Dev CLI workflow with event hooks](https://www.atlassian.com/blog/development/streamline-rovo-dev-cli-with-event-hooks) (Atlassian engineering blog) — hooks live in `config.yml`'s `eventHooks` section; a log file is referenced there but its path is not printed in the article.
- [Rovo Dev: Advanced agentic configuration (Bitbucket Cloud)](https://support.atlassian.com/bitbucket-cloud/docs/rovo-dev-advanced-agentic-configuration/) — documents the **CI/Pipe** flavor of RovoDev (`.rovodev/config.yaml`, `.rovodev/mcp.json`, `.rovodev/prompts/*.md` inside a Bitbucket Pipelines runner). This is a **different runtime** (ephemeral CI container, not a developer's machine) — included for completeness but out of scope for aikill, which cleans up a user's own disk.
- [GitHub spec-kit — Supported AI Coding Agent Integrations](https://github.github.io/spec-kit/reference/integrations.html) — confirms the ticket's premise: spec-kit's RovoDev integration generates `.rovodev/skills/`, prompt wrappers, and `prompts.yml`, invoked at runtime via `acli rovodev`, as **project-local** artifacts.
- [acli / atlassian-cli auth docs](https://developer.atlassian.com/cloud/acli/guides/how-to-get-started/) plus community references — `acli` itself (the umbrella CLI RovoDev rides on) keeps its **own**, separate profile store at `~/.config/acli/config.json` (XDG-style, not under `~/.rovodev/`).

## Big picture

RovoDev keeps almost everything under one root, **`~/.rovodev/`**, mirroring the pattern seen in other
CLI coding agents researched for this project (Gemini CLI's `~/.gemini/`, etc.) — one global directory
holding config, MCP settings, logs, saved prompts, skills, subagents, memory, and session transcripts, with
no separate OS-conventional cache/log directory (no `~/Library/Caches/...`, no `$XDG_CACHE_HOME`, no
`%LOCALAPPDATA%`). Every doc that states a path writes it as `~/.rovodev/...`, implying standard home-directory
resolution rather than per-OS special-folder APIs — consistent with `acli` being a single cross-platform Go
binary. **No official doc gives an explicit Windows-native path** (e.g. `%USERPROFILE%\.rovodev` or
`C:\Users\<user>\.rovodev`); this is inferred, not confirmed — see Open/unverified.

Project-local state lives under `<project>/.rovodev/` for config overrides, prompts, skills, subagents, and
instructions, **plus** two memory files at the project root itself (not inside `.rovodev/`): `AGENTS.md` and
`AGENTS.local.md`. Session/transcript data, by contrast, is **not** project-local — it lives entirely under
the global `~/.rovodev/sessions/`, scoped to "workspace" internally, the same global-root-with-project-keying
pattern seen in Gemini CLI and Claude Code. Docs describe this scoping only at the level of "each workspace
maintains its own sessions" — they do **not** publish the on-disk keying scheme (subdirectory-per-workspace,
hash, or a flat directory with a `workspace` field inside each `metadata.json`). This is the biggest
open question for orphan detection (see dedicated section below).

Separately, the broader `acli` umbrella tool (which RovoDev rides on top of, and which also drives
`acli jira`, `acli confluence`, `acli bitbucket`) keeps its **own** profile/credential store at
`~/.config/acli/config.json` — XDG-style, outside `~/.rovodev/` entirely. This is Atlassian-product
auth (Jira/Confluence/Bitbucket sites), not RovoDev-specific state; aikill should treat it as a **separate,
out-of-scope** tool config unless it wants to widen scope to "Atlassian CLI" generally.

## Global (`~/.rovodev/`) — path table

| Purpose | Path | Verdict | Notes |
|---|---|---|---|
| Main config | `~/.rovodev/config.yml` | **Keep** | YAML; sections include `agent`, `sessions`, `atlassianConnections`, `console`, `logging`, `mcp`, `toolPermissions`, `eventHooks`, `atlassianBillingSite`. Editable via `acli rovodev config` or `/config`. Custom location settable via `--config-file`. |
| MCP server config | `~/.rovodev/mcp.json` | **Keep** | Confirmed canonical path (docs elsewhere loosely reference a `mcpConfigPath` config key that defaults here — treat `mcp.json` as authoritative, the key name is not itself a second file). Editable via `acli rovodev mcp` or `/mcp`. |
| Local Atlassian overrides | `~/.rovodev/atlassian_local_overrides` | **Keep** | Path itself configurable via `localOverridePath` in `config.yml`. Holds local overrides for Atlassian (Jira/site) connections used by RovoDev. |
| Debug logs | `~/.rovodev/logs/rovodev.log` | **Safe** | Plain debug log, default location, regenerable. |
| Sessions root | `~/.rovodev/sessions/` | see below | Container for all conversation/session state, global root, scoped internally per workspace. |
| User memory | `~/.rovodev/AGENTS.md` | **Keep** | "User memory applies to all your Rovo Dev CLI sessions" — global instructions file, edited via `/memory user`. Legacy formats (`CLAUDE.md`, `codex.md`, `.cursorrules.md`) can be migrated into this via `/memory init`. |
| User skills | `~/.rovodev/skills/<name>/SKILL.md` (+ optional supporting files alongside) | **Keep** | User-authored, shared across all projects/workspaces. Precedence: built-in > user > project. |
| User subagents | `~/.rovodev/subagents/*.md` (YAML frontmatter + system prompt body) | **Keep** | "User-level subagents, available across all projects." |
| Global saved prompts | `~/.rovodev/prompts.yml` + referenced content markdown files (e.g. `~/.rovodev/my_custom_prompt.md`) | **Keep** | Lowest-priority tier in the prompt search order (see Prompts section) — still user-authored config, not ephemeral. |
| Global instructions | `~/.rovodev/instructions.yml` + referenced markdown files | **Keep** | Same category as prompts.yml — system-wide custom instructions. |

## Project-local (`<project>/.rovodev/` and project root)

| Purpose | Path | Verdict | Notes |
|---|---|---|---|
| Project config override | `<project>/.rovodev/config.yml` (also seen as `config.yaml` in the Bitbucket-pipe flavor) | **Review/Keep** | Per-repo override merged over the global config. If git-tracked (team-shared workflow config, as spec-kit's integration implies), aikill should treat like other agents' committed project config: not "leftover junk." |
| Project MCP config | `<project>/.rovodev/mcp.json` | **Review/Keep** | Same reasoning — often intentionally committed for a shared team MCP setup. |
| Project instructions | `<project>/.rovodev/instructions.yml` + markdown files | **Review/Keep** | Project-specific custom instructions; commonly committed. |
| Project saved prompts | `<project>/.rovodev/prompts.yml` + content markdown files | **Review/Keep** | This is exactly what spec-kit's RovoDev integration generates ("`.rovodev/skills/`, prompt wrappers, and `prompts.yml`"), i.e. checked-in SDD workflow tooling, not agent scratch state. |
| Project skills | `<project>/.rovodev/skills/<name>/SKILL.md` (also documented as `.agents/skills/<name>/` — an alternate/aliased root) | **Review/Keep** | Same spec-kit-generated category. Note the doc also mentions `.agents/skills/` and `~/.agents/skills/` as alternate paths RovoDev will discover — the `.agents/` convention is shared with other tools, so this directory might not be RovoDev-exclusive; aikill should attribute it to RovoDev only when other RovoDev markers are present in the same project. |
| Project subagents | `<project>/.rovodev/subagents/*.md` | **Review/Keep** | "Project-level subagents, available only in the current project." Likely committed for team-shared subagent roles. |
| Project memory | `<project>/AGENTS.md` (project root, **not** inside `.rovodev/`) | **Keep** | Standard shared project instructions, almost certainly git-tracked. |
| Project local memory | `<project>/AGENTS.local.md` (project root) | **Review** | Docs don't say whether this is meant to be gitignored, but the `.local` suffix convention (mirrors other tools' `*.local.*` = personal/untracked override) strongly suggests it usually isn't committed — treat as Review, more likely to be genuine personal leftover than `AGENTS.md`. |

**Scope note**, matching the pattern from other agents researched: aikill should not blanket-flag
`<project>/.rovodev/` as scannable junk the way it would a purely-ephemeral cache dir — most of what lives
there (config, prompts, skills, subagents, instructions) is exactly the kind of thing a team commits to the
repo as part of an SDD/agent-tooling setup (this is literally what the ticket's spec-kit integration
generates). `AGENTS.local.md` at the project root is the one piece in this section with a real "personal,
probably untracked" signal.

## Sessions / conversation transcripts (detail)

- Root: `~/.rovodev/sessions/` (global, not project-local).
- Per docs, each session comprises two files: **`session_context.json`** (full conversation history/context)
  and **`metadata.json`** (title, **workspace**, and fork information).
- "Each workspace maintains its own set of sessions, and sessions created in a workspace are only visible
  when working in that workspace" — confirming `metadata.json`'s `workspace` field is the tool's own
  workspace-scoping mechanism, and very likely aikill's best available orphan signal (see next section) —
  but the **docs do not show the literal JSON schema**, an example `metadata.json`, or the subdirectory
  naming convention under `sessions/` (flat with an internal `workspace` field vs. one subdirectory per
  workspace, keyed by absolute path / hash / slug). This was actively searched for (official docs, `acli`
  reference, and a community forum thread) and not found — treat this as **genuinely undocumented**, not an
  oversight in this research.
- Session lifecycle commands: `/new`, `/sessions new [title]`, `/sessions fork [title]`, `/sessions rename`,
  `/clear` (wipes current session's message history, irreversible), `/prune` (drops tool-call results to
  shrink token size while retaining context — **note**: multiple community forum reports describe `/prune`
  corrupting/emptying a session's transcript file; low-trust source, but worth flagging as a known
  session-file failure mode aikill might encounter as unusually-small/truncated `session_context.json`
  files).
- Resume via `acli rovodev run --restore [session-id]`, or `sessions.auto_restore: true` in `config.yml` to
  auto-resume the last session automatically.
- No documented automatic retention/expiry policy for old sessions (unlike Gemini CLI's 30-day
  `sessionRetention` default) — nothing in the docs suggests RovoDev prunes its own session history over
  time, so stale sessions likely accumulate indefinitely until a user manually deletes them or runs
  `/clear`/`/prune`. This makes RovoDev sessions a good aikill target on staleness (mtime) grounds.

## Orphan-detection signal

Weaker/less certain than some other agents researched (e.g. Gemini CLI, which ships an explicit
`projects.json` path registry): RovoDev's own docs describe workspace-scoping only at the UX level
("sessions created in a workspace are only visible when working in that workspace"), not at the
storage-schema level.

Best available signal, with confidence caveats:

1. **`metadata.json`'s `workspace` field** (per `session metadata like title, workspace, and fork
   information`) is very likely to hold either an absolute workspace/project path or a workspace
   identifier that resolves to one. If aikill can read this field, it can `stat()` the referenced path per
   session and flag sessions whose workspace no longer exists on disk as orphaned/safe-to-review. **This is
   an inference from doc prose, not a confirmed field name or schema** — verify by installing RovoDev,
   creating a session, and inspecting the actual JSON before shipping this as an aikill adapter's primary
   orphan check.
2. No equivalent of Gemini CLI's centralized `projects.json` registry (a single file mapping every known
   absolute project path → its storage key) was found in any RovoDev doc. If `sessions/` turns out to be
   flat (all sessions in one directory, disambiguated only by the internal `workspace` field rather than by
   directory nesting), aikill would need to open every `metadata.json` to build its own reverse map — more
   I/O than Gemini's single-file read, but still tractable.
3. Project-local `.rovodev/` directories (config, prompts, skills, subagents) carry no separate orphan
   marker at all in the docs — for these, aikill's only signal is "does `<project>/` still exist," i.e. the
   generic project-root-existence check used for any project-local agent directory, no RovoDev-specific
   registry to cross-check against.
4. **Practical implication for aikill**: treat RovoDev's orphan-detection support as **weaker than
   Gemini CLI's, comparable to agents with no explicit registry at all**, until direct source inspection
   (RovoDev/acli is closed-source as far as this research found — no public GitHub repo with the CLI's own
   Rust/Go/TS source was located, unlike Gemini CLI's fully open `google-gemini/gemini-cli`) or hands-on
   installation confirms the `metadata.json` schema.

## Windows / macOS / Linux differences summary

| Aspect | macOS | Linux | Windows |
|---|---|---|---|
| Global root | `~/.rovodev/` | same | **not explicitly confirmed by docs** — inferred `%USERPROFILE%\.rovodev\` (i.e. `C:\Users\<user>\.rovodev\`) by analogy with every other cross-platform CLI agent researched and the absence of any XDG/special-folder path in any RovoDev doc |
| `acli` binary install | Homebrew / direct download per Atlassian's ACLI install guide (guide content not fetched in this pass) | same pattern, package-manager or direct download | PowerShell `Invoke-WebRequest` download of `acli.exe` to a user-chosen directory (seen in a third-party install walkthrough, not the official doc directly) |
| acli's own profile/auth store (separate from `~/.rovodev/`) | `~/.config/acli/config.json` | same | not confirmed; XDG-style path is unusual on Windows, likely `%APPDATA%\acli\config.json` by convention but **unverified** |

System/all-users config equivalents (à la Gemini CLI's `/etc/gemini-cli/` or Windows `ProgramData`) were not
found in any RovoDev doc — no evidence RovoDev has an admin-scope config tier at all; everything documented
is per-user.

## Answer to the ticket's specific questions

- **Global config/settings dir**: `~/.rovodev/` (all platforms by convention; Windows path not literally
  confirmed by docs — see table above). Holds `config.yml`, `mcp.json`, `atlassian_local_overrides`,
  `logs/rovodev.log`, `sessions/`, `AGENTS.md`, `skills/`, `subagents/`, `prompts.yml`, `instructions.yml`.
- **Cache/log dirs if separate**: not separate — `~/.rovodev/logs/rovodev.log` lives inside the same root.
  No dedicated "cache" concept/command (no `rovodev cache clear` equivalent found) beyond sessions and logs.
- **Project-local dir**: yes, confirmed — `<project>/.rovodev/` for config override, MCP override, prompts,
  instructions, skills, and subagents, **plus** `AGENTS.md`/`AGENTS.local.md` directly at the project root
  (sibling to `.rovodev/`, not inside it). Confirms the ticket's premise: spec-kit's RovoDev integration
  generates `.rovodev/skills/`, prompt wrappers, and `prompts.yml` as **project-local**, git-shareable
  artifacts (per spec-kit's own integrations doc) — not ephemeral agent scratch state. These should be
  Review/Keep, not treated as deletable leftovers, unless clearly untracked.
- **Session/transcript location + naming**: global only — `~/.rovodev/sessions/`, `session_context.json` +
  `metadata.json` per session, scoped internally to a "workspace" via a field in `metadata.json` whose exact
  schema is undocumented.
- **Safe/Review/Keep**: `logs/rovodev.log` is Safe. Session transcripts (`sessions/**`) are Review (user
  conversation history, may be wanted, but RovoDev has no built-in retention policy so these can grow
  unbounded — good staleness-based Review candidate). Everything else — `config.yml`, `mcp.json`,
  `atlassian_local_overrides`, `AGENTS.md`, `skills/`, `subagents/`, `prompts.yml`, `instructions.yml`,
  project-local `.rovodev/**` — is Keep or Review/Keep, since it's user- or team-authored configuration, not
  regenerable cache.
- **Orphan-detection signal**: weak/unconfirmed compared to agents with an explicit path registry (e.g.
  Gemini CLI's `projects.json`). Best candidate is the `workspace` field inside each session's
  `metadata.json`, but its schema was not found in any official doc and must be verified against a real
  installation before an aikill adapter relies on it. No equivalent of a global registry file was found.

## Open / unverified

- Exact on-disk keying of `~/.rovodev/sessions/` (per-workspace subdirectories vs. flat with an internal
  field) — actively searched, not documented anywhere found, including a community forum thread that
  discussed the sessions folder without ever showing its internal layout.
- Literal `metadata.json` schema/field names (only paraphrased in docs as "title, workspace, and fork
  information").
- Windows-native path form (`%USERPROFILE%\.rovodev` assumed by analogy, not stated in any doc found).
- `acli`'s own Windows profile-store path (`%APPDATA%\acli\config.json` assumed by convention, not
  confirmed).
- Exact location of the event-hooks execution log referenced by the Atlassian engineering blog post on
  event hooks — the article says it's "listed under the `eventHooks` section" of `/config`, but does not
  print the path; presumably a file under `~/.rovodev/logs/` or configurable via a hooks-specific config
  key, but this is a guess, not a documented fact.
- Community forum posts (low-trust, not corroborated in any official doc) reference a `.rovo` folder
  (distinct from `.rovodev`) in the context of manual cleanup — this may be user confusion with a
  differently-named tool/typo rather than a real RovoDev path; **do not** encode `.rovo` as a RovoDev path
  in aikill without independent confirmation.
- Whether `AGENTS.local.md` is conventionally gitignored — inferred from the `.local` naming convention
  used elsewhere in the ecosystem, not stated by RovoDev's own docs.
- RovoDev/`acli` appear to be closed-source (no public GitHub repo with the CLI's own implementation was
  located during this research, unlike e.g. Gemini CLI), so none of the above can be cross-checked against
  source the way other agent-path research files in this project were able to.

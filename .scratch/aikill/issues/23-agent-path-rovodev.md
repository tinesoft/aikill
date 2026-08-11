Type: research
Status: resolved

## Question

What on-disk paths does **RovoDev** (Atlassian's CLI coding agent) use for config, cache, logs, and
session history, on macOS, Linux, and Windows? Spec-kit's integration notes mention it generates
`.rovodev/skills/`, prompt wrappers, and a `prompts.yml` — confirm whether these are project-local
or global, and what else (session/cache/log state) lives alongside them. Same breakdown as the
other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official Atlassian/RovoDev docs, changelogs, or the tool's own config-loading
code if source is available) over blog posts. Where docs are silent, say so explicitly rather than
guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-rovodev.md`

RovoDev (not installed locally; researched entirely from Atlassian's official docs, since RovoDev/`acli`
appear closed-source — no public source repo found) keeps almost everything under one global root,
**`~/.rovodev/`**: `config.yml` (main config), `mcp.json` (MCP servers), `atlassian_local_overrides`,
`logs/rovodev.log`, `sessions/` (global, workspace-scoped transcripts), `AGENTS.md` (user memory),
`skills/<name>/SKILL.md`, `subagents/*.md`, and `prompts.yml`/`instructions.yml` + their referenced markdown
files. There is no separate OS-conventional cache/log directory; docs never show a path outside `~/.rovodev/`.

The ticket's premise about spec-kit is confirmed: spec-kit's RovoDev integration generates
`<project>/.rovodev/skills/`, prompt wrappers, and `<project>/.rovodev/prompts.yml` as **project-local**,
git-shareable SDD-workflow artifacts (dispatched via `acli rovodev`) — plus a *separate* pair of memory files
directly at the project root, `AGENTS.md` and `AGENTS.local.md` (sibling to `.rovodev/`, not inside it).
These are Review/Keep, not agent scratch junk: most of `<project>/.rovodev/**` is intended to be committed.

Sessions (`session_context.json` + `metadata.json` per session) live only globally under
`~/.rovodev/sessions/`, scoped internally via a `workspace` field in each `metadata.json` — but the docs
never publish that field's exact schema or the directory's on-disk keying scheme (flat vs.
per-workspace-subdir), so **orphan detection is weaker/unconfirmed** here compared to e.g. Gemini CLI's
explicit `projects.json` registry. No built-in session retention policy was found either, so stale sessions
likely accumulate indefinitely — a good staleness (mtime) signal for aikill regardless of the orphan-check gap.

Windows-native paths (e.g. `%USERPROFILE%\.rovodev`) are inferred by analogy with other cross-platform CLI
agents, not literally confirmed in any doc — flagged as unverified, along with several other open items
(exact `metadata.json` schema, `AGENTS.local.md` gitignore convention, event-hooks log path). See the
research file's "Open / unverified" section for the full list.


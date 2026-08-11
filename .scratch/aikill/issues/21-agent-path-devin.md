Type: research
Status: resolved

## Question

What on-disk paths does **Devin for Terminal** (Cognition's CLI coding agent) use for config,
cache, logs, and session history, on macOS, Linux, and Windows? Note: the Windsurf research ticket
already found that Cognition (Devin's maker, which acquired Windsurf in 2025) is folding
`.windsurf/rules/` into a new preferred `.devin/rules/` location — cross-check whether Devin for
Terminal's own config overlaps with or is fully independent of that. Same breakdown as the other
agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. `.devin/`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at docs.devin.ai, changelogs, or the tool's own config-loading
code if source is available) over blog posts. Where docs are silent, say so explicitly rather than
guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-devin.md`. No local install was available;
findings are sourced directly from docs.devin.ai pages (fetched, not just search snippets) plus one
changelog entry.

**Devin for Terminal is a separate product from Devin Desktop/Windsurf**, with fully independent
global storage. It uses XDG-style paths uniformly on macOS *and* Linux (not Apple's `Application
Support` convention): config/MCP at `~/.config/devin/config.json` and `mcp_config.json`, global
rules split across `~/.config/devin/AGENTS.md` *and* a separate `~/.devin/rules/*.md` +
`~/.devin/global_rules.md` root, global skills at `~/.config/devin/skills/`, a data directory at
`~/.local/share/devin/cli/` (only its `logs/devin_<ts>_<pid>.log(.gz)` subpath is documented — the
session-storage format inside it is not), and a cache dir at `~/.cache/devin/` (contents
undocumented). Windows mirrors this under `%APPDATA%\devin\...`. A March 2026 changelog entry
renamed the whole tree from `cognition/` → `devin/` (old paths are now compat symlinks) and
`.cognition/` → `.devin/` project dirs (old name still read with a deprecation warning).

Project-local: `.devin/config.json` (+ `.local.json` gitignored variant), `.devin/mcp_config.json`
(+ `.local.json`), `.devin/rules/*.md`, `.devin/global_rules.md`, `.devin/skills/`, and
`AGENTS.md`/`AGENT.md`/`AGENTS.local.md`/`CLAUDE.md`/`.windsurfrules` at the project root — all
**Keep**. Devin CLI also has a read-only `read_config_from` importer for Cursor/Windsurf/Claude
Code project files; those paths belong to their own adapters, not a Devin adapter.

**Cross-check vs. the Windsurf ticket**: `.devin/rules/*.md` is a *genuinely shared* path, not just
shared naming — both Devin Desktop and Devin CLI docs name the identical path as their preferred
project rules location, and Devin CLI's skills doc explicitly treats `.devin/skills/` and
`.windsurf/skills/` as equivalent. A project's `.devin/` dir can't be attributed to one tool vs. the
other from the path alone; global storage, however, has zero overlap (`~/.config/devin/` /
`~/.devin/` / `~/.local/share/devin/` / `~/.cache/devin/` vs. Windsurf's `~/.codeium/windsurf/`).

**Landmine found**: an unaffiliated third-party PyPI package also called `devin-cli` defaults to
writing the *same* `~/.config/devin/config.json` path as the official tool. aikill should sniff
file contents (official keys: `agent.model`, `permissions`, `mcpServers`, `sandbox.*`) rather than
trust the path alone to confirm it's Cognition's product.

**Orphan detection**: sessions are scoped per working directory (`devin -c`/`-r`, `/ls --all`,
`/rm-session <id>`), which implies a project-path-to-session mapping exists somewhere in the data
dir — but docs never describe that file's format or location, so this can't be implemented from
docs alone. Needs a real install to confirm (unlike the Windsurf ticket, no install was available
here). Until confirmed: session data is **Review**, staleness by mtime only, no orphan check.


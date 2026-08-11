Type: research
Status: resolved

## Question

What on-disk paths does **Junie** (JetBrains' AI coding agent, built into IntelliJ/JetBrains IDEs)
use for config, cache, logs, and session history, on macOS, Linux, and Windows? Junie is IDE-based
(a JetBrains plugin/feature, not standalone), so look at JetBrains' standard per-product config/
cache/system directory conventions (`~/.config/JetBrains/<Product><Version>/`,
`~/Library/Application Support/JetBrains/...`, `~/.cache/JetBrains/...` on Linux, plus the Windows
equivalents) and find what's Junie-specific within them. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. under `.idea/`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at jetbrains.com/junie, JetBrains' plugin documentation, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full findings: [`research/agent-path-junie.md`](../research/agent-path-junie.md). Researched
primarily against `junie.jetbrains.com/docs/*` and JetBrains' official directory-conventions doc,
cross-checked directly against a live IntelliJ IDEA install on this machine (macOS) — Junie ships
as part of the `ml-llm` plugin (internal codename **`matterhorn`**), not as a standalone product, so
its files live inside the standard per-product JetBrains Config/System(Cache)/Plugins/Logs
directories (`~/Library/Application Support|Caches|Logs/JetBrains/<product><version>/` on macOS,
`~/.config` + `~/.cache` on Linux, `%APPDATA%` + `%LOCALAPPDATA%` on Windows), **plus** a separate,
product-independent `~/.junie/` home directory shared by every JetBrains IDE and by the standalone
Junie CLI.

**Global**: inside each product's dirs — Junie's jars under `plugins/ml-llm/lib/modules/` (**Safe**,
reinstallable), a tiny `options/InstallJunieHubActionManager.xml` badge-read flag (**Safe**), and
per-project task logs at `.../Caches/JetBrains/<product><version>/projects/<Project Name>/matterhorn/.matterhorn/{events,issues}/...`
(**Review** — prompts/agent actions/trajectories; path confirmed by JetBrains' own privacy KB
article and this machine's `idea.log`, but exact filenames sourced from a community log-browser
tool, not independently verified against a live example). Product-independent `~/.junie/` holds
`config.json`/`settings.json`/`allowlist.json` (**Keep**), global guidelines `AGENTS.md` (**Keep**),
`trust/` auth markers incl. a credential-fallback file (**Keep**), `mcp/mcp.json` (**Keep**,
verified the directory exists on this machine), and **CLI session transcripts** at
`~/.junie/sessions/<id>/{events.jsonl, transcript.md, subagents/}` (**Review**; the CLI itself
auto-prunes to the last 10 sessions — a useful staleness signal).

**Project-local**: `.junie/AGENTS.md` (preferred) / root `AGENTS.md` / legacy `.junie/guidelines.md`
(**Keep**, user-authored), `.junie/config.json`, `.junie/mcp/mcp.json`, `.aiignore` (all **Keep**).
Project settings (path scope, guidelines override, semantic indexing) live somewhere in
`.idea/*.xml` per general JetBrains convention, but docs don't name the specific component —
treat `.idea/` uniformly as **Keep**.

**Orphan detection**: weak at best. The per-project log tree is keyed by **project name**, not an
absolute path or hash (unlike VS-Code-fork tools' `workspace.json`), so a deleted/renamed repo isn't
reliably detectable — treat as global cache gated by staleness, not a definitive "repo is gone"
check. CLI sessions carry no discoverable project-path field at all.


Type: research
Status: resolved

## Question

What on-disk paths does **Cline** (the open-source VS Code extension, formerly "Claude Dev") use
for config, cache, logs, and session/chat history, on macOS, Linux, and Windows? Cline is IDE-based
(a VS Code extension), so — like Continue/Cursor/Windsurf before it — check both VS Code's standard
`globalStorage`/`workspaceStorage` conventions and any Cline-specific directories layered on top.
Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. `.clinerules`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at docs.cline.bot, the `cline/cline` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full inventory: `.scratch/aikill/research/agent-path-cline.md`.

Extension id is `saoudrizwan.claude-dev` (publisher `saoudrizwan`, package `claude-dev`, display
name "Cline" — the "formerly Claude Dev" rename never touched the on-disk identifier). Cline
follows standard VS Code `globalStorage`/`workspaceStorage` conventions with no exotic layering:

- **Global root**: `.../User/globalStorage/saoudrizwan.claude-dev/` (macOS:
  `~/Library/Application Support/Code/User/globalStorage/...`; Linux:
  `~/.config/Code/User/globalStorage/...`; Windows: `%APPDATA%\Code\User\globalStorage\...`).
- **Session/chat transcripts**: `.../saoudrizwan.claude-dev/tasks/<taskId>/` (taskId = epoch-ms
  timestamp), containing `ui_messages.json` (the chat transcript), `api_conversation_history.json`,
  `context_history.json`, `task_metadata.json`, `settings.json`. **Review** — user-meaningful
  history.
- **Checkpoints** (shadow git repo for the "Restore Checkpoint" diff feature): `.../checkpoints/
  <workspace-id>.git` — can be the largest item on disk; **Safe**, regenerates automatically.
- **Settings/cache**: `.../settings/cline_mcp_settings.json` (**Keep**, may hold secrets),
  `.../cache/remote_config_<orgId>.json` (**Safe**).
- **Project-local**: `<repo>/.clinerules/` (directory of `.md`/`.txt` rule files, current format)
  or legacy single-file `<repo>/.clinerules`; plus `.clinerules/{workflows,hooks,skills}/`,
  `.cline/skills/`, `.agents/skills/`. All **Keep** (user-authored), unless the parent repo itself
  is gone.
- **Global user-authored config**: `~/Documents/Cline/{Rules,Workflows,MCP,Hooks}` (all platforms,
  resolved via each OS's real "Documents" folder, not a hardcoded path) plus a newer
  `~/.cline/skills/` location documented in source as intended to eventually replace the Documents
  tree. All **Keep**.

**Newer, separate surface**: Cline now also ships a standalone CLI + SDK ("ClineCore") with its
own `~/.cline/` tree (`data/settings/providers.json` — plaintext API keys, chmod 0600, **Keep,
sensitive**; `data/sessions/` + `data/db/sessions.db` — CLI session transcripts, **Review**;
`data/logs/`, **Safe**) that is entirely independent of the VS Code extension's storage. A machine
can have either, both, or neither; see the research file's second path table.

**Orphan-detection signal**: good. `HistoryItem.cwdOnTaskInitialization` (stored per-task in the
extension's `taskHistory` array inside VS Code's shared `globalStorage/state.vscdb`) gives a direct
`taskId → project path` map — `stat()` it to detect a gone repo. Fallback:
`task_metadata.json`'s `files_in_context[].path` entries. The CLI's `sessions.db` has explicit
`cwd`/`workspace_root` columns, an even cleaner signal for that surface. None of this is documented
on docs.cline.bot — all code-derived from `cline/cline` source as of 2026-08-11.


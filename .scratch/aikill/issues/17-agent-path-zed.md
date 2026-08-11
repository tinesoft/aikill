Type: research
Status: resolved

## Question

What on-disk paths does **Zed**'s built-in AI agent use for config, cache, logs, and
session/thread history, on macOS, Linux, and Windows? Zed is a full editor with agent features
built in (not just an extension), so distinguish Zed's general editor state from anything specific
to its AI-agent panel/threads. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/thread transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at zed.dev, the `zed-industries/zed` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-zed.md` (verified two ways: direct inspection
of a live macOS Zed install on this machine, plus `zed-industries/zed` source/docs/GitHub
discussions for Linux/Windows and history).

Zed is native (Rust/GPUI), not an Electron/VS Code fork, so it has its own `crates/paths`
abstraction — and unusually, **macOS uses `~/.config/zed` for config**, same as Linux, while
`~/Library/Application Support/Zed` holds "data" (extensions, language servers, editor-state DB,
and the Agent panel's thread history). This split was confirmed by direct inspection and matches
`crates/paths/src/paths.rs`.

- **Global config** (`config_dir()`): macOS/Linux `~/.config/zed/` (or `$XDG_CONFIG_HOME/zed/`),
  Windows `%APPDATA%\Zed\`. Contains `settings.json` (**Keep**, incl. `agent_servers` for
  external/ACP agents like Claude Code/Codex/Gemini CLI wired into the panel), the global
  `AGENTS.md` agent-instructions file (**Keep**, agent-specific, Zed 1.4.2+), the `prompts/`
  Prompt Library (LMDB, **Keep**, user-authored reusable prompts), and a now-empty legacy
  `conversations/` dir (old pre-migration chat-JSON location, **Review** if ever non-empty).
- **Global data/support** (`data_dir()`): macOS `~/Library/Application Support/Zed/`, Linux
  `$XDG_DATA_HOME/zed/` (default `~/.local/share/zed/`), Windows `%LOCALAPPDATA%\Zed\`. Contains
  `threads/threads.db` — **the Agent panel's session/thread history**, SQLite,
  `threads(id, summary, updated_at, data_type, data BLOB)` (**Review**) — plus general-editor
  state (`db/0-stable/db.sqlite`: open windows/panes/terminals, **Safe/Review**), and pure tooling
  caches (`node/` bundled runtime — 208 MB on the audited machine, `languages/` LSPs, `prettier/`,
  `extensions/` — all **Safe**).
- **Logs**: macOS `~/Library/Logs/Zed/Zed.log` (outside `data_dir()`); Linux/Windows
  `<data_dir>/logs/Zed.log`. **Safe**.
- **Project-local**: `.zed/settings.json` (+ documented `tasks.json`/`debug.json`) for editor
  settings overrides — general editor feature, not agent-specific, **Keep**. Agent instructions use
  a shared cross-tool priority list: `.rules`, `.cursorrules`, `.windsurfrules`, `.clinerules`,
  `.github/copilot-instructions.md`, `AGENT.md`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md` — **Keep**,
  and note these files are frequently also claimed by other agents' adapters (Claude Code, Cursor,
  Windsurf, Cline), so aikill should avoid double-counting.
- **Orphan-detection signal**: the general-editor `workspaces` table in `db/0-stable/db.sqlite`
  stores real project paths (confirmed directly — `paths` column, `stat()`-able) and gives a solid
  orphan signal for window-restore state. **The Agent panel's `threads.db` has no such signal** —
  its schema has no project-path or workspace-id column at all (confirmed by reading the schema
  directly), so aikill cannot currently determine which saved thread belongs to a deleted project.
  Recommendation: treat `threads.db` as one global, non-project-scoped review-risk blob rather than
  attempting per-thread orphan attribution.
- External ACP agents (Claude Code/Codex/Gemini CLI driven from within Zed's Agent panel) store
  their own session data in their own formats (other Wayfinder tickets) — Zed itself only persists
  which one was last selected (confirmed via `kv_store` key `agent_panel__last_used_external_agent`).


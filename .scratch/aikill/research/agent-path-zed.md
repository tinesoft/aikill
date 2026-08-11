# Zed (built-in Agent panel) — on-disk storage research

Zed is a native (Rust/GPUI) editor, not an Electron/VS Code fork, so it does **not** follow the
`Application Support/<App>/User/globalStorage` convention used by Cursor/VS Code/Windsurf. Instead
it has its own small `crates/paths` abstraction with distinct `config_dir()`, `data_dir()`,
`logs_dir()`, `state_dir()`, and `temp_dir()`/`cache_dir()` functions, each with its own
per-platform default — and, notably, **macOS uses `~/.config/zed` for config**, unlike almost every
other macOS app (which would use `~/Library/Application Support/<App>/...` for everything). This
was confirmed both by reading Zed's source and by directly inspecting a real, currently-installed
Zed instance on this machine.

This research was done two ways: (1) **direct inspection of a real macOS Zed install** on this
machine (`~/Library/Application Support/Zed/`, `~/.config/zed/`, `~/Library/Preferences/dev.zed.Zed.plist`)
via `find`, `du`, and `sqlite3` — the most reliable primary source for exact on-disk layout and
schema; and (2) Zed's official docs (`zed.dev/docs`) and the `zed-industries/zed` GitHub
repo/discussions for the parts this one macOS install couldn't show directly (Linux/Windows paths,
Flatpak, historical format changes). Windows and Linux paths below are **not independently
verified on those OSes** — they come from Zed's own `crates/paths/src/paths.rs` source and
corroborating docs/discussions, not direct inspection.

## Path table

| OS | Purpose | Path | Verdict | Verified |
|---|---|---|---|---|
| macOS | Config root (settings, keymap, **global `AGENTS.md`**, prompt library) | `~/.config/zed/` | mixed, see breakdown | Direct inspection |
| macOS | Data/support root (extensions, language servers, editor-state DB, **Agent thread history DB**) | `~/Library/Application Support/Zed/` | mixed, see breakdown | Direct inspection |
| macOS | Logs | `~/Library/Logs/Zed/Zed.log` (+ `Zed.log.old`) | Safe | Docs + GitHub issues (not present on audited machine — no crash yet) |
| macOS | Chromium-style render/GPU caches (if present) | `~/Library/Caches/Zed/` | Safe | Docs mention it; **not present** on audited machine (native GPUI app, not Electron — little to cache here) |
| Linux | Config root (settings, keymap, global `AGENTS.md`, prompt library) | `$XDG_CONFIG_HOME/zed/` (default `~/.config/zed/`) | mixed | `zed.dev/docs/configuring-zed`, `paths.rs` source |
| Linux | Data/support root (extensions, editor-state DB, **Agent thread history DB**) | `$XDG_DATA_HOME/zed/` (default `~/.local/share/zed/`) | mixed | `paths.rs` source, GitHub discussion #32335 |
| Linux | Logs | `$XDG_DATA_HOME/zed/logs/Zed.log` (data_dir()/logs, i.e. **not** a separate cache dir) | Safe | `paths.rs` source |
| Linux | State (window/session restore) | `$XDG_STATE_HOME/zed/` (default `~/.local/state/zed/`) | Review | `paths.rs` source |
| Linux (Flatpak) | Data root override | `~/.var/app/dev.zed.Zed/data/zed/` (threads at `.../threads/threads-db.1.mdb`) | mixed | GitHub discussion #32335 |
| Windows | Config root | `%APPDATA%\Zed\` (i.e. `%USERPROFILE%\AppData\Roaming\Zed\`) | mixed | `paths.rs` source (`dirs::config_dir()`) |
| Windows | Data/support root + logs (**Agent thread history DB** here too) | `%LOCALAPPDATA%\Zed\` (i.e. `%USERPROFILE%\AppData\Local\Zed\`) | mixed | `paths.rs` source (`dirs::data_local_dir()`), corroborated by GitHub issue #48966 and log-path reports |
| Windows | Logs | `%LOCALAPPDATA%\Zed\logs\Zed.log` | Safe | Same as above (`logs_dir() = data_dir().join("logs")` on non-macOS) |

Zed's own `crates/paths/src/paths.rs` is the authoritative single source for all of the above —
`config_dir()`, `data_dir()`, `logs_dir()`, `state_dir()`, `temp_dir()` each branch on
`cfg(target_os)` and (on Linux/BSD) on `FLATPAK_XDG_*` env vars before falling back to
`XDG_*`/`~/.config`, `~/.local/share`, `~/.local/state`. There is also a global
`set_custom_data_dir()` override (used by `--user-data-dir` / portable installs), which — if a
user has set it — moves *all* of the above (config, data, logs, state) under one custom root.
aikill's path-discovery should account for this override if it wants to be fully correct, similar
to how it should already handle `CLAUDE_CONFIG_DIR`-style overrides for other agents.

## `~/Library/Application Support/Zed/` breakdown (macOS `data_dir()`; Linux
`~/.local/share/zed/` and Windows `%LOCALAPPDATA%\Zed\` follow the same relative structure)

| Subpath | Purpose | Verdict | Notes |
|---|---|---|---|
| `threads/threads.db` | **The Agent panel's thread/session history.** SQLite, single table `threads(id TEXT PRIMARY KEY, summary TEXT, updated_at TEXT, data_type TEXT, data BLOB)` | **Review** | Confirmed directly via `sqlite3 threads.db ".schema"`. `data` is an opaque blob (compressed/serialized conversation + agent state, not JSON) — not human-readable without Zed's own code. GitHub issue #59584 confirms deleting individual threads from the UI can leave orphaned *child* rows (sub-agent/parallel-agent threads) behind in this same file, so even in-app deletion doesn't always fully clear it. No official "clear all history" command exists yet (open feature request, discussion #51458) — closest sanctioned path is per-thread delete in the UI, or exporting a thread to Markdown first. |
| `db/0-stable/db.sqlite` (+ `-wal`/`-shm`) | **General editor** state: `workspaces` (open windows: `paths`, window geometry, dock state, `session_id`), `editors`, `panes`, `terminals`, `breakpoints`, `toolchains`, `command_invocations`, `kv_store` (small flags incl. `agent_panel__last_used_external_agent`), etc. | **Safe/Review** | This is Zed's restore-previous-session store, analogous to VS Code's `state.vscdb`/`ItemTable` — **not** agent-thread content, just "which windows/panes were open." `kv_store` does track which *external* agent (e.g. an ACP-integrated Claude Code/Codex/Gemini CLI) was last used in the Agent panel, but not thread content itself. Safe to delete for space (Zed rebuilds it), Review if the user cares about restoring exact window layout. |
| `db/0-global/db.sqlite` | Cross-workspace global DB (schema mostly `kv_store`/`migrations` in this install; likely app-wide flags not tied to a workspace) | **Safe** | Small (part of the combined 1.1 MB `db/` dir on the audited machine) |
| `extensions/installed/`, `extensions/work/`, `extensions/index.json` | Installed extension binaries (Wasm) + working dirs + manifest index | **Safe/Review** | Regenerable via re-download; docs confirm this exact subpath (`extensions/installed/`) across all three OSes |
| `languages/<name>/` (e.g. `yaml-language-server`, `vtsls`, `eslint`, `tailwindcss-language-server`) | Auto-downloaded language servers + their `node_modules` | **Safe** | Largest non-runtime chunk (26 MB on audited machine); pure regenerable tooling cache |
| `node/node-vX.Y.Z-<platform>/` | Zed's bundled/managed Node.js runtime (used to run LSPs, Prettier, extensions) | **Safe** | **208 MB** on the audited machine — the single largest subdirectory found, a strong "big win" candidate for aikill, same idea as VS Code/Cursor's managed toolchains |
| `prettier/` | Bundled Prettier + its `node_modules` for format-on-save | **Safe** | 8.2 MB on audited machine, pure regenerable tooling |
| `debug_adapters/` | Downloaded DAP (debugger) adapters | **Safe** | Empty on audited machine (no debug sessions used); regenerable |
| `hang_traces/` | Diagnostic hang/freeze traces | **Safe** | Empty on audited machine; diagnostic-only when present |
| `logs/` (Linux/Windows only — macOS logs live outside `data_dir()`, see below) | `Zed.log`, `Zed.log.old` | **Safe** | Regenerable diagnostic logs |

## `~/.config/zed/` breakdown (macOS **and** Linux `config_dir()`; Windows `%APPDATA%\Zed\`
follows the same relative structure)

| Subpath | Purpose | Verdict | Notes |
|---|---|---|---|
| `settings.json` | Hand-authored global editor settings (theme, keymap base, font sizes, and **`agent_servers`** — global config for external/ACP agents like Claude Code, Codex, Gemini CLI wired into the Agent panel) | **Keep** | User-authored; confirmed directly on this machine. Note: `agent_servers` entries may embed API keys/env vars for external agent CLIs — treat as credential-adjacent like Cursor's `mcp.json`. |
| `AGENTS.md` | **Global, cross-project Agent-panel instructions/rules** (Zed 1.4.2+), auto-injected into every project's system prompt | **Keep** | Docs-confirmed exact path (`~/.config/zed/AGENTS.md` on macOS/Linux, `%APPDATA%\Zed\AGENTS.md` on Windows); not present on the audited machine (never created) but this is the documented location. This is the one clearly **agent-specific** file in the config root. |
| `prompts/prompts-library-db.0.mdb/` (`data.mdb`, `lock.mdb`) | **Prompt Library** — user-saved reusable prompts/templates invoked via the `/prompt` slash command in the Agent/Assistant panel | **Keep** | Confirmed directly (present on audited machine, empty/default). LMDB format, not JSON. This *is* agent-specific (reusable prompt snippets), and is user-authored content, not cache — do not treat as regenerable. |
| `conversations/` | **Legacy** location for the old "Assistant" panel's chat history, stored as JSON before Zed migrated conversation storage to `threads/threads.db` under `data_dir()` | **Review (if non-empty)** | Confirmed directly: present but **empty** on the audited machine (migrated away). GitHub discussion #32335 corroborates this was the pre-migration format. If found non-empty on an older/un-migrated install, treat as historical session content, same risk tier as `threads.db`. |
| `themes/` | User-installed/custom theme files | **Keep** | User-authored or user-installed, small |
| `keymap.json` (documented, not present on audited machine) | Custom keybindings | **Keep** | User-authored |

## Project-local state

| Path (relative to project root) | Purpose | Verdict | Notes |
|---|---|---|---|
| `.zed/settings.json` | Project-scoped settings override (only settings that make sense per-project: `tab_size`, `formatter`, `format_on_save`, language tooling — **not** theme/`vim_mode`/agent settings) | **Keep** | User-authored, docs-confirmed (`zed: open project settings` command creates this file); general editor feature, **not** agent-specific |
| `.zed/tasks.json`, `.zed/debug.json` (documented elsewhere in Zed's task/debugger docs, not directly verified here) | Project-scoped tasks/debug configs | **Keep** | Same `.zed/` directory as settings; general editor feature |
| `AGENTS.md`, `AGENT.md`, `CLAUDE.md`, `GEMINI.md`, `.rules`, `.cursorrules`, `.windsurfrules`, `.clinerules`, `.github/copilot-instructions.md` (project root) | **Project-level Agent-panel instructions.** Zed checks this priority list and uses the *first* match found — it does not merge multiple | **Keep** | Docs-confirmed exact list and priority order. Important for aikill: most of these filenames (`AGENTS.md`, `CLAUDE.md`, `.cursorrules`, etc.) are **shared conventions also read by other agent tools** covered by other Wayfinder tickets (Claude Code, Cursor, Windsurf, Cline...) — a single file may be "claimed" by multiple agent adapters simultaneously. aikill should treat these as cross-agent shared config, never auto-delete, and avoid double-counting size across agent adapters. |

There is **no other project-local Zed directory** for the Agent panel (no `.zed/threads/` or
similar) — thread/session content for Zed's *native* agent always lives centrally in the global
`threads/threads.db` under `data_dir()`, keyed by an opaque thread `id`, not by project path.

**External/ACP agents note:** Zed's Agent panel can also drive external CLI agents (Claude Code,
Codex, Gemini CLI, etc.) via the Agent Client Protocol (ACP) rather than Zed's own native agent.
When that happens, the *session/thread data for that run* is owned and stored by the external
agent's own on-disk format (covered by tickets `01`, `02`, `05`, etc.), not by Zed. Zed itself only
persists which external agent was last selected (`kv_store` key
`agent_panel__last_used_external_agent`, confirmed directly on this machine) and any
onboarding-banner-dismissed flags (e.g. `acp_claude_code_onboarding_banner_dismissed_at`, also
confirmed directly). aikill should not attribute external-agent session size to Zed, and should not
attribute Zed's native `threads.db` size to the external agents.

## Orphan-detection signal

Zed's **general editor** `db/0-stable/db.sqlite` `workspaces` table does store project paths
directly and unambiguously — confirmed directly on the audited machine:

```
workspace_id | paths                                                                | timestamp
1            | (empty — default/no-folder window)                                   | 2025-11-22 03:45:14
2            | /Users/tine/Documents/sfeir/sfeir-institutes/sfeir-institute-genai... | 2026-02-11 08:49:19
```

`paths` is a plain filesystem path (JSON-encoded list for multi-root workspaces; a
`remote_connection_id` foreign key covers SSH/devcontainer workspaces, which can't be `stat()`-verified
locally). This gives a solid orphan signal for **general editor window-restore state**: if a
`workspaces.paths` entry no longer exists on disk, that row (and any associated `panes`/`editors`/
`terminals`/`breakpoints` rows for that workspace) is orphaned and safe to prune.

**However, this does *not* extend to the Agent panel's `threads.db`.** The `threads` table schema
(`id`, `summary`, `updated_at`, `data_type`, `data`) has **no project-path or workspace-id column**
— confirmed directly by reading its schema. There is no visible foreign key or join path from a
thread row to a workspace/project. This is a materially different design from, e.g., Claude Code
(per-project session directories keyed by cwd hash) or Cursor's `workspaceStorage/<hash>/composer.composerData`
(which at least points workspace→composerId). Consequences for aikill:

1. **No zero-parsing orphan signal exists for individual Agent threads.** aikill cannot currently
   determine "this saved Agent-panel thread belongs to a project that no longer exists" from the
   `threads.db` schema alone.
2. A project association *might* be recoverable by deserializing the opaque `data` BLOB (likely
   bincode/msgpack-serialized Rust structs containing file paths touched during the conversation),
   but that format is a private implementation detail of Zed's Rust code, unversioned in any public
   schema doc, and could change across releases without notice — high effort, low stability. Not
   recommended as a v1 aikill feature; flag as a documentation gap in Zed's own project
   (confirmed: no docs page describes `threads.db`'s row/column schema or the `data` blob format —
   this research's schema dump is the most precise public description found).
3. Practical fallback for aikill: treat `threads/threads.db` as a single **global, non-project-scoped**
   file, similar to how Cursor's global `cursorDiskKV` chat table is treated in the Cursor research —
   review its total size/last-modified as one unit, not per-thread, and do not attempt per-project
   attribution.
4. The **project-level rules files** (`AGENTS.md`, `.rules`, etc., listed above) *do* have a
   perfectly good orphan signal — they simply live inside the project directory itself, so if
   aikill's orphan-detection is driven by "is this directory itself a dead project," those files
   fall out naturally (they're `Keep`, so orphan status doesn't change their verdict, but it does
   mean the whole project directory, if found via some other agent's per-project storage, is a
   confirmed-dead project when its `.git` and working tree are both gone).

## Summary table (safe-to-delete verdict quick reference)

| Verdict | Paths |
|---|---|
| **Safe** | `node/`, `languages/`, `prettier/`, `extensions/installed/` + `extensions/work/`, `debug_adapters/`, `hang_traces/`, `logs/` (Linux/Windows) or `~/Library/Logs/Zed/` (macOS), `~/Library/Caches/Zed/` (macOS, if present), `db/0-global/db.sqlite`, orphaned rows in `db/0-stable/db.sqlite` `workspaces`/`panes`/`editors`/`terminals` (verified via `paths` → `stat()`) |
| **Review** | `threads/threads.db` (Agent panel session/thread history — global, not project-scoped, no orphan signal), non-orphaned `db/0-stable/db.sqlite` workspace rows, `~/.config/zed/conversations/` if non-empty (legacy pre-migration chat JSON), `$XDG_STATE_HOME/zed/` (Linux) |
| **Keep** | `~/.config/zed/settings.json`, `~/.config/zed/AGENTS.md` (global agent rules), `~/.config/zed/prompts/` (Prompt Library — user content, not cache), `~/.config/zed/themes/`, `~/.config/zed/keymap.json`, `extensions/index.json` (small manifest, cheap to keep), project `.zed/settings.json`, project `.zed/tasks.json`/`debug.json`, project `AGENTS.md`/`AGENT.md`/`CLAUDE.md`/`GEMINI.md`/`.rules`/`.cursorrules`/`.windsurfrules`/`.clinerules`/`.github/copilot-instructions.md` (shared cross-agent rules files — never auto-delete) |

## Sources

- Direct inspection of a live macOS Zed install: `~/Library/Application Support/Zed/` and
  `~/.config/zed/` (via `find`, `du -sh`, `sqlite3 … ".tables"`, `sqlite3 … ".schema"`,
  `sqlite3 … "SELECT … FROM workspaces/kv_store"`), plus `~/Library/Preferences/dev.zed.Zed.plist`
  existence check and confirmation that `~/Library/Caches/Zed` and `~/Library/Logs/Zed` do **not**
  exist on this particular machine (no crashes/no cache generated yet).
- [`crates/paths/src/paths.rs` — zed-industries/zed](https://github.com/zed-industries/zed/blob/main/crates/paths/src/paths.rs) — authoritative `config_dir()`/`data_dir()`/`logs_dir()`/`state_dir()`/`temp_dir()` per-OS logic, Flatpak `FLATPAK_XDG_*` handling, `set_custom_data_dir()` override
- [Configuring Zed | Zed Docs](https://zed.dev/docs/configuring-zed) and [`docs/src/configuring-zed.md`](https://github.com/zed-industries/zed/blob/main/docs/src/configuring-zed.md) — global settings path per OS, `.zed/settings.json` project override, what settings are project-eligible
- [Rules | Zed AI Docs](https://zed.dev/docs/ai/rules) and [`docs/src/ai/rules.md`](https://github.com/zed-industries/zed/blob/main/docs/src/ai/rules.md) — global `AGENTS.md` path per OS, full project-level rules-file priority list
- [Extension install locations — `docs/src/configuring-zed.md`] — confirmed `extensions/installed/` subpath identically for macOS/Linux/Windows
- [Where does Zed store Agent Conversation History? — GitHub Discussion #32335](https://github.com/zed-industries/zed/discussions/32335) — Linux `~/.local/share/zed/threads/`, Flatpak `~/.var/app/dev.zed.Zed/data/zed/threads/threads-db.1.mdb/`, confirms pre-migration `~/.config/zed/conversations` JSON format
- [Deleting parent Agent Threads leaves orphaned child records in threads.db — GitHub Issue #59584](https://github.com/zed-industries/zed/issues/59584) — confirms `threads.db` can retain dangling rows even after in-UI deletion
- [Agent Clear History & All Related Data — GitHub Discussion #51458](https://github.com/zed-industries/zed/discussions/51458) — confirms no bulk "clear all agent history" command exists yet; no maintainer-sanctioned manual-deletion guidance found
- [Use `XDG_CONFIG_HOME` to locate settings on systems other than Linux — GitHub Discussion #27338](https://github.com/zed-industries/zed/discussions/27338) — confirms macOS deliberately uses `~/.config/zed` today (not `Application Support`) and that this is a known point of user friction, not an accident
- [Folder-specific settings in `.zed/settings.json` not applied — GitHub Issue #16684](https://github.com/zed-industries/zed/issues/16684) — corroborates `.zed/settings.json` project-override mechanics and its limits
- Windows log path (`%LOCALAPPDATA%\Zed\logs\Zed.log`) and the `~/Library/Logs/Zed`, `~/Library/Caches/Zed` macOS paths — secondary-source corroboration (search aggregation of Zed docs/troubleshooting pages and [GitHub Issue #48966](https://github.com/zed-industries/zed/issues/48966)); **not independently verified on Windows** since this research was done from a macOS machine with no Windows/Linux Zed install available.

Where docs were silent or this machine couldn't verify directly, it is called out inline above:
Windows/Linux exact paths rest on `paths.rs` source + docs/discussions, not direct inspection; the
`threads.db` `data` BLOB's internal format is undocumented anywhere public and was not
reverse-engineered here (noted as a real gap for any deeper orphan-detection work).

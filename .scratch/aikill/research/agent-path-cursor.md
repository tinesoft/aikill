# Cursor — on-disk storage research

Cursor is a VS Code fork (Electron/Chromium + the VS Code OSS core), and its storage layout
largely inherits VS Code's `User/globalStorage` + `User/workspaceStorage` conventions
(`code.visualstudio.com` calls these "storage scopes"). Cursor layers its own AI-specific data
(chat/composer sessions, rules, MCP config) on top of that base rather than replacing it — most
of the AI-specific data lives **inside the same SQLite files VS Code already uses**, not in a
separate "Cursor" subsystem.

This research was done two ways: (1) direct inspection of a real, actively-used Cursor
installation on macOS (`~/Library/Application Support/Cursor`, `~/.cursor`, plus a couple of real
project-local `.cursor/` folders found on disk), which is the most reliable primary source since
Cursor's own docs are largely silent on exact directory-by-directory disk layout; and (2) Cursor's
official docs (`cursor.com/docs`, `cursor.com/help`) plus the Cursor community forum for
Windows/Linux paths and confirmation of behavior this machine couldn't show directly (e.g. "what
happens if you delete `state.vscdb`").

## Global (per-user) directories

| OS | Purpose | Path | Verified |
|---|---|---|---|
| macOS | App support root (config, most caches, logs, session/chat DB) | `~/Library/Application Support/Cursor/` | Direct inspection |
| macOS | Extensions + global CLI-style config (`argv.json`, `mcp.json`) | `~/.cursor/` | Direct inspection |
| Windows | App support root (config, caches, logs, session/chat DB) | `%APPDATA%\Cursor\` (i.e. `%USERPROFILE%\AppData\Roaming\Cursor\`) | Cursor forum (reinstall thread, migration thread) |
| Windows | Extensions + global CLI-style config | `%USERPROFILE%\.cursor\` | Cursor forum + official MCP docs |
| Linux | App support root (config **and** caches — Cursor/VS Code do not follow XDG on Linux) | `~/.config/Cursor/` | Cursor forum (migration thread) + upstream VS Code XDG bug reports (same Electron base, unfixed) |
| Linux | Extensions + global CLI-style config | `~/.cursor/` | Cursor forum + official MCP docs |

Note: an early "reinstall Cursor" forum post claims a `%USERPROFILE%\AppData\Local\Cursor` path;
a later reply in the same forum explicitly corrects this — that path "no longer exists," current
Windows installs use `%APPDATA%\Cursor` (Roaming) + `%USERPROFILE%\.cursor`. Treat the `Local`
path as legacy/version-dependent, not current.

### `~/Library/Application Support/Cursor/` breakdown (macOS; Windows/Linux equivalents follow the
same relative structure under their root above)

| Subpath | Purpose | Verdict | Notes |
|---|---|---|---|
| `User/settings.json`, `User/keybindings.json`, `User/snippets/` | Hand-authored editor settings | **Keep** | User config, never regenerate-and-forget |
| `User/globalStorage/state.vscdb` (+ `.backup`) | **The big one.** VS Code `ItemTable` (generic extension/editor state) **and** Cursor's `cursorDiskKV` table, which holds all chat/composer session content globally, keyed `composerData:<uuid>`, `bubbleId:<composerId>:<bubbleId>` (individual messages), `checkpointId:*` (code checkpoints), and (on installs with more history) `agentKv:*` (message blob archive) | **Review** | Confirmed directly via `sqlite3 state.vscdb ".tables"` → `ItemTable`, `cursorDiskKV`, and `SELECT key FROM cursorDiskKV` → `composerData:<uuid>...` rows. Cursor's own community support explicitly warns **against** deleting this file by hand: "It breaks history and chats can get stuck on Loading Chat" — the in-app commands `Developer: Delete Old Chats…` and `Developer: GC Agent KV Blobs` are the sanctioned way to prune it. aikill should treat whole-file deletion as risky (Review, not Safe) and, if it wants to offer chat pruning, defer to those commands rather than raw file surgery. |
| `User/globalStorage/storage.json` | Machine/telemetry IDs (`telemetry.machineId` etc.), window state, theme | **Safe** | Regenerates; not credentials |
| `User/globalStorage/<extension-id>/` | Third-party extension global state (e.g. `github.vscode-pull-request-github`) | **Safe** | Regenerable extension state |
| `User/workspaceStorage/<hash>/` | Per-project UI state (`state.vscdb` `ItemTable`: panel layout, git state, terminal layout, **and** `composer.composerData` — a JSON list of `composerId`s used in that project) + `workspace.json` (see Orphan detection) + third-party per-workspace extension storage | **Safe if orphaned, Review otherwise** | Confirmed directly: `composer.composerData` in a workspace's `state.vscdb` contains `{"allComposers":[{"composerId":"<uuid>",...}]}` — this is the *only* project-side pointer into the global chat DB. Deleting an orphaned workspace's folder does **not** delete the underlying chat content in the global `state.vscdb`; it just severs the mapping. |
| `User/History/<hash>/` | VS Code local file edit history (timeline/undo snapshots) | **Review** | Small (40K on the audited machine) but is a real safety net for recently-edited files |
| `Cache/`, `Code Cache/`, `GPUCache/`, `CachedData/`, `DawnCache/`, `DawnGraphiteCache/`, `DawnWebGPUCache/`, `blob_storage/`, `Service Worker/` | Chromium/V8 rendering & bytecode caches | **Safe** | Pure caches, regenerate on next launch |
| `CachedExtensionVSIXs/` | Downloaded extension installer cache | **Safe** | Was **693 MB** on the audited machine — largest single subdir found; a clear "big win" for aikill to surface |
| `CachedConfigurations/`, `CachedProfilesData/` | Cached per-folder/per-profile settings snapshots | **Safe** | Explicitly cache-named |
| `logs/<timestamp>/` | Per-session diagnostic logs (one dir per launch, e.g. `20260122T134303/cli.log`) | **Safe** | Regenerable; only "Review" if the user is actively troubleshooting a just-happened crash |
| `Crashpad/`, `process-monitor/`, `sentry/` | Crash reporter artifacts | **Safe** | Diagnostic only |
| `Cookies`, `Cookies-journal`, `Network Persistent State`, `TransportSecurity`, `Trust Tokens*`, `DIPS`, `SharedStorage` | Chromium network/session state — may include the cursor.com sign-in session used by in-app webviews | **Review** | Not destructive to delete, but forces re-login; unlike pure render caches this is session-bearing |
| `Local Storage/`, `Session Storage/`, `WebStorage/`, `Shared Dictionary/` | Webview local storage (settings UI, embedded browser panel, etc.) | **Review** | Small in practice, but same session-adjacent caution as above |
| `Preferences`, `.updaterId`, `machineid`, `languagepacks.json` | Small app-level prefs/identifiers | **Safe** | Regenerable, no secrets |

### `~/.cursor/` breakdown (global, cross-platform relative structure)

| Subpath | Purpose | Verdict | Notes |
|---|---|---|---|
| `extensions/` | **Installed** extensions (not a cache — this is where the editor actually loads extensions from) | **Review** | Was **3.0 GB** on the audited machine (98 extension versions, including superseded old versions VS Code/Cursor never pruned). Regenerable via reinstall but costs network + user action, unlike a true cache; also stale/superseded version folders (e.g. `esbenp.prettier-vscode-11.0.0` next to `-12.3.0`) are a good "safe-ish" bulk-clean target if aikill wants to special-case "keep only latest version per extension ID" |
| `argv.json` | Launch flags (hardware accel toggle, crash-reporter id) | **Keep** | Tiny, user-editable, referenced by the launcher |
| `mcp.json` | **Global** MCP server config — may embed plaintext API keys/tokens in server `env` blocks | **Keep** | User-authored; treat as credential-adjacent, never auto-delete |

## Project-local `.cursor/` and related root dotfiles

Confirmed by finding two real, in-the-wild examples on the audited machine
(`.../ai-starter-kits/.cursor/rules/` and `.../sfeir-school-angular/.cursor/mcp.json`), cross-checked
against `cursor.com/help/customization/rules` and `cursor.com/docs/mcp`.

| Path (relative to project root) | Purpose | Verdict | Notes |
|---|---|---|---|
| `.cursor/rules/*.mdc` | Project Rules — Markdown+YAML-frontmatter rule files, the current (non-deprecated) replacement for `.cursorrules` | **Keep** | User-authored, typically git-tracked; official docs: "Keep all rules in a flat `.cursor/rules/` directory" |
| `.cursor/mcp.json` | Project-scoped MCP server config (wins over global `~/.cursor/mcp.json` for the same server name) | **Keep** | Same credential caveat as the global one |
| `.cursor/environment.json` | Cloud/Background Agent environment config (Dockerfile ref, install/start/terminal commands) | **Keep** | User-authored, only present in repos using Cursor's Cloud Agents feature |
| `.cursorrules` (project root, **not** inside `.cursor/`) | Legacy single-file rules format | **Keep** | Deprecated since ~v0.43 (late 2024) but still honored by Cursor — do not treat "deprecated" as "safe to delete" |
| `.cursorignore`, `.cursorindexingignore` (project root) | Ignore files controlling what Cursor sends to AI features / indexes (best-effort; layered on top of `.gitignore`) | **Keep** | Tiny, user-authored, functional (not cache) |

There is **no project-local chat/session-transcript directory** for the GUI editor — unlike some
other agent tools, Cursor's GUI does not drop a `.cursor/chats/` or similar folder into the repo.
All chat/composer content lives centrally in the global `state.vscdb`'s `cursorDiskKV` table (see
above), cross-referenced from each project's `workspaceStorage/<hash>/state.vscdb` via the
`composer.composerData` → `composerId` list. **Caveat:** independent secondary-source research (a
blog post auditing a much heavier-use install, not independently verified here) claims Cursor's
separate **CLI** agent (`cursor-agent`, not the GUI) writes `~/.cursor/chats/` (per-project SQLite
`store.db` files) and `~/.cursor/projects/*/agent-transcripts/*.jsonl` transcripts in a format
similar to Claude Code's. `cursor-agent` was not installed on the audited machine so this could not
be verified directly — if aikill needs this, it overlaps with ticket
`10-cli-headless-surface.md` and should be verified separately when that CLI is available.

## Orphan-detection signal

Every `User/workspaceStorage/<hash>/workspace.json` contains the project path the entry belongs
to, e.g.:

```json
{ "folder": "file:///Users/tine/Documents/angular/nx-semantic-release" }
```

(or a `vscode-remote://…` URI for devcontainer/Codespaces/SSH workspaces, and a `configuration`
key instead of `folder` for multi-root `.code-workspace` files — same convention VS Code itself
uses). This is a **directly usable, zero-parsing orphan signal**:

1. Read `workspace.json` in each `workspaceStorage/<hash>/` directory.
2. Decode the `folder` URI (strip `file://`, URL-decode).
3. `stat()` that path. If it no longer exists on disk (and it's a plain `file://` folder, not a
   remote/container URI which can't be locally verified this way), the workspace entry is an
   orphan — its project was deleted or moved without Cursor being told.
4. On the audited machine, **185** `workspaceStorage` entries totalled **626 MB**, several pointing
   at `vscode-remote://…` ephemeral Codespaces/devcontainer paths (e.g.
   `codespaces%2Btinesoft-nxrocks-v94499qfxrjw/tmp/tmp-10313-…`) that are inherently one-shot and
   effectively always orphaned once the container is gone — a strong bulk-clean candidate.

Caveat for aikill's orphan logic: deleting an orphaned `workspaceStorage/<hash>/` directory is
**Safe** for the UI-state part, but does **not** reclaim or delete the corresponding chat/composer
content, which still lives in the global `state.vscdb` and has no orphan signal of its own (no
`composerData` record stores a project path — only the workspace-side `composer.composerData`
list points to it, and only in the direction workspace→composerIds, not composerId→workspace
reliably in all versions). Treat "delete orphaned workspaceStorage" and "reclaim chat history
space" as two separate operations with different risk levels.

## Summary table (safe-to-delete verdict quick reference)

| Verdict | Paths |
|---|---|
| **Safe** | `Cache/`, `Code Cache/`, `GPUCache/`, `CachedData/`, `Dawn*Cache/`, `blob_storage/`, `Service Worker/`, `CachedExtensionVSIXs/`, `CachedConfigurations/`, `CachedProfilesData/`, `logs/*`, `Crashpad/`, `process-monitor/`, `sentry/`, `storage.json`, `Preferences`, `.updaterId`, `machineid`, `languagepacks.json`, third-party `globalStorage/<extension-id>/`, orphaned `workspaceStorage/<hash>/` (UI-state part only) |
| **Review** | `User/globalStorage/state.vscdb` (+ backup), non-orphaned `workspaceStorage/<hash>/`, `User/History/`, `~/.cursor/extensions/` (regenerable but costly, and pruning superseded versions is safer than wiping all), Cookies/network-state files, webview Local/Session Storage |
| **Keep** | `User/settings.json`, `User/keybindings.json`, `User/snippets/`, `~/.cursor/argv.json`, `~/.cursor/mcp.json`, project `.cursor/rules/*.mdc`, project `.cursor/mcp.json`, project `.cursor/environment.json`, `.cursorrules`, `.cursorignore`, `.cursorindexingignore` |

## Sources

- Direct inspection of a live macOS Cursor install: `~/Library/Application Support/Cursor/`
  (via `ls`, `du -sh`, `sqlite3 … ".tables"`, `sqlite3 … "SELECT key FROM cursorDiskKV"`,
  `sqlite3 … "SELECT key FROM ItemTable"`), `~/.cursor/`, and two real project-local `.cursor/`
  folders found on disk.
- [Rules | Cursor Docs](https://cursor.com/help/customization/rules) — `.cursor/rules/*.mdc` format, User Rules storage, `.cursorrules` deprecation
- [Model Context Protocol (MCP) | Cursor Docs](https://cursor.com/docs/mcp) — global `~/.cursor/mcp.json` vs project `.cursor/mcp.json`, precedence
- [Ignore File | Cursor Docs](https://cursor.com/docs/reference/ignore-file) — `.cursorignore` / `.cursorindexingignore` semantics
- [Cloud Environment Setup | Cursor Docs](https://cursor.com/docs/cloud-agent/setup) — `.cursor/environment.json`
- [Completely reinstall cursor and remove all settings — Cursor Forum](https://forum.cursor.com/t/completely-reinstall-cursor-and-remove-all-settings/1743/13) — Windows `%UserProfile%\AppData\Roaming\Cursor`, correction of a stale `AppData\Local` claim
- [How to transfer your Cursor data and chats to another new pc — Cursor Forum](https://forum.cursor.com/t/how-to-transfer-your-cursor-data-and-chats-to-another-new-pc/123481/5) — macOS/Windows/Linux path list (`~/Library/Application Support/Cursor`, `%APPDATA%\Cursor`, `~/.config/Cursor`, `~/.cursor` on all three)
- [How to remove local, archived chats? — Cursor Forum](https://forum.cursor.com/t/how-to-remove-local-archived-chats/158574) — `state.vscdb` chat storage, warning against manual file deletion, `Developer: Delete Old Chats…` / `Developer: GC Agent KV Blobs` commands
- Cache files are stored by VS Code in the permanent storage on Linux — [microsoft/vscode#191434](https://github.com/microsoft/vscode/issues/191434) and [#126182](https://github.com/microsoft/vscode/issues/126182) — corroborates that Cursor (same Electron base, unfixed upstream issue) does not separate cache to `$XDG_CACHE_HOME` on Linux
- [What Does Cursor Store on Your Machine? — vibe-replay.com](https://vibe-replay.com/blog/cursor-local-storage/) — secondary source (blog), **not independently verified for the `~/.cursor/chats/` / `agent-transcripts/` CLI claim**; corroborates `cursorDiskKV` key families (`composerData`, `bubbleId`, `checkpointId`, `agentKv`) which matches this research's direct `composerData` finding

Where official docs were silent (e.g. no page enumerates the full macOS `Application Support/Cursor`
directory tree, no page documents `cursorDiskKV`'s schema, no page states the Linux path
explicitly), this is called out inline above rather than guessed — those specific claims rest on
direct inspection and/or forum posts, not `cursor.com/docs`.

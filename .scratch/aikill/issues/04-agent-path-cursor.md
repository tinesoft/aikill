Type: research
Status: resolved

## Question

What on-disk paths does **Cursor** use for config, cache, logs, and session/chat history, on macOS,
Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory (e.g. `.cursor/`) — what lives in it.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-cursor.md`.

Cursor is a VS Code fork; storage follows VS Code's `User/globalStorage` + `User/workspaceStorage`
convention with Cursor-specific data layered into the *same* SQLite files rather than a separate
subsystem. Verified directly on a live macOS install (`sqlite3` inspection), cross-checked against
`cursor.com/docs` and the Cursor community forum for Windows/Linux paths.

- **Global root**: macOS `~/Library/Application Support/Cursor/`; Windows `%APPDATA%\Cursor\`
  (i.e. `%USERPROFILE%\AppData\Roaming\Cursor\`); Linux `~/.config/Cursor/` (Cursor, like upstream
  VS Code, does *not* separate cache to `$XDG_CACHE_HOME` on Linux — confirmed via unfixed
  upstream `microsoft/vscode` XDG issues). Plus `~/.cursor/` (all three OSes, `%USERPROFILE%\.cursor`
  on Windows) for extensions, `argv.json`, and global `mcp.json`.
- **Chat/session history**: no separate transcript files — all chat/composer content lives in
  `User/globalStorage/state.vscdb`'s `cursorDiskKV` table, keyed `composerData:<uuid>` and
  `bubbleId:<composerId>:<bubbleId>` (confirmed by direct `sqlite3` query). Each project's
  `User/workspaceStorage/<hash>/state.vscdb` has a `composer.composerData` key listing the
  `composerId`s used in that project — the only project↔chat cross-reference; it does not reverse
  cleanly (composerId → project isn't reliably stored). **Risk: Review**, not Safe — Cursor's own
  community support warns that manually deleting `state.vscdb` "breaks history and chats can get
  stuck on Loading Chat"; the sanctioned pruning path is the in-app `Developer: Delete Old Chats…`
  / `Developer: GC Agent KV Blobs` commands, not raw file deletion.
- **Project-local `.cursor/`**: `rules/*.mdc` (Project Rules, replaces deprecated `.cursorrules`),
  `mcp.json` (project-scoped MCP servers, may embed API keys), `environment.json` (Cloud/Background
  Agent config). All **Keep** — user-authored, git-tracked, no project-local chat/transcript files.
  Root-level `.cursorignore` / `.cursorindexingignore` / legacy `.cursorrules` are also **Keep**.
- **Safe** (pure/regenerable caches): `Cache/`, `Code Cache/`, `GPUCache/`, `CachedData/`,
  `Dawn*Cache/`, `CachedExtensionVSIXs/` (693 MB on the audited machine — biggest single win),
  `CachedConfigurations/`, `CachedProfilesData/`, `logs/*`, `Crashpad/`, `process-monitor/`,
  `storage.json`, telemetry/machine-id files.
- **Review**: `state.vscdb` (chat DB, see above), `User/History/` (local edit timeline),
  `~/.cursor/extensions/` (3.0 GB on the audited machine — real installed extensions, not cache;
  regenerable only via reinstall), Cookies/network-session files.
- **Orphan detection**: every `workspaceStorage/<hash>/workspace.json` has a `folder` (or
  `configuration`) key with a `file://`/`vscode-remote://` URI to the project. Decode + `stat()` it;
  missing path (for plain `file://` entries) = orphaned workspace entry, safe to delete the
  *workspaceStorage UI-state directory* — but this does **not** reclaim the corresponding chat
  content in the global `state.vscdb`, which has no orphan signal of its own. 185 workspace entries
  totalling 626 MB were found on the audited machine, several permanently-orphaned ephemeral
  Codespaces/devcontainer paths.

Docs were silent on the full directory tree and on `cursorDiskKV`'s schema; those specifics rest on
direct inspection (called out explicitly in the research file), not on `cursor.com/docs`.

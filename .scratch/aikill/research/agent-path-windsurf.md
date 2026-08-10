# Research: Windsurf on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/08-agent-path-windsurf.md`

## Method & sourcing notes

- **Primary source used directly**: Windsurf is installed on this research machine (macOS,
  Windsurf app bundle `/Applications/Windsurf.app`, bundle id `com.exafunction.windsurf`). All
  macOS paths below marked **[verified]** were inspected directly on disk (`find`/`du`/`sqlite3`
  against the live install) rather than guessed from docs.
- **Docs**: `docs.windsurf.com` now 307-redirects every page to `docs.devin.ai/desktop/...`.
  Cognition (maker of Devin) acquired Windsurf in mid-2025 and has folded its docs into "Devin
  Desktop" documentation. As of this research (Aug 2026) the **installed app, bundle id, and all
  on-disk directory names are still literally "Windsurf" / `com.exafunction.windsurf` /
  `.codeium`** — nothing on this machine has been renamed. Treat the Devin-Desktop-branded docs as
  currently authoritative for Windsurf's behavior, but expect directory names to eventually
  follow the "Devin Desktop" rebrand (the docs already describe an enterprise system-rules
  location at `.../Devin/rules/*.md`, not `.../Windsurf/rules/*.md` — see below).
- **Linux/Windows paths**: I could not get an install on those platforms in this environment.
  Where a path is standard Electron/VS-Code-fork convention (matches VS Code, Cursor, VSCodium)
  and is at least indirectly corroborated (community docs, GitHub issues, or the one official doc
  page that gives a Windows path), it's marked **[docs+inferred]**. Where I found no
  corroboration at all, it's marked **[inferred only]** and should be treated as a best guess, not
  fact.

## Path table

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes,
logs), **Review** (session/conversation history the user may want to keep), **Keep** (live
config, credentials, anything matching a keep-list; never delete without `--force`).

### Global / per-user (macOS)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Editor app data root (Electron `userData`) | `~/Library/Application Support/Windsurf/` | mixed (see subpaths) | [verified] |
| Editor settings | `.../Windsurf/User/settings.json`, `keybindings.json`, `snippets/` | **Keep** | [verified] |
| Global extension/session DB | `.../Windsurf/User/globalStorage/state.vscdb(.backup)` | **Keep** — holds auth session *references* (`secret://...windsurf_auth.sessions` — actual token lives in the OS keychain, not inline), onboarding state, cached plan info | [verified] |
| Per-workspace UI/session state | `.../Windsurf/User/workspaceStorage/<hash>/` (`workspace.json` + `state.vscdb` + `state.vscdb.backup`) | **Review/orphan-candidate** — see Orphan detection below | [verified] |
| Local file edit history (VS Code "local history" feature) | `.../Windsurf/User/History/<id>/` | **Safe** — editor-generated undo history, regenerates | [verified] |
| Session/window logs | `.../Windsurf/logs/<ISO-timestamp>/` (one dir per app launch) | **Safe** | [verified] |
| Electron/Chromium runtime caches | `.../Windsurf/{Cache,CachedData,Code Cache,GPUCache,DawnGraphiteCache,DawnWebGPUCache,Service Worker,Session Storage,Local Storage,WebStorage,Shared Dictionary,blob_storage,Crashpad,Network Persistent State,Trust Tokens*,Cookies*,DIPS}` | **Safe** | [verified] |
| Cached extension VSIX downloads / profiles / configurations | `.../Windsurf/{CachedExtensionVSIXs,CachedProfilesData,CachedConfigurations}` | **Safe** | [verified] |
| Backups (unsaved editor buffers) | `.../Windsurf/Backups/` | **Review** — may contain unsaved user work | [verified] |
| Machine/telemetry id | `.../Windsurf/machineid`, `languagepacks.json` | **Keep** (tiny; regenerating changes machine identity) | [verified] |
| OS-level app cache | `~/Library/Caches/com.exafunction.windsurf/` | **Safe** | [docs, matches Electron convention; not present on this machine at scan time] |
| Auto-updater cache | `~/Library/Caches/com.exafunction.windsurf.ShipIt/` | **Safe** | [docs] |
| App preferences (plist) | `~/Library/Preferences/com.exafunction.windsurf.plist` | **Keep** (small; holds macOS-level app defaults) | [verified — file present] |
| Per-host updater prefs | `~/Library/Preferences/ByHost/com.exafunction.windsurf.ShipIt.*.plist` | **Safe** | [docs] |
| HTTP cache/cookies metadata | `~/Library/HTTPStorages/com.exafunction.windsurf*` | **Safe** | [verified — present] |
| Extensions home (VS-Code-fork convention, like `~/.vscode`) | `~/.windsurf/` (`extensions/`, `argv.json`) | **Keep** for `argv.json` (user CLI flags), **Safe** for `extensions/` (reinstallable from marketplace, though re-download requires network) | [verified] |
| Codeium/Cascade engine root | `~/.codeium/windsurf/` | mixed (see subpaths) | [verified] |
| Downloaded language-server/Cascade binaries | `~/.codeium/windsurf/bin/` | **Safe** — redownloaded on next launch | [verified — present, empty at scan time] |
| **Local semantic code index** (largest AI-specific item found: 222 MB) | `~/.codeium/windsurf/database/<hash>/.../embedding_database.sqlite(+ -wal/-shm)` | **Safe** — rebuilds automatically next time the workspace is indexed | [verified] |
| **Cascade conversation/session transcripts** | `~/.codeium/windsurf/cascade/<uuid>.pb` (binary protobuf, one file per conversation; filename is a UUID, no embedded timestamp — use file mtime for staleness) | **Review** | [verified — files present; internal schema undocumented] |
| "Implicit" context/session store (purpose not documented; co-located with `cascade/`, same file shape) | `~/.codeium/windsurf/implicit/<uuid>.pb` | **Review** | [verified; undocumented] |
| Global rules file | `~/.codeium/windsurf/memories/global_rules.md` (6,000-char cap, applies to every workspace) | **Keep** | [docs: docs.devin.ai/desktop/cascade/memories] |
| Auto-generated + workspace memories | `~/.codeium/windsurf/memories/` (workspace-specific entries beyond `global_rules.md`) | **Review** | [docs] |
| Global workflow templates | `~/.codeium/windsurf/windsurf/workflows/` | **Keep** (user-authored) | [verified dir exists; empty at scan time] |
| Reserved/unknown (empty on this machine) | `~/.codeium/windsurf/{recipes,brain,context_state}/` | unknown — treat as **Review** until purpose is confirmed | [verified — present but empty; no docs found] |
| Local file-edit tracker | `~/.codeium/windsurf/code_tracker/active/<project-basename>_<hash>/`, `code_tracker/history/` | **Safe** — Cascade's own working cache of recent edits; see Orphan detection re: the basename hint | [verified] |
| MCP server config | `~/.codeium/windsurf/mcp_config.json` | **Keep** — may contain secrets/env-var references for MCP servers | [docs: docs.devin.ai/desktop/cascade/mcp, confirms exact path] |
| Cascade engine user settings (protobuf, distinct from `User/settings.json`) | `~/.codeium/windsurf/user_settings.pb` | **Keep** | [verified] |
| Anonymous install id | `~/.codeium/windsurf/installation_id` | **Keep** (tiny) | [verified] |
| **Bundled "Windsurf Browser" runtime** (largest single item found on this machine: ~296 MB) | `~/.codeium/windsurf/ws-browser/` (`chromium-<rev>/`, `ffmpeg-<rev>/`), `ws-browser-extension/` (2.9 MB), `ws-browser-profile/` | **Safe** — a downloaded Chromium+ffmpeg runtime for the agentic browser-preview feature; redownloads on next use of that feature, not user data | [verified] |

### Global / per-user (Linux) — inferred from Electron/VS-Code-fork convention

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Editor app data root | `~/.config/Windsurf/` (same subtree shape as macOS `Application Support/Windsurf`) | mixed, same as macOS table | [docs+inferred] |
| Editor cache | `~/.cache/Windsurf/` | **Safe** | [inferred only — not corroborated for Windsurf specifically] |
| Extensions home | `~/.windsurf/` | same as macOS | [docs+inferred — same GitHub issue referenced below shows `~/.codeium` is unaffected by `$XDG_*`, implying the app does *not* fully follow XDG, which is consistent with keeping `~/.windsurf` and `~/.codeium` at fixed `$HOME`-relative paths regardless of OS] |
| Cascade engine root | `~/.codeium/windsurf/` (identical subtree to macOS) | mixed, same as macOS table | [docs+inferred; confirmed that `~/.codeium` is created at a fixed `$HOME`-relative path even when `$XDG_CONFIG_HOME` etc. are set — see `Exafunction/windsurf.vim#290`, "codeium creating $HOME/.codeium folder even though $XDG vars are set" ] |

### Global / per-user (Windows) — inferred from Electron/VS-Code-fork convention

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Editor app data root | `%APPDATA%\Windsurf\` (i.e. `C:\Users\<user>\AppData\Roaming\Windsurf`) | mixed, same subtree as macOS `Application Support/Windsurf` (`User\settings.json`, `User\globalStorage`, `User\workspaceStorage`, `logs`, `machineid`) | [docs+inferred — community file-path reference (`deepwiki.com/crispvibe/Windsurf-Tool`) tabulates this exact mapping; not an official Windsurf/Cognition source, treat as secondary] |
| Editor cache | `%LOCALAPPDATA%\Windsurf\Cache` per the same secondary source (note: on plain VS Code forks, Cache commonly lives *under* the Roaming data root instead — this secondary source's Local-vs-Roaming split is unconfirmed by an official doc) | **Safe** | [inferred only] |
| App executable (not user data — exclude from scan targets, but useful for identifying an install) | `%LOCALAPPDATA%\Programs\Windsurf\Windsurf.exe` (primary user-scope install); `%PROGRAMFILES%\Windsurf\Windsurf.exe` / `%PROGRAMFILES(X86)%\...` (fallback machine-scope installs) | n/a | [docs+inferred] |
| Extensions home | `%USERPROFILE%\.windsurf\` | same as macOS | [inferred only] |
| Cascade engine root incl. MCP config | `%USERPROFILE%\.codeium\windsurf\mcp_config.json` | **Keep** for `mcp_config.json`; rest of subtree mixed as macOS table | [docs — this exact Windows path is given by the official MCP doc, `docs.windsurf.com/windsurf/cascade/mcp` → `docs.devin.ai/desktop/cascade/mcp`] |

### Project-local

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Legacy single-file rules (still supported as a fallback) | `<repo>/.windsurfrules` | **Keep** — user-authored, meant to be committed | [docs] |
| Workspace rules (current format) | `<repo>/.windsurf/rules/*.md` (12,000 chars/file cap; discovered from cwd up to the git root) | **Keep** | [docs: docs.devin.ai/desktop/cascade/memories] |
| Slash-command workflow templates | `<repo>/.windsurf/workflows/*.md` (12,000-char cap, invoked as `/name`) | **Keep** | [docs + community] |
| Forward-looking rules location (Devin/Cognition rebrand; used as the *preferred* path, `.windsurf/rules` is now the "legacy fallback") | `<repo>/.devin/rules/*.md` | **Keep** | [docs — this is a notable finding: the docs already prefer `.devin/` over `.windsurf/` for new projects] |
| Project-level MCP/indexing overrides | *not found* — only the **global** `~/.codeium/windsurf/mcp_config.json` is documented; one low-quality secondary source mentioned a `.windsurf/settings.json` for indexing but I could not corroborate it against an official page | n/a | docs silent — do not assume this path exists |
| Enterprise/admin system-wide rules (not project- or user-scoped; listed for completeness, aikill should not touch these) | macOS `/Library/Application Support/Devin/rules/*.md`; Linux/WSL `/etc/devin/rules/*.md`; Windows `C:\ProgramData\Devin\rules\*.md` | **Keep** (admin-managed, outside `$HOME` and outside any project — out of scope for aikill's scan roots) | [docs] |

## Session/conversation transcript summary

Cascade's actual conversation data is **not** stored as readable text files: it's binary protobuf,
one file per conversation, at `~/.codeium/windsurf/cascade/<uuid>.pb`, with a second, apparently
related store at `~/.codeium/windsurf/implicit/<uuid>.pb`. Filenames are UUIDs with **no embedded
timestamp** — age/staleness must come from filesystem mtime, not the name. No `.proto` schema or
official doc describing the byte format was found; treat the format as opaque and size/mtime as
the only readable signals aikill can use. A much smaller, secondary trace of chat UI state (which
webview panel was open, not the transcript) lives in each workspace's own
`workspaceStorage/<hash>/state.vscdb` under the key `memento/webviewView.windsurf.chatPanelView`.

## Orphan-detection signal

**Reliable, documented-by-convention** (same mechanism as plain VS Code, Cursor, VSCodium):
`User/workspaceStorage/<hash>/workspace.json` contains `{"folder": "file:///abs/path/to/project"}`
(or a `vscode-remote://dev-container%2B...` URI for dev-container workspaces, which encodes the
container's `workspaceFolder` as base64-in-URL — decodable but points at a path *inside* the
container, not the host, so it can't be checked against the host filesystem). For plain
`file://` folders: if the decoded path no longer exists on disk, that
`workspaceStorage/<hash>/` directory (and everything under it — `state.vscdb`, chat panel
memento, local edit history) is orphaned and safe to delete. This was verified directly: six
`workspaceStorage` entries were inspected, each with a `workspace.json` naming a concrete host or
container path.

**Weak/heuristic only**: `~/.codeium/windsurf/code_tracker/active/<project-basename>_<hash>/` —
the directory name embeds a truncated, sanitized project folder basename (observed: `nx_<40-hex>`
for a project literally named `nx`) plus what looks like a hash suffix. This gives a *hint*
(grep known project basenames) but not a definitive check, since the hashing algorithm is
undocumented and can't be recomputed from a candidate path to confirm a match.

**Not usable without more reverse engineering**: `~/.codeium/windsurf/database/<hash>/` (the
per-workspace embedding index). No plaintext path file sits next to it, and on this machine its
hash (`9c0694567290725d9dcba14ade58e297`) did **not** match any of the `workspaceStorage/<hash>`
directory names for the same set of open projects — meaning it uses a different, undocumented
hashing scheme than VS Code's own workspace-storage hash. Without a documented algorithm (none
found publicly), aikill cannot map a `database/<hash>` directory back to a specific project path
by inspection alone; either skip orphan-detection for this subpath (treat it as global cache,
Safe-to-delete on its own terms, independent of any single project's lifetime) or fall back to a
much fuzzier mtime-proximity heuristic against known workspace-open times.

The `cascade/*.pb` and `implicit/*.pb` session files carry **no visible project association** at
the filesystem level (UUID filenames, opaque binary contents) — decoding the protobuf would be
needed to recover a project path, which is out of scope here since no schema is public. Treat them
as global/unattributed Review items, not orphan-detectable per project.

Project-local `.windsurf/`, `.windsurfrules`, `.devin/rules/` have no separate orphan-detection
need: they live inside the project directory itself, so if the project/repo is gone, they're gone
with it — there is nothing left on disk to detect as "orphaned" on that side.

## Open questions / docs-silent areas

- No official doc describes the `cascade/*.pb` / `implicit/*.pb` binary schema, or the purpose of
  the empty `brain/`, `context_state/`, `recipes/` directories found on this machine.
- No official Linux-specific path was found; the Linux paths above are convention + a GitHub-issue
  corroboration that `~/.codeium` ignores `$XDG_*`, not a docs.windsurf.com/docs.devin.ai page.
  Linux `~/.config/Windsurf` / `~/.cache/Windsurf` are inferred, not confirmed.
- Windows `Cache` location (`%LOCALAPPDATA%\Windsurf\Cache` vs. under `%APPDATA%\Windsurf\...\Cache`)
  is only sourced from a third-party file-path reference site, not an official doc — flagged
  explicitly above as unconfirmed.
- Whether a project-local `.windsurf/settings.json` (indexing overrides) actually exists is
  unconfirmed — only mentioned in one low-quality secondary source, not in official docs.
- The Windsurf → "Devin Desktop" rebrand is in progress in the docs but not (yet, as of this
  research) reflected in the installed app's bundle id or on-disk directory names on this machine.
  A future aikill release may need a second adapter pass once Cognition ships the rename to actual
  installs (watch for `~/Library/Application Support/Devin Desktop` / `com.cognition.devindesktop`
  or similar superseding the `Windsurf` / `com.exafunction.windsurf` names used throughout this
  document).

## Sources

- https://docs.windsurf.com/ → redirects to https://docs.devin.ai/desktop (Windsurf docs now
  served under the Devin Desktop docs, post-Cognition-acquisition)
- https://docs.windsurf.com/windsurf/cascade/memories → https://docs.devin.ai/desktop/cascade/memories
  (global rules path, workspace rules paths incl. `.devin/rules` preferred / `.windsurf/rules`
  legacy / `.windsurfrules` legacy-single-file, enterprise system-rules paths, char limits)
- https://docs.windsurf.com/windsurf/cascade/mcp → https://docs.devin.ai/desktop/cascade/mcp
  (`~/.codeium/windsurf/mcp_config.json`, incl. explicit Windows path)
- https://docs.windsurf.com/troubleshooting/windsurf-gathering-logs → https://docs.devin.ai/desktop/troubleshooting/windsurf-gathering-logs
  (log retrieval via Command Palette / Cascade panel; page itself does not give on-disk log paths)
- https://docs.windsurf.com/context-awareness/local-indexing-faq → https://docs.devin.ai/desktop/context-awareness/local-indexing-faq
  (confirms local indexing is on by default, incremental, capped at 10,000 files; no on-disk path
  given in the doc — path was found by direct inspection instead)
- https://github.com/Exafunction/windsurf.vim/issues/290 — "codeium creating $HOME/.codeium folder
  even though $XDG vars are set" (corroborates fixed `~/.codeium` location regardless of Linux XDG
  config)
- https://github.com/Exafunction/codeium/issues/239 — `.windsurf/rules` in `.gitignore` breaks rule
  loading (supports treating `.windsurf/rules` as meant to be tracked/committed)
- https://sordyl.dev/dev-bites/fully-removing-windsurf-on-macos/ — community uninstall guide;
  cross-checked against direct inspection of this machine (`~/Library/Preferences/com.exafunction.windsurf.plist`
  and `~/Library/HTTPStorages/com.exafunction.windsurf*` confirmed present; `~/Library/Caches/com.exafunction.windsurf`
  not present on this machine at scan time but is the documented convention)
- https://deepwiki.com/crispvibe/Windsurf-Tool/9.4-file-paths-and-locations — third-party generated
  reference table for macOS/Windows paths; used only to corroborate the Windows `%APPDATA%\Windsurf`
  mapping, flagged as secondary/unofficial throughout
- Direct inspection of a live Windsurf install on this research machine (macOS): `find`, `du -sh`,
  `sqlite3` queries against `state.vscdb` files, `file` on `.pb`/`.sqlite` payloads — this is the
  primary source for every row marked **[verified]** above.

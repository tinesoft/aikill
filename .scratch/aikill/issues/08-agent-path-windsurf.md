Type: research
Status: resolved

## Question

What on-disk paths does **Windsurf** (formerly Codeium) use for config, cache, logs, and
session/chat history, on macOS, Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory (e.g. `.windsurf/`) — what lives in it.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full findings: [`research/agent-path-windsurf.md`](../research/agent-path-windsurf.md).
Researched primarily by inspecting a live Windsurf install directly (macOS) plus
docs.windsurf.com, which now 307-redirects every page to `docs.devin.ai/desktop/...` — Cognition
(Devin's maker) acquired Windsurf mid-2025 and has folded its docs into "Devin Desktop" docs, but
on-disk names are still literally `Windsurf` / `com.exafunction.windsurf` / `.codeium` today.

**Global (macOS, verified directly)**: editor/VS-Code-fork state under
`~/Library/Application Support/Windsurf/` (settings, `workspaceStorage/<hash>/`, logs, Electron
caches — all `Safe` except settings/globalStorage which are `Keep`); OS-level cache/prefs under
`~/Library/Caches/com.exafunction.windsurf*` and `~/Library/Preferences/com.exafunction.windsurf.plist`;
extensions home `~/.windsurf/`; and the Cascade/Codeium AI-engine root `~/.codeium/windsurf/`,
which holds the two biggest reclaimable items found — a 296 MB bundled Chromium+ffmpeg for the
"Windsurf Browser" feature (`ws-browser/`, `Safe`) and a 222 MB local semantic code index
(`database/<hash>/.../embedding_database.sqlite`, `Safe`, rebuilds on demand) — plus
`mcp_config.json` (`Keep`), `memories/global_rules.md` (`Keep`, 6,000-char global rules file), and
session data (see below). Linux/Windows paths follow the standard Electron/VS-Code-fork convention
(`~/.config/Windsurf`, `%APPDATA%\Windsurf`) plus the same `~/.codeium/windsurf/` /
`%USERPROFILE%\.codeium\windsurf\` tree (the latter's `mcp_config.json` path is the one Windows
path an official doc gives explicitly); neither was directly verified on-machine, so they're
marked lower-confidence in the research file.

**Project-local**: `.windsurfrules` (legacy single file) and `.windsurf/rules/*.md` /
`.windsurf/workflows/*.md` (current format) are all `Keep` — user-authored and meant to be
committed to git. Docs already list `.devin/rules/*.md` as the *preferred* location going forward,
with `.windsurf/rules` demoted to "legacy fallback" — an early signal of the same rebrand.

**Session/conversation transcripts**: not plain text — binary protobuf, one file per conversation
at `~/.codeium/windsurf/cascade/<uuid>.pb` (`Review`), plus a same-shaped `implicit/<uuid>.pb`
store. Filenames are UUIDs with no embedded timestamp; use mtime for staleness. Schema is
undocumented (no public `.proto`).

**Orphan detection**: reliable signal is the standard VS-Code-fork one —
`workspaceStorage/<hash>/workspace.json` names the project's folder path; if that path no longer
exists, the whole `workspaceStorage/<hash>/` dir is orphaned. Verified directly (6 workspace
entries inspected, each with a `workspace.json` naming a concrete path). Weaker/heuristic-only
signal: `code_tracker/active/<project-basename>_<hash>/` embeds a truncated project name in the
dirname. Not usable: the embedding-index `database/<hash>/` uses a different, undocumented hash
that did not match the corresponding `workspaceStorage` hash on this machine, so it can't be
mapped back to a project without reverse-engineering Codeium's hashing scheme (no source found).


# Research: Trae on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/26-agent-path-trae.md`

## Method & sourcing notes

- **Trae was not installed** on this research machine (macOS) — no direct-inspection primary
  source was available (unlike the Windsurf ticket). Everything below is sourced from official
  docs and one piece of third-party source code that reads Trae's on-disk data.
- **Primary source: official docs at `docs.trae.ai`**. The site is a client-rendered SPA — a
  plain `curl`/`WebFetch` of the URL returns an empty React shell with no text. Content was
  retrieved via the `r.jina.ai` reader proxy (which executes JS and returns rendered text) against
  the same `docs.trae.ai` URLs; the underlying source is still docs.trae.ai, the proxy is just a
  rendering step. Paths and quotes below marked **[docs]** came from this.
- **Primary source: third-party extension source code.** The "TraeChats Exporter" VS Code
  extension (`yuanjing.trae-chats-exporter`, GitHub `yuanjing001/trae-chats-exporter`) reads
  Trae's chat data directly; its `src/utils.ts` was fetched from GitHub raw and inspected. This is
  the single most concrete artifact found — it hardcodes the exact macOS path, the SQLite table
  name, and the storage keys Trae's own UI uses. Marked **[3rd-party source, verified in repo]**.
- **Secondary sources**: a data-collection/telemetry teardown blog (unit221b.com), community
  install guides, and search-result summaries. Marked **[secondary]** and treated as lower
  confidence, used only to corroborate or fill gaps docs left silent.
- **Windows and Linux**: no direct install to inspect on any OS. Windows paths are explicitly
  given by the official docs for the two most important items (MCP config, `ModularData`, skills)
  — those are marked **[docs]**. The Linux path for `ModularData` specifically is **not** given by
  any doc found; it is extrapolated from the confirmed Linux `User/mcp.json` path plus Trae's
  otherwise-consistent Electron/VS-Code-fork convention, and is explicitly flagged **[inferred
  only — not documented]** in the table below. Do not treat it as fact.
- **Two distinct chat-storage layers exist** and neither doc source cross-references the other —
  see "Session/conversation transcript summary" below for why this matters for aikill.

## Path table

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes,
logs), **Review** (session/conversation history the user may want to keep), **Keep** (live config,
credentials, anything matching a keep-list; never delete without `--force`).

### Global / per-user (macOS)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Editor app data root (Electron `userData`, standard VS-Code-fork layout) | `~/Library/Application Support/Trae/` | mixed (see subpaths) | [docs — confirmed as the root for `User/`, `ModularData/`; also independently named in a telemetry teardown] |
| Editor settings (standard VS-Code-fork sibling of confirmed `User/mcp.json`, not independently confirmed by name) | `.../Trae/User/settings.json`, `keybindings.json` | **Keep** | [inferred — extremely high confidence given `User/mcp.json` is confirmed to live in the same `User/` dir, but the settings.json path itself was not quoted by any source found] |
| Global MCP server config | `.../Trae/User/mcp.json` | **Keep** — may hold secrets/env references for MCP servers; docs explicitly call this "the **only** configuration the AI agent can access" (project-level `mcp.json` is described elsewhere as not agent-accessible / experimental) | [docs — ToolUniverse's Trae setup guide, corroborated] |
| Per-workspace UI/session state (standard VS-Code-fork `workspaceStorage`) | `.../Trae/User/workspaceStorage/<hash>/state.vscdb` | **Review** — contains chat session data, see below | [3rd-party source, verified in repo: `trae-chats-exporter/src/utils.ts` hardcodes `path.join(os.homedir(), 'Library/Application Support/Trae/User/workspaceStorage')` and opens `<hash>/state.vscdb`] |
| Per-workspace `workspace.json` naming the project folder (standard VS-Code-fork mechanism, sibling of `state.vscdb` in every fork inspected for other agent tickets) | `.../Trae/User/workspaceStorage/<hash>/workspace.json` | n/a (orphan-detection signal) | [inferred — not independently quoted for Trae, but this file is structurally required by the same `workspaceStorage/<hash>/` directories the exporter tool confirms exist; see Orphan detection] |
| Global extension storage (standard VS-Code-fork sibling of `workspaceStorage`) | `.../Trae/User/globalStorage/` | **Keep**-leaning mixed | [inferred only — not directly named in any source found] |
| **AI-agent database root ("TraeCode" chat engine)** | `~/Library/Application Support/Trae/ModularData/` | **Review** — official troubleshooting doc: deleting it "will result in the loss of all AI chat-related data, including chat history, unaccepted code changes, and snapshot data" | [docs — `docs.trae.ai/ide/troubleshoot-general-issues`, "Service is unavailable" section, quoted verbatim below] |
| AI-agent code-revert snapshots (subfolder of the above) | `~/Library/Application Support/Trae/ModularData/ai-agent/snapshot/` | **Review** — "snapshot data used to revert to the state before a specific chat took place"; docs give this as a separate, narrower fix for a "code reverts to a previous version after restart" bug | [docs — same troubleshooting page, separate section] |
| Skills directory | `~/.trae/skills/` | **Review/Keep** — user- or agent-installed skill packages; may be re-fetchable from source (e.g. a git clone) but treat as user data until confirmed regenerable | [docs — ToolUniverse setup guide + `docs.trae.ai/ide/skills`] |
| Extensions/config home (VS-Code-fork convention, analogous to `~/.vscode`) | `~/.trae/` | mixed (holds `skills/` above; possibly `extensions/`) | [docs confirm `~/.trae/skills/`; an `extensions/` sibling was not independently confirmed — inferred only] |
| User-level MCP config (**conflicts with the confirmed `User/mcp.json` above**) | `~/.trae/mcp.json` | n/a — do not trust without further verification | [secondary, contradicted by docs — one search-result summary claimed this as "user-level" MCP config while the ToolUniverse doc explicitly names `.../Trae/User/mcp.json` as "the **only** configuration the AI agent can access." Likely this secondary source is describing an older version or is simply wrong. Flagged, not included as a scan target.] |
| OS-level app cache (Electron convention; bundle id unconfirmed) | `~/Library/Caches/<bundle-id>/` | **Safe** | [inferred only — no source gives the exact bundle id or confirms this path exists for Trae] |
| App bundle (not user data — exclude from scan targets) | `/Applications/Trae.app` | n/a | [secondary — unit221b.com teardown] |

### Global / per-user (Windows) — docs give the two most important paths explicitly

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Editor app data root | `%APPDATA%\Trae\` (i.e. `C:\Users\<user>\AppData\Roaming\Trae\`) | mixed, same subtree shape as macOS `Application Support/Trae` | [inferred from confirmed subpaths below; the root itself matches every other VS-Code-fork convention] |
| Global MCP server config | `%APPDATA%\Trae\User\mcp.json` | **Keep** | [docs — ToolUniverse setup guide gives this exact Windows path] |
| AI-agent database root | `%USERPROFILE%\AppData\Roaming\Trae\ModularData\` | **Review** | [docs — same troubleshooting page as macOS, gives this exact Windows path] |
| AI-agent snapshot data | `%USERPROFILE%\AppData\Roaming\Trae\ModularData\ai-agent\snapshot\` | **Review** | [docs] |
| Skills directory | `%APPDATA%\Trae\skills` (i.e. `C:\Users\<user>\AppData\Roaming\Trae\skills`) | **Review/Keep** | [docs — ToolUniverse setup guide] |
| App install location | `C:\Program Files\Trae` | n/a (not user data) | [secondary — zoer.ai install guide; not an official doc] |

### Global / per-user (Linux) — mostly inferred, one path confirmed

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Global MCP server config | `~/.config/Trae/User/mcp.json` | **Keep** | [docs — ToolUniverse setup guide gives this exact Linux path, confirming the `~/.config/Trae/` root and the `User/` subtree by name] |
| Editor app data root (rest of subtree) | `~/.config/Trae/` (same subtree shape as macOS/Windows) | mixed | [inferred from the confirmed `User/mcp.json` sibling above] |
| **AI-agent database root** | `~/.config/Trae/ModularData/` | **Review**, if the path guess is correct | **[inferred only — not documented anywhere found.** The troubleshooting doc that gives macOS and Windows `ModularData` paths explicitly does **not** give a Linux path — it lists only "mac OS" and "Windows" in that section. This Linux path is a plausible extrapolation (same relative structure as the confirmed `~/.config/Trae/User/mcp.json`) but should be verified against a real Linux install before aikill treats it as a scan target.] |
| Skills directory | `~/.trae/skills/` | **Review/Keep** | [docs — explicitly states "macOS/Linux: `~/.trae/skills/`"] |

### Project-local (`<repo>/.trae/`)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Project rules (current format; supports nested subfolders up to 3 levels deep, read recursively) | `<repo>/.trae/rules/project_rules.md` (+ arbitrary `.md` files in subfolders) | **Keep** — user-authored, meant to be committed to the repo | [docs — `docs.trae.ai/ide/rules`] |
| Project-level MCP config (**experimental**; one doc explicitly says the agent "cannot access" this — only the global `User/mcp.json` is used) | `<repo>/.trae/mcp.json` | **Keep** if present, but low practical relevance since docs say it's not consumed by the agent | [docs — `docs.trae.ai/ide/add-mcp-servers` names this path; ToolUniverse doc separately warns it's non-functional/experimental] |
| Project skill packages | `<repo>/.trae/skills/<skill_name>/` | **Keep** — user- or team-authored, "copy templates into their `.trae/` directory" per docs | [docs] |
| Personal/user rules (global, not project) | not project-local — created via Settings UI; **exact on-disk file path for `user_rules.md` was not found in any doc** | n/a | docs silent — the docs describe personal rules as applying "in all of the user's projects" (i.e. stored globally) but never state the file's on-disk path. Do not assume `~/.trae/rules/user_rules.md`; that is an unverified guess by pattern-matching only. |

## Session/conversation transcript summary

Two separate, apparently unrelated storage mechanisms were found — no source cross-references
the other, so aikill should probably treat them as two independent adapters rather than one:

1. **Standard VS-Code-fork workspace state**: `User/workspaceStorage/<hash>/state.vscdb`, an
   SQLite `ItemTable` keyed by string. The chat sidebar's data is stored under the key
   `memento/icube-ai-agent-storage` ("icube" appears to be Trae's internal engine/codename). The
   exporter tool's source also falls back to older/alternate keys it has seen in the wild:
   `chat.ChatSessionStore.index`, `ChatStore`, `memento/icube-ai-chat-storage-<numeric-id>`,
   `memento/icube-ai-ng-chat-storage-<numeric-id>` — suggesting the storage key has changed across
   Trae versions, so aikill should not hard-code a single key if it ever needs to parse this data,
   only detect the file's presence/size/mtime. **[3rd-party source, verified in repo]**
2. **"TraeCode" AI-agent database**: `ModularData/` (SQLite, undocumented schema; docs only
   describe it operationally — "delete this to fix a broken chat box, you'll lose chat history").
   This is confirmed **global to the whole Trae install**, not obviously namespaced per
   project/workspace the way `workspaceStorage/<hash>/` is — the doc's fix instructs deleting the
   *entire* `ModularData` folder to clear "TraeCode's databases" (plural, unqualified), with no
   mention of a per-workspace subfolder to delete individually. `ModularData/ai-agent/snapshot/`
   is the one named subfolder, holding code-revert checkpoints tied to specific chat sessions.
   **[docs]**

Neither store's schema is public. No `.proto`/SQL-schema doc, no first-party format
specification was found for either the `state.vscdb` chat blob or `ModularData`'s SQLite files.
Staleness must come from file mtime, not filenames (workspace hashes and `ModularData`'s internal
files have no visible timestamp in their names).

## Orphan-detection signal

**Likely reliable, but not independently verified for Trae** (same mechanism as plain VS Code,
Cursor, Windsurf — all VS-Code forks): `User/workspaceStorage/<hash>/workspace.json` should
contain the workspace's folder path (`{"folder": "file:///abs/path"}` in every other fork
examined in this research series). If that path no longer exists on disk, the whole
`workspaceStorage/<hash>/` directory — including the `state.vscdb` chat data described above — is
orphaned and safe to delete. **This was not confirmed by direct inspection or by an explicit doc
quote for Trae specifically** (no Trae install was available, and no source dumped the contents of
a real `workspace.json`); it's inferred with high confidence from the fact that the exporter tool
already confirms `workspaceStorage/<hash>/` directories exist and follow the SQLite/`state.vscdb`
shape common to every VS-Code fork. Flag this as "assumed, verify against a real install before
shipping."

**Not usable / docs-silent**: `ModularData/` gives no indication of being partitionable by
project. There is no documented per-workspace subfolder, no path-to-project mapping file, and the
official fix for a broken chat box is to delete the folder wholesale (losing *all* chat history
across every project, not just one). Until a real install can be inspected to check whether
`ModularData` has internal per-workspace keys/tables, aikill should **not** attempt orphan
detection on `ModularData` — either treat it as a single global Review-risk item independent of
any one project's lifetime, or skip it from automatic orphan-based deletion entirely and only
offer it as a manual "clear all Trae chat history" action.

Project-local `.trae/rules/`, `.trae/mcp.json`, `.trae/skills/` need no separate orphan-detection
logic — they live inside the project directory itself, so they disappear along with the project
when the repo is deleted; there's nothing left on disk to detect as "orphaned" independently.

## Open questions / docs-silent areas

- No official doc gives a Linux path for `ModularData`. The `~/.config/Trae/ModularData/` path in
  the table above is an inference from pattern-consistency only — **not confirmed**.
- No official doc states the on-disk path for personal/global `user_rules.md` (only that personal
  rules apply globally across projects and are edited via a Settings UI).
- No schema/format documentation exists for either `state.vscdb`'s chat blob or `ModularData`'s
  SQLite contents; both are opaque binary/SQLite data as far as any source found here goes.
- Whether `ModularData` is internally partitioned per-workspace (which would make targeted, safe
  per-project cleanup possible) is unknown — the only official guidance treats it as an
  all-or-nothing wipe.
- No confirmed OS-level cache path (`~/Library/Caches/<bundle-id>`) — the exact macOS bundle
  identifier for Trae was not found in any source consulted.
- The relationship between the `~/.trae/mcp.json` claim (one low-quality secondary source) and the
  docs-confirmed `User/mcp.json` global config is unresolved; treat `~/.trae/mcp.json` as unverified
  and possibly incorrect/outdated.
- Trae was not installed on the research machine, so **nothing in this document was verified by
  direct filesystem inspection** — unlike the Windsurf research, which had a live install to check
  against. Confidence here rests entirely on the official docs (rendered via a JS-executing proxy,
  since the docs site is a client-rendered SPA that returns no text to a plain fetch) plus one
  piece of third-party source code. Before shipping a Trae adapter, aikill should get a real
  install on each OS and cross-check every path in this file.

## Sources

- `docs.trae.ai/ide/troubleshoot-general-issues` (via `r.jina.ai` reader proxy, since the docs
  site is a client-rendered SPA that returns an empty shell to a plain HTTP fetch) — primary
  source for `ModularData` (macOS + Windows paths, no Linux path given), the
  `ModularData/ai-agent/snapshot/` subfolder, and confirmation that clearing it destroys chat
  history/unaccepted code changes/snapshot data.
- `docs.trae.ai/ide/rules` (via reader proxy) — `.trae/rules/project_rules.md`, nested-subfolder
  support (3 levels), personal-vs-project rule precedence; **silent on personal rule file path**.
- `docs.trae.ai/ide/add-mcp-servers` (via reader proxy) — project-level `.trae/mcp.json` path;
  silent on global config path (found instead via the ToolUniverse doc below).
- `docs.trae.ai/ide/skills` and the ToolUniverse setup guide
  (`raw.githubusercontent.com/mims-harvard/ToolUniverse/main/skills/setup-tooluniverse/TRAE.md`)
  — the single most complete cross-platform table found: gives macOS, Windows, **and** Linux paths
  together for both the global `User/mcp.json` and the `skills/` directory, which is why those two
  items have the highest confidence rating in this document.
- `github.com/yuanjing001/trae-chats-exporter`, specifically
  `raw.githubusercontent.com/yuanjing001/trae-chats-exporter/main/src/utils.ts` — third-party
  extension source code, fetched and inspected directly; hardcodes the macOS
  `Library/Application Support/Trae/User/workspaceStorage` path, opens each workspace's
  `state.vscdb`, queries the SQLite `ItemTable`, and lists the known/legacy chat-storage keys
  (`memento/icube-ai-agent-storage` and four fallbacks). This is the only source that reaches
  below "a folder exists" to an actual table/key name.
- `blog.unit221b.com/dont-read-this-blog/unveiling-trae-bytedances-ai-ide-and-its-extensive-data-collection-system`
  (via reader proxy) — telemetry teardown; corroborates `~/Library/Application Support/Trae/` as
  the config/device-id storage root and `/Applications/Trae.app` as the bundle path; does not give
  further on-disk detail.
- Secondary, lower-confidence corroboration only (not independently relied upon for any path in
  the tables above unless explicitly flagged `[secondary]`): `www.trae.ai/privacy-policy`,
  `techradar.com` and `cybernews.com` coverage of Trae's telemetry practices, `zoer.ai`'s Windows
  install guide (`C:\Program Files\Trae` default install path).

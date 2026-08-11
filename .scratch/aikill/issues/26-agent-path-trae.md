Type: research
Status: resolved

## Question

What on-disk paths does **Trae** (ByteDance's AI-native IDE) use for config, cache, logs, and
session/chat history, on macOS, Linux, and Windows? Trae is a full editor (reportedly VS-Code-
based, similar to Cursor/Windsurf), so check both standard VS-Code-fork `globalStorage`/
`workspaceStorage` conventions and any Trae-specific directories layered on top. Same breakdown as
the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at trae.ai, changelogs, or the tool's own config-loading code
if source is available) over blog posts. Where docs are silent, say so explicitly rather than
guessing.

## Answer

Full findings: [`research/agent-path-trae.md`](../research/agent-path-trae.md).

Trae was not installed on the research machine, so this is doc- and source-code-sourced (no
direct-inspection primary source, unlike the Windsurf ticket). `docs.trae.ai` is a client-rendered
SPA and returns no text to a plain fetch; content was retrieved via a JS-executing reader proxy.

**Global, confirmed by docs across all three OSes**: global MCP config at
`~/Library/Application Support/Trae/User/mcp.json` (macOS) / `%APPDATA%\Trae\User\mcp.json`
(Windows) / `~/.config/Trae/User/mcp.json` (Linux) — **Keep**, docs call this "the only
configuration the AI agent can access." Skills directory `~/.trae/skills/` (macOS/Linux) /
`%APPDATA%\Trae\skills` (Windows) — **Review/Keep**.

**AI-agent database ("TraeCode" engine)**: `ModularData/` under the same app-data root (macOS +
Windows paths given explicitly by the official troubleshooting doc; **no Linux path documented
anywhere** — inferred only as `~/.config/Trae/ModularData/`, unverified). Docs state deleting it
"will result in the loss of all AI chat-related data, including chat history, unaccepted code
changes, and snapshot data" — **Review**. A named subfolder `ModularData/ai-agent/snapshot/` holds
code-revert checkpoints. Critically, docs give no evidence this store is partitioned per
project/workspace — the official fix for a broken chat box wipes it wholesale, so **aikill should
not attempt per-project orphan detection on `ModularData`** without further verification.

**Separate, older-convention layer**: standard VS-Code-fork `User/workspaceStorage/<hash>/state.vscdb`
also holds chat data, confirmed by inspecting the source of a third-party "TraeChats Exporter" VS
Code extension on GitHub — it hardcodes the macOS path and queries SQLite `ItemTable` key
`memento/icube-ai-agent-storage` (plus four legacy fallback keys, implying the key has changed
across Trae versions). This is the standard VS Code fork mechanism, so the usual
`workspace.json`-names-the-folder orphan-detection trick likely applies here — but this was
**not independently verified** for Trae (no real `workspace.json` was inspected).

**Project-local** `<repo>/.trae/`: `rules/project_rules.md` (+ nested subfolders, 3 levels deep) —
**Keep**, user-authored. `mcp.json` — project-level MCP config, but one doc says the agent "cannot
access" it (experimental/non-functional). `skills/<skill_name>/` — **Keep**, user/team-authored.

**Docs-silent gaps** (called out explicitly rather than guessed): no on-disk path for global
`user_rules.md`; no Linux `ModularData` path; no schema for either chat-storage layer; no
confirmed OS-level cache path/bundle id; whether `ModularData` is per-project partitioned
internally. See the research file's "Open questions" section for the full list. Recommend
verifying every path against a real install (all three OSes) before shipping a Trae adapter.


Type: research
Status: resolved

## Question

What on-disk paths does **GitHub Copilot** use for config, cache, logs, and session/chat history, on
macOS, Linux, and Windows?

Copilot has multiple surfaces (VS Code / JetBrains extension chat state, the `gh copilot` CLI
extension, `copilot-language-server` cache) — figure out **which surface(s)** actually leave
meaningful on-disk state worth scanning, and scope the answer to those. Same breakdown as the other
agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming, if applicable.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full findings: [`.scratch/aikill/research/agent-path-copilot.md`](../research/agent-path-copilot.md).

**Which surfaces to scan**: three, not the four implied by the ticket. The old `gh copilot` CLI extension
(`gh copilot suggest`/`explain`) is deprecated (Oct 25, 2025) and leaves no real on-disk footprint — skip it.
`copilot-language-server` isn't an independent surface either; it's a shared backend other editors drive over
stdio, with no cache of its own. The three real surfaces are: **VS Code/Insiders extension**
(`github.copilot-chat`), the new standalone **Copilot CLI** (`@github/copilot` npm package, binary `copilot` —
an agentic terminal tool, not the old `gh` extension), and **JetBrains + other LSP-editor integrations** which
share `~/.config/github-copilot` (`%LOCALAPPDATA%\github-copilot` on Windows).

**Global state**: Copilot CLI keeps config+sessions in `~/.copilot` (~10 MB: `settings.json`, `session-state/
<uuid>/`, `session-store.db`, `permissions-config.json`, `logs/`) plus a **separate, much larger** versioned
binary/package cache (`~/Library/Caches/copilot/pkg/<platform>/<version>/`, observed 121–166 MB *per version*,
multiple versions accumulate — the single biggest reclaim target found). VS Code's `github.copilot-chat`
globalStorage held 63 MB on inspection: a SQLite `session-store.db` (chat/session history) plus regenerable
embeddings caches. JetBrains/LSP-editor home (`~/.config/github-copilot`) is small but holds `apps.json` — a
**live OAuth token** — which must never be auto-deleted.

**Project-local**: none in the Claude-Code/Codex sense. Copilot writes no cache/session folder into the repo;
the only project-local files (`.github/copilot-instructions.md`, `.github/copilot/settings*.json`) are
user-authored and normally git-tracked, so out of scope for a leftover scanner.

**Risk verdicts**: binary/package caches, embeddings caches, logs, index DBs → Safe. Session/chat transcripts
→ Review. Auth tokens, MCP OAuth data, user-authored instructions/settings, agent/skill definitions → Keep.
Full per-path table in the research file.

**Orphan detection**: strong signal on three of the four state stores — Copilot CLI's
`session-state/<uuid>/workspace.yaml` has a plain `git_root`/`cwd` field; `permissions-config.json` has a
`locations` map keyed by absolute project path; VS Code's `session-store.db` has a queryable `sessions.cwd`/
`sessions.repository` column (confirmed via `sqlite3 .schema` on a live install). VS Code's
`workspaceStorage/<hash>/workspace.json` also carries the original folder URI — VS Code itself has no
built-in cleanup for this ([microsoft/vscode#305818](https://github.com/microsoft/vscode/issues/305818)), a
gap aikill can fill. No signal found for the `~/.cache/github-copilot/project-context/` embeddings cache — its
directory names are `basename+truncated-hash`, not resolvable back to a path from docs alone; treat as
safe-to-delete by staleness rather than orphan-matching.


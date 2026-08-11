Type: research
Status: open

## Question

What on-disk paths does **Kilo Code** (the open-source VS Code extension) use for config, cache,
logs, and session/chat history, on macOS, Linux, and Windows? Kilo Code is IDE-based (a VS Code
extension, reportedly a Cline/Roo Code fork), so check both VS Code's standard `globalStorage`/
`workspaceStorage` conventions and any Kilo-specific directories layered on top (spec-kit's
integration notes mention it installs commands into `.kilo/commands`). Same breakdown as the other
agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at kilocode.ai, the `Kilo-Org/kilocode` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


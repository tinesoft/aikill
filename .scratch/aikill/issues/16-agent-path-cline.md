Type: research
Status: open

## Question

What on-disk paths does **Cline** (the open-source VS Code extension, formerly "Claude Dev") use
for config, cache, logs, and session/chat history, on macOS, Linux, and Windows? Cline is IDE-based
(a VS Code extension), so — like Continue/Cursor/Windsurf before it — check both VS Code's standard
`globalStorage`/`workspaceStorage` conventions and any Cline-specific directories layered on top.
Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. `.clinerules`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at docs.cline.bot, the `cline/cline` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


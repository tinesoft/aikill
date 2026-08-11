Type: research
Status: open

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


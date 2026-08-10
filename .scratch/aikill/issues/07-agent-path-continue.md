Type: research
Status: open

## Question

What on-disk paths does **Continue** (the open-source IDE extension) use for config, cache, logs,
and session/chat history, on macOS, Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory (Continue is known for a `~/.continue` directory —
  confirm exact contents/subpaths), and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


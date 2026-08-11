Type: research
Status: open

## Question

What on-disk paths does **Zed**'s built-in AI agent use for config, cache, logs, and
session/thread history, on macOS, Linux, and Windows? Zed is a full editor with agent features
built in (not just an extension), so distinguish Zed's general editor state from anything specific
to its AI-agent panel/threads. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/thread transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at zed.dev, the `zed-industries/zed` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


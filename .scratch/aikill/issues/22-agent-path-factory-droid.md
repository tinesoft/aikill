Type: research
Status: open

## Question

What on-disk paths does **Factory Droid** (Factory AI's CLI agent, binary `droid`) use for config,
cache, logs, and session history, on macOS, Linux, and Windows? Same breakdown as the other agent
tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. `.factory/`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at docs.factory.ai, changelogs, or the tool's own config-
loading code if source is available) over blog posts. Where docs are silent, say so explicitly
rather than guessing.

## Answer


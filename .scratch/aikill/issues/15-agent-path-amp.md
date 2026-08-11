Type: research
Status: open

## Question

What on-disk paths does **Amp** (Sourcegraph's CLI coding agent) use for config, cache, logs, and
session/thread history, on macOS, Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/thread transcript location and naming (Amp calls conversations "threads" — confirm
  whether that terminology maps to a distinct on-disk file per thread).
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at ampcode.com, changelogs, or the tool's own source/config-
loading code) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


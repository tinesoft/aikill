Type: research
Status: open

## Question

What on-disk paths does **Devin for Terminal** (Cognition's CLI coding agent) use for config,
cache, logs, and session history, on macOS, Linux, and Windows? Note: the Windsurf research ticket
already found that Cognition (Devin's maker, which acquired Windsurf in 2025) is folding
`.windsurf/rules/` into a new preferred `.devin/rules/` location — cross-check whether Devin for
Terminal's own config overlaps with or is fully independent of that. Same breakdown as the other
agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. `.devin/`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at docs.devin.ai, changelogs, or the tool's own config-loading
code if source is available) over blog posts. Where docs are silent, say so explicitly rather than
guessing.

## Answer


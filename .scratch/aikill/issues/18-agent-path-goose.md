Type: research
Status: open

## Question

What on-disk paths does **Goose** (Block's open-source CLI coding agent) use for config, cache,
logs, and session history, on macOS, Linux, and Windows? Goose is known for a YAML "recipe" format
under `.goose/recipes/` (per spec-kit's integration notes) — confirm whether that's project-local
or global, and what else lives alongside it. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at block.github.io/goose, the `block/goose` GitHub repo/source,
or changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


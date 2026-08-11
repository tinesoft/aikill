Type: research
Status: open

## Question

What on-disk paths does **RovoDev** (Atlassian's CLI coding agent) use for config, cache, logs, and
session history, on macOS, Linux, and Windows? Spec-kit's integration notes mention it generates
`.rovodev/skills/`, prompt wrappers, and a `prompts.yml` — confirm whether these are project-local
or global, and what else (session/cache/log state) lives alongside them. Same breakdown as the
other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official Atlassian/RovoDev docs, changelogs, or the tool's own config-loading
code if source is available) over blog posts. Where docs are silent, say so explicitly rather than
guessing.

## Answer


Type: research
Status: open

## Question

What on-disk paths does **Claude Code** use for config, cache, logs, and session/conversation
history, on macOS, Linux, and Windows? Specifically:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory (e.g. a `.claude/`-style folder dropped into a repo) — what lives in it,
  and does its presence/size differ from the global one?
- Where do session/conversation transcripts live, and how are they named (so age/size can be read
  without parsing content)?
- Any files/subpaths that must never be deleted (active credentials, `settings.json`-equivalents)
  vs. ones that are safely regenerable (caches, indexes) vs. ones the user probably wants to review
  before deleting (session history) — i.e. enough signal to assign each subpath a `Safe`/`Review`/
  `Keep` verdict per `design/README.md`'s `Risk` enum.
- Any signal usable for **orphan detection**: does a project-local config reference the repo it
  belongs to in a way that lets aikill tell the repo is gone (vs. the config being global)?

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


Type: research
Status: open

## Question

What on-disk paths does **Qwen Code** (Alibaba's CLI coding agent, reportedly a Gemini-CLI fork)
use for config, cache, logs, and session history, on macOS, Linux, and Windows? Given it's
reportedly derived from Gemini CLI, check whether it mirrors Gemini CLI's `~/.gemini`-equivalent
single-root-directory pattern and slug-keyed per-project state (see the Gemini CLI research ticket
for that shape) or has diverged. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, the `QwenLM/qwen-code` GitHub repo/source, or changelogs) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


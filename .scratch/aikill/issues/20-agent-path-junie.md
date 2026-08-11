Type: research
Status: open

## Question

What on-disk paths does **Junie** (JetBrains' AI coding agent, built into IntelliJ/JetBrains IDEs)
use for config, cache, logs, and session history, on macOS, Linux, and Windows? Junie is IDE-based
(a JetBrains plugin/feature, not standalone), so look at JetBrains' standard per-product config/
cache/system directory conventions (`~/.config/JetBrains/<Product><Version>/`,
`~/Library/Application Support/JetBrains/...`, `~/.cache/JetBrains/...` on Linux, plus the Windows
equivalents) and find what's Junie-specific within them. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any (e.g. under `.idea/`).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at jetbrains.com/junie, JetBrains' plugin documentation, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


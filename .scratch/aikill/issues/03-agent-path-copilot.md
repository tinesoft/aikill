Type: research
Status: open

## Question

What on-disk paths does **GitHub Copilot** use for config, cache, logs, and session/chat history, on
macOS, Linux, and Windows?

Copilot has multiple surfaces (VS Code / JetBrains extension chat state, the `gh copilot` CLI
extension, `copilot-language-server` cache) — figure out **which surface(s)** actually leave
meaningful on-disk state worth scanning, and scope the answer to those. Same breakdown as the other
agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming, if applicable.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer


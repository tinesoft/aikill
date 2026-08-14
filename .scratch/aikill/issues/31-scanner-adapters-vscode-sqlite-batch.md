Type: task
Blocked by: 29

## Question

Implement `AgentAdapter` for the remaining 4 VS-Code-fork agents, following Cursor's reference
adapter from [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md) —
Copilot, Windsurf, Cline, Trae. Each agent's SQLite table/column shape and orphan-detection signal
are already fully specified in that agent's own path-detection ticket (03, 08, 16, 26
respectively).

Copilot additionally has two non-VS-Code surfaces (standalone CLI, JetBrains/LSP editors)
documented in its path-detection ticket that don't use `state.vscdb` — cover those too, not just
the VS Code extension surface. Trae's `ModularData` store is flagged in its path-detection ticket
as having no confirmed per-project partitioning — do not attempt orphan detection on it, only on
its standard `state.vscdb` layer.

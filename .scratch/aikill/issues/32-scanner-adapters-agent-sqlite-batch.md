Type: task
Blocked by: 29

## Question

Implement `AgentAdapter` for the remaining 3 agent-owned-SQLite agents, following opencode's
reference adapter from [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md)
— Kilo Code, Goose, Zed. Each agent's SQLite table/column shape and orphan-detection signal are
already fully specified in that agent's own path-detection ticket (24, 18, 17 respectively).

Kilo Code additionally has a legacy VS Code `globalStorage` era coexisting on disk with its
current SQLite era (per its path-detection ticket) — both need covering, not just the current
`kilo.db` store. Zed's Agent `threads.db` has no project/workspace column at all
(`OrphanStatus::Unknown`, per [orphan-detection logic consolidation](14-orphan-detection-logic.md))
— implement it as a single global, non-orphanable review blob; don't invent an orphan signal that
doesn't exist in the data.

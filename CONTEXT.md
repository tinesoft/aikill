# aikill

A Rust + ratatui TUI that scans, sizes, triages, and safely deletes leftover state from AI coding
agents (Claude Code, Codex, Cursor, and other tools) — what `npkill` does for `node_modules`.

## Language

**Target**:
One scannable, individually-actionable item on disk — a path, its owning agent, its `Kind`, its
`Risk`, and its `OrphanStatus`. The unit the UI renders and the unit deletion operates on.

**Risk**:
An adapter-assigned verdict on how safe a `Target` is to delete: `Safe` (regenerable — caches,
indexes, logs), `Review` (conversation/session history the user may want), or `Keep` (live
configuration, or anything matching the user's keep-list). Decided per-target by the owning
agent's adapter, never inferred from the path alone.
_Avoid_: Verdict, classification, safety level.

**OrphanStatus**:
Whether a `Target`'s owning project still exists on disk, independent of `Risk`. Four states:
`NotApplicable` (the concept can't apply — see Self-orphaning), `Unknown` (project-scoped in
principle, no detection mechanism found yet — a research gap expected to close, not a permanent
state), `NotOrphaned` (checked, the project still exists), and `Orphaned` (checked, the project's
recorded path is gone), where `Orphaned` carries a `Confidence` of `Confirmed` (the agent's own
state directly names the path or an equivalent strong identifier) or `Inferred` (a
project-identifying field exists but is undocumented, loosely keyed, or otherwise unverified).
Going orphaned never changes a `Target`'s `Risk` — it's a second, additive axis, not a demotion.
_Avoid_: Stale, dead, abandoned (these conflate orphan status with plain mtime age, a separate
concept).

**Self-orphaning**:
Describes a `Target` that lives inside the project directory it belongs to (an agent's
project-local config or rules file, e.g. Aider's `.aider*` family, `.continue/`, `.clinerules`).
Such targets need no dedicated orphan check: if the project is gone, the scanner's filesystem walk
can never find them in the first place, so their absence already implies "orphaned" without aikill
computing anything. This is why self-orphaning targets carry `OrphanStatus::NotApplicable`.

**Project Scan Root**:
A user-configured `{ path, depth }` pair, persisted in `~/.aikill/config.toml`'s
`project_scan_roots` list, that the scanner walks — beyond each adapter's fixed global paths — to
discover self-orphaning, project-local targets wherever the user keeps repos. Distinct from the
CLI's `--root` flag, which only overrides the fixed `$HOME`-equivalent base that adapters'
hardcoded global paths hang off and carries no depth concept; the two don't interact.
_Avoid_: scan root, `--root` (ambiguous with the CLI flag — say "Project Scan Root" for this
concept).

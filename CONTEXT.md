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

**TrashItem**:
The record persisted per trashed `Target` in `~/.aikill/index.json`, identified by a short
collision-checked `id` and carrying its `original_path` (for restore), `trashed_path` (its own
`~/.aikill/trash/<id>/` subdirectory), `agent`, `kind`, `size_bytes`, `file_count`, and
`trashed_at`. Days-remaining in the 7-day retention window is always derived from `trashed_at`,
never stored. A `TrashItem` is created when a `Target` is deleted without `--force`/`--purge`, and
removed either by a successful restore or by the Retention Sweep.
_Avoid_: trash entry, trashed target (say "TrashItem" — it's the record, distinct from the
`Target` it was created from).

**Retention Sweep**:
The foreground, on-invocation check — no daemon or cron — that runs at the very start of every
aikill invocation, TUI or headless, before any scan, plan, or restore listing is shown. It purges
`TrashItem`s more than 7 days past their `trashed_at`, reporting what it purged (or what it failed
to purge) as a one-line notice rather than staying silent or erroring the whole run.
_Avoid_: garbage collection, cleanup (too generic — this is specifically the trash-expiry check).

**AgentAdapter**:
The trait each per-agent module implements to discover its `Target`s. Reports them by pushing onto
an `mpsc::Sender<Target>` as it walks the filesystem or queries its store, rather than returning a
batch `Vec<Target>` — this is what lets the scan stream results to the UI as they're found instead
of waiting for the full scan. One adapter runs per agent, in its own thread. Any agent-specific
quirk (e.g. Devin's content-sniffing check to distinguish its own config from an unrelated
third-party tool's file at the same path) lives inside that agent's adapter, not as a trait method
— the trait itself stays uniform across all 20 agents.
_Avoid_: scanner, plugin (this repo says "adapter" throughout — matches `design/README.md` and the
per-agent path-detection tickets).

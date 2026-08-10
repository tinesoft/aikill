Type: grilling
Status: open
Blocked by: 10

## Question

`design/README.md` fixes the UX-visible facts (`~/.aikill/trash`, `~/.aikill/index.json`, 7-day
retention, `--force`/`--purge` to bypass) but not the mechanics. Nail down:

- `index.json` schema: what's recorded per trashed item (original path, trashed-at timestamp,
  agent/kind/size, enough to restore and to know when the 7-day window expires)?
- Move semantics: is trashing a `rename()` (fast, same-filesystem only) with a copy+delete fallback
  across filesystems? What happens on partial failure mid-move?
- Retention sweep: what actually deletes items after 7 days — a check on every aikill startup, a
  background thread, or does it only happen lazily (next run notices and prunes)? No daemon/cron is
  implied anywhere in the design, so this should stay a foreground, on-invocation check.
- `restore` UX: this ticket is blocked on the CLI-surface ticket ("CLI & headless surface spec")
  because whether `restore` is a subcommand (`aikill restore [id]`) or a TUI-only affordance depends
  on that ticket's subcommand list.

Use `/grilling` to work through this with the user; use `/domain-modeling` if new terminology
surfaces.

## Answer


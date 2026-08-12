Type: grilling
Status: resolved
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

**`index.json` schema** — an array of [`TrashItem`](../../../CONTEXT.md)s: `id` (8 hex chars,
collision-checked against existing entries — not sequential, since trash can be pruned/restored
out of order), `original_path` (absolute, for restore), `trashed_path` (`~/.aikill/trash/<id>/` —
each item gets its own subdirectory, so same-named files from different agents/projects can never
collide), `agent` (`AgentId`), `kind` (`Target`'s `Kind`), `size_bytes`, `file_count`, `trashed_at`
(RFC3339). `restore --list --json`'s `days-remaining` is computed at read time as
`7 - (now - trashed_at).days` — never stored, so nothing needs updating as time passes.

**Move semantics** — `rename()` first (same filesystem, atomic, the common case since
`~/.aikill/trash` sits under `$HOME` alongside most agent state). On `EXDEV` (cross-filesystem),
fall back to copy-to-`trashed_path` then delete-source only after the copy fully succeeds.
All-or-nothing: if the copy fails partway, the partial copy is removed and the original is left
untouched; either way a failure is reported per-target (reusing the CLI ticket's existing
`error: Option<String>` field) and no `index.json` entry is written unless the item is verifiably
in the trash.

**Retention Sweep** — runs at the very start of every invocation, TUI and headless alike, before
any scan, plan, or restore listing is shown, so `restore --list --json` can never show an item
that's actually past 7 days. Purges expired `TrashItem`s and prints a one-line notice when it
purges anything (TUI: transient line; headless: stderr, never stdout, so `--json` output stays
clean). If an expired item's files can't actually be deleted (permission denied, locked file), that
item is skipped — left for the next invocation to retry — and the failure is surfaced the same way
rather than swallowed.

**`index.json` write robustness** — every write (trash, restore, sweep) goes to a temp file in the
same directory then an atomic `rename()` over the real file, so a crash mid-write can never leave a
half-written `index.json`. A missing file is treated as first-run/empty trash. An unparseable file
is backed up to `index.json.bak`, a warning is surfaced, and aikill proceeds as if trash were empty
rather than crash-looping.

**Restore conflicts** — if `original_path` is occupied again at restore time (e.g. the agent
recreated the file after it was trashed), that item's restore is refused with a clear error and
left in the trash untouched; a batch `aikill restore --all` continues with the rest rather than
aborting the whole operation.

New vocabulary: [`TrashItem`](../../../CONTEXT.md) and [Retention Sweep](../../../CONTEXT.md) are
now defined in `CONTEXT.md`. Move semantics and write-robustness details stay here as
implementation mechanics, not glossary terms.

This fully resolves the ticket — the CLI-surface ticket already answered its fourth question
(`restore` is a subcommand).

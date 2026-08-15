Type: task
Status: resolved

## Question

Implement trash & restore mechanics in the `aikill` binary crate, per [Trash/restore
mechanics](12-trash-restore-mechanics.md)'s decisions:

- A `TrashItem` record and `~/.aikill/index.json` (module `crates/aikill/src/trash.rs`): array of
  `{ id, original_path, trashed_path, agent, kind, size_bytes, file_count, trashed_at }`, days-
  remaining always derived from `trashed_at`, never stored. `id` generation must check for
  collisions.
- `move_to_trash(&Target) -> TrashItem`: `rename()` first, copy-then-delete-source fallback when
  that fails (e.g. cross-filesystem), all-or-nothing — a partially-copied fallback must not leave
  the original deleted.
- `restore(id) -> Result<...>`: refused per-item (not fatal to a batch restore) when the original
  path is already re-occupied.
- The **Retention Sweep**: runs at the very start of every invocation (this ticket only needs the
  sweep function itself — calling it from `main()`/the future TUI entry point is
  [CLI headless surface](37-cli-headless-execution.md)'s and
  [Model layer: AppState + event loop skeleton](38-model-layer-appstate.md)'s job respectively),
  purges `TrashItem`s more than 7 days past `trashed_at`, returns what it purged and what it failed
  to purge so the caller can surface a one-line notice instead of staying silent.
- `index.json` writes are temp-file + atomic-rename. Missing file → empty trash, no error. Corrupt
  file → back up to `.bak`, treat as empty trash.

Verify with unit tests (round-trip write/read, same-filesystem rename path, cross-filesystem
copy+delete fallback via a forced-failure seam, restore-conflict refusal, retention sweep purging
an artificially-aged item, corrupt-index recovery) plus `cargo build/test/clippy -D warnings/fmt
--check` and the full Nx workspace.

## Answer

Implemented `crates/aikill/src/trash.rs` exactly per [Trash/restore mechanics](12-trash-restore-mechanics.md)'s decisions:

- `TrashItem { id, original_path, trashed_path, agent: AgentId, kind: Kind, size_bytes, file_count,
  trashed_at: String }` (RFC3339, via the new `time` crate — no `chrono`/`uuid`/`rand` were in the
  workspace, `time` with just `formatting`+`parsing` features is the minimal addition). Required
  adding `Deserialize` to `aikill-core`'s `AgentId` and `Kind` enums (previously `Serialize`-only)
  so `TrashItem` can round-trip through JSON. `TrashItem::days_remaining(now)` computes
  `RETENTION_DAYS - elapsed_days` at read time, never stored; an unparseable timestamp degrades to
  "just trashed" rather than crashing.
- `TrashIndex { items: Vec<TrashItem> }` mirrors Config schema's `load_or_init`/`save` shape but
  over `serde_json` instead of `toml`: missing `index.json` → empty index, no notice (no
  scaffold-on-first-run here, unlike config, since the ticket only calls for "empty trash, no
  error"); corrupt → renamed to `.json.bak`, notice returned, treated as empty. `TrashIndex::save`
  is temp-file (`.json.tmp`) + atomic `rename()`.
- `generate_id`: 8 hex chars, hashed from an atomic counter + current nanos (`DefaultHasher`, same
  approach as `model.rs`'s existing `make_id`) rather than sequential, looped against the caller's
  `existing: &[TrashItem]` until no collision.
- `move_to_trash(&Target, trash_dir, existing) -> io::Result<TrashItem>`: creates `trash_dir/<id>/`
  first, then moves the target's path in under its original file name. Internally delegates to a
  private `move_to_trash_with(..., rename_fn)` taking an injectable renamer — the "forced-failure
  seam" the ticket asked for tests to exercise the copy+delete fallback without needing a real
  second filesystem in CI. `move_path` tries `rename_fn` first, falls back to `copy_recursive` (
  handles files and directories) + delete-source on any failure; `copy_then_delete` is
  all-or-nothing — a failed copy removes the partial copy and leaves the source untouched, and
  `move_to_trash` itself removes the empty `<id>/` dir it had pre-created if the whole move fails.
  One implementation snag: passing `fs::rename` directly as the `impl Fn(&Path, &Path)` argument
  failed to compile ("implementation of `Fn` is not general enough" — a higher-ranked-trait-bound
  issue from `fs::rename`'s generic `AsRef<Path>` signature not specializing to the exact
  `for<'a> Fn(&'a Path, &'a Path)` bound); fixed by wrapping call sites in
  `|src, dst| fs::rename(src, dst)` closures instead.
- `restore(&mut TrashIndex, id) -> Result<TrashItem, RestoreError>` (`NotFound` / `Conflict(PathBuf)`
  / `Io`): refuses via `Conflict` when `fs::symlink_metadata(original_path)` succeeds (catches
  broken symlinks too, not just regular re-occupation), leaving the item in the trash untouched —
  the caller can retry other ids in a batch. On success, moves the item back (same `move_path`
  machinery, plain `fs::rename` — no injected seam needed here, the ticket only asked for the
  forced-failure test on the trash-ward move), best-effort removes the now-empty `<id>/` dir, and
  removes the item from `index.items`.
- `retention_sweep(&mut TrashIndex, now: OffsetDateTime) -> SweepOutcome { purged, failed }`: drains
  `index.items`, keeps anything with `days_remaining(now) > 0`, else deletes the item's `<id>/`
  directory and reports it purged; a deletion failure keeps the item in the index (for the next
  invocation to retry) and reports it failed rather than losing track of it. Per the ticket, this
  function only does the sweep in memory plus the real file deletion — calling it at startup and
  persisting `index.save(...)` afterward is [CLI headless surface: implement flags & restore
  subcommand](37-cli-headless-execution.md)'s and [Model layer: AppState + event loop
  skeleton](38-model-layer-appstate.md)'s job, same split as [Config
  persistence](35-config-persistence.md)'s load/save vs. wiring.

Wired into `main.rs` as `mod trash;` under `#[allow(dead_code)]`, same pattern as `mod config;` —
nothing calls it yet, by design.

14 new unit tests (round-trip write/read, same-filesystem rename, forced-failure copy+delete
fallback, all-or-nothing failure when the fallback also fails, id-collision avoidance, restore
success, restore conflict refusal, restore not-found, retention sweep purging an artificially-aged
item while leaving a fresh one, `days_remaining` arithmetic, missing-index, corrupt-index, default
paths) all pass. `cargo build/test/clippy --all-targets -D warnings/fmt --check` and the full
`pnpm nx run-many -t build,test,lint,fmt` (8/8 targets, 2 projects) all pass. Nothing committed —
left for the user to review.

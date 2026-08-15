Type: task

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

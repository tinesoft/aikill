Type: grilling
Status: resolved

## Question

`design/README.md`'s "Same thing, headless" panel shows exactly two example invocations:
`npx aikill --safe --yes` and `npx aikill --older-than 90d --json`. Nail down the **full** CLI
surface:

- What subcommands exist? (At minimum: default = launch TUI; and something to `restore` from
  `~/.aikill/trash`, per the map's Notes on trash/restore.) Are there others (e.g. a pure `scan`/
  `list` subcommand, a `config` subcommand to edit `~/.aikill/config.toml`)?
- Full flag set for headless/CI use: `--safe`, `--yes`, `--older-than <dur>`, `--json` are given;
  what else is needed (`--root <path>` to override scan roots, `--agent <id>` to filter, `--dry-run`,
  `--config <path>`, `--force`/`--purge` to bypass trash per the Target-model notes)?
- Exit codes and `--json` output schema (so `aikill --older-than 90d --json` is genuinely scriptable
  in CI, per the map's Notes on headless usability).
- Which Rust CLI-parsing crate (`clap` is the de facto default — confirm or override).

Use `/grilling` to work through this with the user; use `/domain-modeling` if new terminology
surfaces that should join the vocabulary already fixed in `design/README.md` (`Target`, `Kind`,
`Risk`, `AgentId`, etc.).

## Answer

**Crate**: `clap` v4, derive feature — confirmed from `spectatui`'s `Cargo.toml` (its structural
template), which uses `clap = { version = "4", features = ["derive"] }`. `spectatui` has no
headless mode of its own (TUI-only, flag-only `Cli` struct, no `Subcommand` enum), so it's
precedent for the crate but not for the subcommand shape below.

**Command structure**: bare `aikill` (no headless flags present) launches the TUI, TTY-independent
— headless mode is triggered purely by the *presence* of any headless-only flag (`--safe`,
`--yes`, `--older-than`, `--json`, `--agent`, `--force`, `--purge`), not by TTY detection. That
keeps a flag's meaning constant regardless of where stdout points, and lets someone force the
headless path from an interactive terminal (e.g. to test the CI path locally). `restore` is the
one real subcommand — a genuinely different verb, not a scan-mode variant. No `scan`/`list`
subcommand and no `config` subcommand (see below).

**Selection flags** (root command, headless mode):
- `--safe` — restrict candidates to `Risk::Safe`. Headless deletion never reaches `Risk::Review`
  targets without `--force`, and never reaches `Keep` even with it — `Keep` is undeletable by
  design.
- `--older-than <Nd|Nw|Ny>` — filters on `Target.last_used`. Units: `d`/`w`/`y` only (days/weeks/
  years), matching the day-granularity the TUI already displays staleness at. No `h` (nothing
  churns hourly) or `m` (ambiguous — minutes or months).
- `--agent <id>` — `Vec<AgentId>`, accepts both repeated (`--agent claude --agent codex`) and
  comma-separated (`--agent claude,codex`) via clap's `value_delimiter = ','`.
- `--root <path>` — overrides the `$HOME`-equivalent base every adapter's fixed paths are computed
  relative to. Not a free-form scan root like npkill's (agent state lives at fixed, well-known OS
  paths per adapter, not arbitrary directories) — documented as advanced/testing-oriented (fixture
  home dirs, another user's home on a shared machine).
- `--config <path>` — alternate `config.toml`.
- No filter flags + `--json` → dumps the full inventory (every discovered `Target`, all risks), no
  error. Listing everything is safe; only `--yes` can delete.

**Action flags**:
- `--yes` — actually execute. Without it, headless mode prints the plan (same shape as `--json`
  output, human-formatted by default) and exits 0 — an implicit dry run, not an error. This gives a
  free preview command for CI pipelines that want to check before committing to `--yes`.
- `--force` / `--purge` — bypass the trash *and* the one way to widen headless deletion to
  `Risk::Review` targets. `Keep` stays undeletable regardless.
- No `--trash` flag exists. The Deleting modal's mock command line (`$ aikill --yes --trash`) was
  illustrative, not literal — trash is the unnamed default, needing no flag to invoke.

**`--json` output schema**: one schema for both the plan and the `--yes` case, reusing the
`Target` struct's `serde::Serialize` derive (no separate slim DTO).
- Plan (no `--yes`): `Target[]` as-is (id, agent, path, kind, size_bytes, file_count, last_used,
  risk, orphaned, note).
- Executed (`--yes`): `Target[]` with two added fields per item — `deleted: bool`,
  `error: Option<String>` — plus a top-level summary object: `{ freed_bytes, count, errors }`.

**Exit codes**: `0` success (including "ran fine, nothing matched" — that's still success with an
empty array, not a distinct code), `1` usage/argument error (clap's default), `2` scan error
(couldn't read an expected path — permissions, etc.), `3` partial delete failure (some targets
deleted, at least one failed — mirrors `rm`'s convention of distinguishing "nothing happened" from
"some things happened, not all").

**`restore` subcommand**:
- Bare `aikill restore` in a TTY → interactive picker (checkbox list, same visual language as the
  rest of the TUI).
- `aikill restore --all --yes` and `aikill restore <id> --yes` cover headless restores.
- `aikill restore --list --json` prints trash contents (id, original path, trashed-at, size,
  days-remaining) for scripting.

**No `config` subcommand**: `~/.aikill/config.toml` is hand-edited (or edited via the TUI's `[k]`
keep-list key, already fixed elsewhere) — the CLI only ever reads it, plus `--config <path>` to
point at an alternate file. A CLI-driven get/set surface would be a second editing path alongside
the TUI's existing one — scope creep this ticket doesn't need to take on.

No new vocabulary surfaced — everything above composes terms already fixed in `CONTEXT.md`
(`Target`, `Risk`, `AgentId`, `OrphanStatus`), so `/domain-modeling` wasn't invoked.

This unblocks [Trash/restore mechanics](12-trash-restore-mechanics.md) — its fourth open question
("is `restore` a subcommand or TUI-only") is answered above; its remaining three (`index.json`
schema, move semantics, retention sweep) are untouched by this ticket.


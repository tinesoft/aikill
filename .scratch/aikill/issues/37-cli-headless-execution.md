Type: task
Status: resolved
Blocked by: 35, 36

## Question

Implement the headless CLI surface in `crates/aikill/src/main.rs`, per [CLI & headless
surface](10-cli-headless-surface.md)'s decisions (the `--json` flag from [Scanner adapters: remaining
agent-owned SQLite agents](32-scanner-adapters-agent-sqlite-batch.md)/[Wire all 20 scanner adapters
into the CLI scan](33-wire-all-adapters-into-cli.md) already exists and stays):

- `clap` v4 derive flags on the root command: `--safe`, `--older-than <Nd|Nw|Ny>`, `--agent`,
  `--root`, `--config <path>` (wired to [Config persistence](35-config-persistence.md)'s loader),
  `--yes`, `--force`, `--purge`. Presence of any headless flag triggers headless mode,
  TTY-independent.
- Selection flags (`--safe`/`--older-than`/`--agent`/`--root`) filter the scan into a plan;
  `--yes` executes it via [Trash & restore mechanics](36-trash-restore-execution.md)'s
  `move_to_trash`, omitted means implicit dry-run (print the plan, exit 0); `--force`/`--purge`
  bypass the trash and are the only way to reach `Risk::Review` headlessly (`Keep` stays
  undeletable even with `--force`, per Config schema's keep-list override).
- Run the Retention Sweep at the very start of headless invocations too, before any plan is
  computed, surfacing its one-line notice.
- One `--json` schema covers both the dry-run plan and an executed run (reuse `Target`'s
  `Serialize` derive; executed runs additionally report what was trashed/skipped/errored per
  target).
- `restore` subcommand: bare = interactive picker (out of scope here if it needs a TTY UI —
  headless-only surface is `--all`/`<id>` + `--yes`, and `--list --json` for scripting).
- Exit codes: 0 success, 1 usage error, 2 scan error, 3 partial-delete failure.
- No `--trash` flag (the original mock's affordance was illustrative only, per the ticket).

Verify end-to-end against real installs on this dev machine (mirroring how [Wire all 20 scanner
adapters into the CLI scan](33-wire-all-adapters-into-cli.md) and the scanner-adapter batch
tickets verified): dry-run plan, `--yes` executed run, `--force`/`--purge` bypass, restore
round-trip, each exit code path. Plus `cargo build/test/clippy -D warnings/fmt --check` and the
full Nx workspace.

## Answer

Rewrote `crates/aikill/src/main.rs` around a `clap` v4 derive `Cli { command: Option<Command>,
root: Option<PathBuf>, scan: ScanOpts }`, `Command::Restore(RestoreArgs)` as the one real
subcommand, matching [CLI & headless surface](10-cli-headless-surface.md)'s decisions:

- **Headless trigger**: `is_headless(&ScanOpts)` is true iff any of `safe`/`yes`/`older_than`/
  `json`/`agent`/`force`/`purge` is present — exactly the list the ticket named, deliberately
  excluding `root`/`config` (option-modifiers only). Bare `aikill` (no trigger flags, no
  subcommand) prints a one-line "interactive mode isn't implemented yet" notice to stderr and
  exits 0, replacing the previous silent no-op.
- **`--root` is a global flag on `Cli`** (`#[arg(global = true)]`), not duplicated per-subcommand.
  Real bug caught during end-to-end verification: an earlier version had `--root` on `ScanOpts`
  and separately on `RestoreArgs`; `aikill --root <fixture> restore --list` silently bound
  `--root` to the (unused) scan-side field since clap parses root-level flags before the
  subcommand token, so `restore` fell back to the real `$HOME` — `restore --list` reported "trash
  is empty" by reading the *real* trash (which happened to be empty, so no harm) instead of the
  fixture's populated one. Fixed by hoisting `--root` out of both structs onto `Cli` as a single
  global flag shared by the scan path and `restore`.
- **Selection flags**: `--safe` (risk gate), `--older-than <Nd|Nw|Ny>` (manual parse — only
  `d`/`w`/`y` units, deliberately no external duration crate for three suffixes), `--agent`
  (`Vec<AgentId>`, repeatable + comma-delimited, parsed via a `parse_agent_id` value-parser
  derived from `all_adapters()` rather than a hand-maintained list, so a future 21st agent needs
  no change here). A bad `--older-than` value is a usage error, exit 1, before any scan runs.
- **Action flags**: `--yes` executes; without it, `run_scan` prints the filtered candidate set as
  a dry-run plan and returns (never touches disk). `--force`/`--purge` are treated as synonyms
  (either sets `bypass = true`) per the ticket's "the one way to widen... bypass the trash" —
  both bypass the trash (permanent delete instead of `move_to_trash`) *and* widen execution to
  `Risk::Review`; `Risk::Keep` is unconditionally protected regardless of either flag. This
  synonym reading is a judgment call (the ticket doesn't explicitly say whether the two flags
  differ) — flagged here for review.
- **Retention Sweep**: `run_retention_sweep(&home)` runs first thing in both `run_scan` and
  `run_restore`, loading `index.json`, calling [Trash & restore mechanics:
  execution](36-trash-restore-execution.md)'s `retention_sweep`, saving the result, and printing a
  one-line stderr notice only when something was purged or failed to purge.
- **`--json` schema**: dry-run plan is a bare `Target[]` (unchanged from the pre-existing
  `--json` scan dump); an executed (`--yes`) run is instead a top-level *object*
  `{ targets: [...with deleted/error added...], summary: { freed_bytes, count, errors } }` — the
  ticket's "Target[] with two added fields... plus a top-level summary object" read most literally
  as an object wrapping the array, not a bare array with a summary bolted on; flagged as an
  interpretation call for review. `error` is only populated for genuine attempt failures (I/O
  errors during move/delete) — a target skipped because it's `Keep` or unforced `Review` gets
  `deleted: false, error: null`, not treated as a failure.
- **Exit codes**: scan errors (now surfaced via `aikill_core::scan`'s new [`ScanOutcome`],
  see below) take priority and produce exit 2 even if execution otherwise succeeded, since an
  incomplete scan makes the whole result suspect; otherwise exit 3 if any executed target has a
  real `error`; else 0. Usage errors (bad `--older-than`, conflicting `restore` args) are exit 1.
- **`restore` subcommand**: `--list [--json]` prints trash contents with `days_remaining` computed
  at print time; `<id>`/`--all` without `--yes` print a dry-run "would restore" plan (mirroring the
  root command's dry-run default) and touch nothing; `<id>`/`--all --yes` actually restores via
  `trash::restore`, per-item, continuing past a conflict or not-found rather than aborting a batch;
  bare `aikill restore` (no id, no `--all`, no `--list`) prints the same "not implemented yet"
  stderr notice as the interactive scan path and exits 0, since the ticket scoped the TTY picker
  out.
- **Scanner change**: `aikill_core::scan()` previously swallowed adapter errors (stderr log only,
  nothing reached the caller) — no way to implement exit code 2 without a change there. Extended it
  to return `ScanOutcome { targets: Receiver<Target>, errors: ... }` with an `errors()` accessor
  backed by an `Arc<Mutex<Vec<(AgentId, ScanError)>>>` populated inside each adapter's scoped
  thread before that thread's `Sender` clone drops — correct-by-construction ordering, since
  `targets` can only observe "channel closed" after every clone (including the errors push) has
  already happened. Added `Clone` to `ScanError` (trivial `String` wrapper) to support this. The
  only prior caller (`run_json_scan`, since replaced) is gone; no other code depended on the old
  signature.

Added 9 new unit tests (`is_headless` true/false, `--older-than` parsing accept/reject,
`parse_agent_id` accept/reject, `filter_targets` by safe/older-than/agent, `format_bytes`), plus
`Deserialize` was not needed here (only `AgentId`/`Kind` from ticket 36's `Deserialize` addition
are reused). `cargo build/test/clippy --all-targets -D warnings/fmt --check` and the full `pnpm nx
run-many -t build,test,lint,fmt` (8/8 targets, 2 projects) all pass.

**End-to-end verification**, split by risk of harm:
- *Read-only, against this dev machine's real installs*: `aikill --safe` (dry-run plan, human and
  `--json`, 269 Safe targets across real Copilot/Junie/Cursor/Windsurf state), `--agent claude`
  filter, `--older-than 10000d`, a rejected `--older-than 30h` (exit 1), and `aikill restore --list
  --json` (correctly reported the real, still-empty trash).
- *Destructive paths, against a synthetic fixture home under `--root` (never the real machine)*:
  built fake Claude Code (`Review`-risk session dir, `Keep`-risk `.claude.json`) and Cursor
  (`Safe`-risk cache dirs) targets. Confirmed: `--yes` without `--force` leaves both Review and
  Keep untouched (`deleted: false, error: null`, filesystem unchanged); `--yes --force` permanently
  deletes the Review target with no trash directory ever created, while Keep stays untouched;
  `--yes --safe` (no force) moves Safe targets into `.aikill/trash/<id>/` and records them in
  `index.json`; `restore --list`, dry-run `restore <id>`, `restore <id> --yes`, and `restore --all
  --yes` all round-tripped files back to their original paths and emptied the index; a forced
  restore conflict (original path recreated) and an unknown id both refused correctly with exit 3.
  This is where the `--root`-not-global bug above was caught. Did **not** run a real `--yes`
  execution against actual agent data on this machine — deliberately, given the destructive/
  hard-to-reverse nature of real deletion; the fixture-based tests exercise the identical code
  path. Confirmed the real machine's `~/.aikill/trash` was empty before and after every test run.

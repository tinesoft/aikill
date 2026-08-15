Type: task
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

Type: grilling
Status: open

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


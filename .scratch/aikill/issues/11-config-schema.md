Type: grilling
Status: open

## Question

Design the schema for `~/.aikill/config.toml` (persistent config, per the map's Notes — decided in
Q12 of the charting session that this should persist across runs rather than being session-only).

Needs to cover, at minimum, everything the UI implies is durable state in `design/README.md`:

- Theme (`Dark`/`Light`) and accent (`Indigo`/`Teal`/`Amber`) — set via `t`/`T` in the TUI, per the
  Interactions table.
- Keep-list patterns (`design/README.md` shows "keep-list 4 patterns protected" and a `[k]` "add
  pattern" affordance in the Path tree view's Protected panel) — pattern syntax (glob? regex?
  literal path?), and how they interact with the `Risk::Keep` classification an agent adapter
  assigns.
- Custom scan roots (`design/README.md`'s Scan scope panel shows `roots ~/ · ~/code (2 levels
  deep)` — is root list + depth user-configurable, and does that live in config.toml or only as CLI
  flags per the CLI-surface ticket?).
- Whether this file is hand-editable (plain TOML, documented) or only ever written by the TUI/CLI.

Use `/grilling` to work through this with the user; use `/domain-modeling` if new terminology
surfaces.

## Answer


Type: grilling
Status: resolved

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

`~/.aikill/config.toml` is plain, documented, hand-editable TOML — written with full comments on
first run if missing, so hand-editing has something sensible to start from:

```toml
[ui]
theme = "dark"      # "dark" | "light" — toggled in-app with `t`
accent = "indigo"   # "indigo" | "teal" | "amber" — cycled in-app with `T`

# Glob patterns, relative to $HOME. A match forces Risk::Keep as a final
# override after the adapter's own classification. Empty by default.
# Edit with `k` in the TUI (shells to $EDITOR on this file) or by hand.
keep_list = []

# Roots walked (beyond each adapter's fixed global paths) to discover
# project-local per-repo targets (Aider's .aider*, .continue/, .clinerules,
# etc.). Config-only in v1 — no CLI override. Unrelated to --root, which
# only overrides adapters' fixed global home-equivalent base.
[[project_scan_roots]]
path = "~"
depth = 2
```

**Theme/accent** (`[ui]`): the only two fields from the mock's `State Management` block that are
durable — `view`/`selection`/`sort`/`filter` all reset every launch. Written immediately on every
`t`/`T` toggle, no debounce (rare keypress, not a hot loop).

**Keep-list**: gitignore-style glob patterns (a `globset`/`ignore`-family crate — the scanner
already needs one for `.gitignore` skip logic), matched against the target's path relative to
`$HOME` so the file is portable across machines. A match is a cross-cutting override applied
*after* adapter classification, forcing `Risk::Keep` regardless of what the adapter assigned — per
`CONTEXT.md`'s existing `Risk` definition. No seeded defaults; empty list out of the box, since
this exists for project-specific edge cases the adapter's own `Keep` logic didn't anticipate.
Editing is hand-edit-only for v1: `[k]` in the TUI shells to `$EDITOR` on the resolved config path
(matches the Protected panel's own copy, "Edit with `[k]`") rather than an in-TUI form — no
comment-clobbering writer needed for this section since the TUI itself never touches it.

**`project_scan_roots`** (new domain term — see `/domain-modeling` below): reconciles the mock's
`roots ~/ · ~/code (2 levels deep)` line with the CLI-surface ticket's `--root`, which turned out to
name an unrelated thing. `--root` only overrides the fixed `$HOME`-equivalent base that adapters'
*hardcoded* global paths hang off (no depth concept — adapters know their own subpaths exactly).
`project_scan_roots` is a separate list of `{ path, depth }` entries the scanner walks to discover
*project-local* per-repo targets (Aider's `.aider*` family, `.continue/`, `.clinerules`, etc.),
which can live in any repo the user has, not just a fixed set of paths. Config-only in v1 — no CLI
override; a CI pipeline that needs different roots points `--config` at a purpose-built file
instead. Ticket 10 (CLI & headless surface) is unaffected — deliberately not reopened for a flag
nobody's asked for yet.

**`/domain-modeling`**: added `Project Scan Root` to `CONTEXT.md`'s `## Language` section
(distinguishing it from `--root`, flagged as an `_Avoid_` term). No ADR — a config-schema scoping
decision, not hard-to-reverse or architecturally surprising enough to warrant one.


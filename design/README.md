# Handoff: aikill — TUI for reclaiming AI-agent config, cache & session files

## Overview

`aikill` is a terminal UI (Rust + [ratatui](https://ratatui.rs), distributed via `npx aikill`) that does for
AI-agent leftovers what `npkill` does for `node_modules`: it scans the filesystem, finds the config folders,
caches, logs and session transcripts left behind by coding agents (Claude Code, OpenAI Codex, GitHub Copilot,
Cursor, Gemini CLI, Aider, Continue, Windsurf, …), shows what they cost in disk space and how stale they are,
and lets the user mark and delete them safely.

This bundle documents **five alternative layouts** for the main screen plus a scan splash, an animated delete
flow, and modal dialogs. They are alternatives to choose between, not five screens of one flow — pick one as
the default view; the mock lets you cycle them with keys `1`–`5` for comparison.

## About the Design Files

`Aikill.dc.html` is a **design reference created in HTML** — an interactive prototype of a terminal UI, rendered
as an emulated 132×40 character grid in the browser. It is **not production code to port**. The task is to
recreate it in Rust with ratatui: every visual in the mock is expressible with ratatui primitives (`Block`,
`Layout`, `Line`, `Span`, `Style`, `Gauge`/manual bar strings, `Clear` for modals).

The HTML prototype includes its own tiny "terminal emulator" (a cell buffer with `put/text/fill/box` helpers
and a click hit-test registry). That structure is deliberate: **the drawing code maps 1:1 onto ratatui widgets**,
and coordinates in this document are given in **character cells**, not pixels.

- Grid: **132 columns × 40 rows** (the design's reference terminal size). Everything must degrade gracefully at
  smaller sizes — use ratatui `Layout` constraints rather than the hard-coded offsets in the mock, which exist
  only because the mock has a fixed grid.
- Font in the mock: JetBrains Mono. In the real app the user's terminal font applies; only glyph choice matters.

## Fidelity

**High fidelity.** Colors, glyphs, column positions, copy and interaction model are final-intent. Recreate the
visual result faithfully (colors as 24-bit `Color::Rgb`, with a 16-color fallback theme for terminals that lack
truecolor). Exact pixel geometry is meaningless in a TUI — exact **cell** geometry, glyphs and colors are not.

---

## Screens / Views

### 0. Scan splash (`view 0`, key `r` to replay)

**Purpose:** first thing the user sees while the filesystem walk runs.

Layout: everything centered horizontally on the terminal; block starts at row 8.

- **Logo**: 4 lines of box-drawing art — a bot face inside a rifle-scope/crosshair:
  ```
        ╭───────────╮
   ─────┤  ◉  ▲  ◉  ├─────
        │   ▁▁▁▁▁   │
        ╰─────┬─────╯
  ```
  Line 2 (the face row) is drawn in `accent` + bold; the other three lines in `dim`.
  This is the product mark; the `🤖`/`🎯` brief is rendered as ASCII so it works in every terminal.
  The compact inline version used in the header is `(◎)` — parens in `faint`, `◎` in `accent` bold.
- **Wordmark**: `a i k i l l` (letter-spaced with single spaces), `accent`, bold, row 14.
- **Tagline**: `find & kill the config, cache and session folders your AI agents left behind`, `dim`, row 16.
- **Progress bar**: 64 cells wide, `[████░░░░]` form — `█` filled in `accent`, `░` remainder; percentage right
  of the bar in `fg` bold, right-aligned in 3 columns + `%`.
- **Scan log**: below the bar, one line per path as it is discovered:
  `✓` (`good`) for completed, `⏵` (`warn`) for the line currently being scanned, then the agent chip, then the
  path (`fg` for the active line, `dim` for finished ones).
- **Footer**: `esc skip scan`, `faint`, row 37.

Behavior: progress advances to 100 %, then auto-transitions to the main view after ~500 ms. `esc` skips.

---

### Chrome shared by views 1–5

**Header (row 0)** — background `headerBg`, full width:
| cell | content | style |
|---|---|---|
| 2 | `(◎)` mark | parens `faint`, `◎` `accent` bold |
| 6 | `aikill` | `accent` bold |
| 13 | `›` | `faint` |
| 15 | `npx aikill@1.0` | `dim` |
| 31 | `scanned ~/ · 3.4s · 18 targets` | `faint` |
| right-aligned, ends at col 130 | `1/5  Scanner   ◖ dark  ◆ indigo` | `dim` |

The right cluster is `<view>/5  <view name>   <theme indicator>  ◆ <accent name>`.
View names: `Scanner`, `Agent split`, `Path tree`, `Overview`, `Triage`.

**Body**: `x=1, y=2, w=130, h=34`.

**Key hint row (row 36)**: pairs of `key` (`accent` bold) + ` label` (`dim`), separated by `  ·  ` (`faint`),
starting at col 2. Contents are context-sensitive (see *Interactions*).

**Status bar (row 38)** — background `panel`, full width:
- col 2 onward, four stats, each `icon`(`accent`) + ` value `(`fg` bold) + `label`(`dim`) + 3 spaces:
  `◎ 18 targets`, `✓ 6 marked`, `⌫ 2.31 GB reclaimable`, `⌂ 9.82 GB total found`
- col 64: 22-cell bar `█`(accent)/`░` showing marked ÷ total bytes
- col 88: `24% marked` (`dim`)
- right-aligned: `trash: ~/.aikill/trash` (`faint`)

---

### 1. Scanner (npkill-style flat list) — recommended default

**Purpose:** the npkill mental model — one row per found path, biggest first, mark and delete.

Layout: a bordered block `Targets · sorted by size ↓` (title `accent` bold) whose height is
`min(34, rows + 7)`; the leftover height below it is a three-column band.

**Column header (row 3 of the block, background `panelAlt`):**

| col (relative to block x) | label | note |
|---|---|---|
| +5 | `agent` | highlighted `accent` bold + `↓`/`↑` when sorting by agent |
| +21 | `path` | |
| +70 | `kind` | |
| +80 | `last use` | highlighted + arrow when sorting by age |
| +92 | `size` | highlighted + arrow when sorting by size |
| +101 | `share of reclaimable` | |

**Row layout** (one row per target):

| col | content | style |
|---|---|---|
| +3 | `[✓]` / `[ ]` | marked → `bad` bold; unmarked → `faint` |
| +7 | ` agent ` chip | per-agent fg on per-agent bg, bold |
| +21 | path, clipped to 47 cells with `…` | marked → `bad`; selected → `selFg` bold; else `fg` |
| +70 | kind glyph | `dim` |
| +72 | kind name | `dim` |
| +80 | age (`today`,`4d`,`3mo`,`1.4y`) | `warn` if > 60 days, else `dim` |
| ends +97 | size, right-aligned | `fg` bold |
| +101 | 24-cell proportional bar `█…░` | `bad` if marked, else `accent`; remainder `border` |

Selected row: full-width `sel` background + `▌` in `accent` at col +1.

**Detail strip** (2 rows above the block's bottom border, preceded by a `border` hairline):
`▍` (accent) + selected path (`info`) + `12,483 files · 1.80 GB · <note>` (`dim`), and right-aligned the verdict:
`● safe to delete` (`good`) / `◐ review — contains history` (`warn`) / `★ keep — active config` (`info`).

**Lower band** (three equal bordered blocks side by side, filling the remaining height):
1. `By kind` — one row per kind (`cache`, `sessions`, `logs`, `config`, `rules`): glyph + name + bar + size.
2. `Scan scope` — key/value rows: `roots ~/ · ~/code (2 levels deep)`, `adapters 8 built-in · 0 custom`,
   `skipped 1,204 dirs by .gitignore`, `keep-list 4 patterns protected ★`, `elapsed 3.42s · 118k inodes read`.
3. `Same thing, headless` — two `$` (`good`) commands in `fg` bold with a `dim` explanation under each:
   `npx aikill --safe --yes` / `npx aikill --older-than 90d --json`.

### 2. Agent split

Three regions: a 34-cell left sidebar `Agents`; top-right list (`≈56 %` of body height) titled
`<Agent name> · N paths`; bottom-right `Detail` block.

- **Sidebar row** = 2 lines per agent: line 1 = chip + agent display name + right-aligned `N paths` (`faint`);
  line 2 = 14-cell size bar (`accent`) + right-aligned total size (`fg` bold). Selected agent gets `sel`
  background across both lines with `▌` markers. Unlike Triage, this sidebar lists **every** agent
  (not found-only) since it's a scoping list, not a results grid — with 20 agents it can exceed the
  sidebar's height, in which case it clips to whatever fits and a trailing `+ N more` (`faint`) line
  replaces the rest; agent-selection navigation is bounded to the same visible set.
- **List row**: `[✓]`/`[ ]`, kind glyph, path, age, right-aligned size, and a risk dot at the far right
  (`●` good / `◐` warn / `★` info).
- **Detail**: path in `info` bold, then label/value rows (`kind`, `size`, `last used`, `verdict`) with labels at
  +3 (`dim`) and values at +16, then the wrapped note in `dim`, then a `faint` action line
  `[space] mark   [d] delete   [o] reveal in $EDITOR   [i] ignore rule`.

### 3. Path tree

Left block (62 % width) `Filesystem · ~/ (2 roots, 18 targets)`, right column split into `Bulk actions` (height 14)
and `Protected`.

- Tree rows indent by `depth × 3`. Directory rows: `▾ ` (`faint`) + name (`fg` bold) + agent chip + right-aligned
  aggregate size (`dim`). Leaf rows: `├─ ` (`border`) + checkbox + kind glyph + filename + size + age + risk dot.
- **Bulk actions**: `[A]` mark everything tagged ● safe · `[C]` caches & indexes only · `[S]` session transcripts ·
  `[O]` orphans (repo gone) · `[N]` clear all marks. Each with a `dim` sub-line giving path count and size.
- **Protected**: explanation in `dim`, then the keep-list patterns each prefixed `★` (`info`), then
  `+ add pattern  [k]`.

### 4. Overview (dashboard)

Left column (52 %): `Reclaimable` hero block (height 11) — `marked for deletion` (`dim`), the reclaimable total in
`accent` bold, `of 9.82 GB found across 8 agents` (`dim`), a full-width bar, then
`⌫ 6 paths` + `· ● 12 safe  ◐ 5 review  ★ 3 protected`. Below it `By agent`: **only agents that found
≥1 target** (found-only, matching Triage's card grid — unlike Agent split's sidebar, this is a
read-only summary, not a scoping list, so an agent with nothing found has nothing worth a row),
sorted by size descending, as many as fit then `+ N more · size  [↓] scroll`; each a 3-row group —
chip + name + right-aligned size on row 1 with `N paths · 1.1y idle` (`dim`) right-aligned before
it, a full-width bar in the agent's color on row 2, blank row 3.

Right column: `Biggest wins` (top 7 paths, `NN.` index in `faint`, path, right-aligned size, `dim` note underneath)
and `Staleness` (five buckets `< 7 days`, `7–30 days`, `1–3 months`, `3–12 months`, `over a year`, each a label,
bar, and right-aligned size; buckets ≥ 3 months use `warn`).

### 5. Triage cards

One bordered card per agent (each `floor((w-2)/4)` wide, 11 tall) in a 4-wide grid, **only for agents
that found ≥1 target** — an agent with nothing on this machine gets no card, not an empty one. With
20 possible agents this grid can now exceed its original fixed 2 rows; the visible window stays
capped at 2 rows and the rest scrolls behind it (`←`/`→` move the card selection and auto-scroll to
keep it visible, same keys as the original 8-agent design — no new keybinding). When the grid holds
more than 2 rows, a thin scrollbar appears on the grid's right edge (`▲`/`▼` end caps, an `accent`
thumb sized/positioned by scroll offset over a `border` track) — this is the affordance, chosen over
a partial-row peek-and-fade or a text row-counter after prototyping all three (see the wayfinder
ticket "Chip colors + Triage layout for 20 agents" for the other two). The detail strip below the
grid **stays pinned at its original height and position** (as if exactly 2 rows were always present)
regardless of how many rows exist above it — it never shrinks to make room.

Card contents, unchanged: chip (row +1), display name (row +3, bold), size in the agent color +
`· N paths` (row +5), a marked-share bar (row +6, `bad` when anything is marked else `border`),
`last used … ago` (`dim`, row +7), `⌫ N marked` (`bad` bold) or `nothing marked` (`faint`) on row +8.
The selected card gets an `accent` border and a `panel` fill. Below the grid, the fixed-height detail
strip is a full-width block `<Agent> · what aikill found` listing that agent's paths (checkbox, kind
glyph, path, note, age, size, risk dot).

---

## Modals

Drawn centered over a dimmed backdrop (every cell's foreground is blended 45 % toward the background in dark
theme, 55 % in light), then the box is filled with `panel` and bordered in `accent`. In ratatui: `Clear` +
a dimmed re-render, or simply render the underlying frame with `Modifier::DIM`.

- **Confirm delete** — 76 wide. Title `Delete 6 paths?`. `aikill will remove:` then one line per marked path
  (chip + path + right-aligned size), then `Total 2.31 GB · moved to ~/.aikill/trash, restorable for 7 days`,
  then `[enter] delete   [b] tar backup first   [esc] cancel`.
- **Deleting** — 76 × 18. `$ aikill --yes --trash` at the top, then streaming lines at ~220 ms intervals:
  `✓ trashed  <path>  (<size>)` in `good`, then `rewriting ~/.aikill/index.json` (`dim`) and
  `✓ index updated · restore with \`aikill restore\`` (`good`). Footer: braille spinner
  `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` at 100 ms/frame + `deleting…` (`warn`) while running; on completion
  `✓ freed 2.31 GB · 0 errors   [esc] close` (`good`).
- **Help** (`?`) — 70 × 22, three groups (`Layouts`, `Selection`, `Other`), each headed `▍ <group>` (`accent` bold),
  rows = key (`fg` bold, col +5) + description (`dim`, col +20).
- **Quit** (`q`) — 46 × 7, `Nothing has been deleted yet.` + `[q] quit   [esc] stay`.

---

## Interactions & Behavior

| Key | Action |
|---|---|
| `1`–`5` | switch layout (Scanner / Agent split / Path tree / Overview / Triage) |
| `↑`/`↓` or `k`/`j` | move selection |
| `←`/`→` or `h`/`l` | previous / next agent (views 2 and 5) |
| `space` | mark / unmark the selected path |
| `a` | mark every path tagged `● safe` |
| `n` | clear all marks |
| `d` | open the delete confirmation (no-op when nothing is marked) |
| `s` | cycle sort field: size → age → agent |
| `S` | flip sort direction (`↓` desc / `↑` asc) |
| `/` | inline filter: type to filter, `enter` keeps, `esc` clears |
| `r` | rescan (returns to the splash) |
| `t` | toggle dark / light theme |
| `T` | cycle accent: indigo → teal → amber |
| `?` | help modal · `q` quit modal · `esc` closes any modal |

Mouse: every row, card, agent and stat is clickable (selects it). Implement with ratatui's
`crossterm` mouse capture and a hit-test list rebuilt each frame — the prototype does exactly this
(a `reg(x, y, w, h, cb)` registry cleared per draw).

Sorting: the active column header is drawn in `accent` bold with `↓`/`↑` after it, the block title reads
`Targets · sorted by size ↓`, and the key hint reads `s sort size ↓`.

Filtering matches case-insensitively against path + agent + kind + note; the block title appends `· /<query>`.

## State Management

```
theme: Dark | Light
accent: Indigo | Teal | Amber
view: 0..=5
selection: { list_index, agent_index, tree_index, card_index }
marked: HashSet<TargetId>
sort: { field: Size | Age | Agent, dir: Desc | Asc }
filter: { active: bool, query: String }
modal: None | Confirm | Deleting { lines, done } | Help | Quit
scan: { pct: u8, log: Vec<(path, agent)> }
```

Target model (what the Rust scanner must produce):

```rust
struct Target {
    id: String,
    agent: AgentId,           // claude | codex | copilot | cursor | gemini | aider | continue | windsurf |
                               // amp | cline | zed | goose | opencode | junie | devin | droid | rovodev |
                               // kilocode | qwen | trae
    path: PathBuf,
    kind: Kind,                // Sessions | Cache | Logs | Config | Rules
    size_bytes: u64,
    file_count: u64,
    last_used: SystemTime,     // mtime/atime of the newest entry
    risk: Risk,                // Safe | Review | Keep
    orphaned: OrphanStatus,    // NotApplicable | Unknown | NotOrphaned | Orphaned(Confidence)
    note: String,              // one-line human explanation shown in detail strips
}
```

`risk` drives the whole safety story and should be decided by each agent adapter, not by heuristics on the path
alone: `Safe` = regenerable (caches, indexes, logs, snapshots); `Review` = conversation/session history the user
may want; `Keep` = live configuration and anything matching the keep-list (never deletable without `--force`).

`orphaned` is additive to `risk`, never a demotion (see ADR-0001) — whether the target's owning project still
exists on disk, independent of how safe it is to delete.

Deletion moves to `~/.aikill/trash` with a 7-day retention and an index at `~/.aikill/index.json`
(`aikill restore`); `--force`/`--purge` should be required to bypass the trash.

## Design Tokens

Both themes; use 24-bit color, fall back to the nearest ANSI-16 when the terminal lacks truecolor.

| token | dark | light | used for |
|---|---|---|---|
| `bg` | `#101013` | `#f4f1ea` | terminal background |
| `panel` | `#16161b` | `#fbf9f4` | status bar, modal fill |
| `panelAlt` | `#1c1c23` | `#efece4` | column headers, inline fields |
| `fg` | `#d7d7dc` | `#2c2a26` | primary text |
| `dim` | `#8b8b95` | `#76726a` | secondary text |
| `faint` | `#5b5b65` | `#a8a397` | tertiary / hints |
| `border` | `#2c2c35` | `#ddd8cc` | block borders, empty bar track |
| `sel` | `#23232e` | `#e8e3d6` | selected row background |
| `selFg` | `#f0f0f5` | `#1b1a17` | selected row text |
| `good` | `#84d48f` | `#2f8a3f` | safe / success |
| `warn` | `#e3b673` | `#a9701a` | review / stale / running |
| `bad` | `#ef8c7d` | `#cb5341` | marked-for-deletion / errors |
| `info` | `#7cc2e8` | `#2f76a8` | paths, protected `★` |
| `headerBg` | `#0b0b0e` | `#ebe7dd` | header row |

Accents (`accent` token): indigo `#93a4ff` / `#5159d4`, teal `#5fd6bf` / `#1c9685`, amber `#e6b552` / `#b07414`
(dark / light).

Agent chip colors — `[foreground, background]`, dark then light:

| agent | dark | light |
|---|---|---|
| claude | `#f0a47c` on `#43210f` | `#a5512b` on `#f6ddcf` |
| codex | `#7fd8c2` on `#0f3a32` | `#0b6052` on `#cfeee6` |
| copilot | `#86b8ec` on `#10314f` | `#2d6ba3` on `#d6e7f6` |
| cursor | `#c4a7f0` on `#2c1f47` | `#5d3aa0` on `#e7ddf6` |
| gemini | `#f0c879` on `#42330c` | `#8a6310` on `#f3e7c4` |
| aider | `#90d890` on `#123a1d` | `#2f8a3f` on `#d4eed9` |
| continue | `#e8a6c5` on `#3d1b2d` | `#9c3a68` on `#f4d9e6` |
| windsurf | `#a9b6c8` on `#242a33` | `#4a5666` on `#dfe4ea` |
| amp | `#cbe892` on `#334314` | `#6b8d25` on `#e8f3d3` |
| cline | `#e592e8` on `#421443` | `#8a258d` on `#f2d3f3` |
| zed | `#9296e8` on `#141643` | `#252b8d` on `#d3d4f3` |
| goose | `#e89297` on `#431417` | `#8d252c` on `#f3d3d5` |
| opencode | `#92dce8` on `#143d43` | `#257f8d` on `#d3eff3` |
| junie | `#92e8b2` on `#144325` | `#258d4c` on `#d3f3df` |
| devin | `#e8e892` on `#434314` | `#8d8d25` on `#f3f3d3` |
| droid | `#aee892` on `#234314` | `#488d25` on `#def3d3` |
| rovodev | `#cd92e8` on `#341443` | `#6c258d` on `#e9d3f3` |
| kilocode | `#e892d2` on `#431437` | `#8d2573` on `#f3d3eb` |
| qwen | `#a192e8` on `#1c1443` | `#38258d` on `#d8d3f3` |
| trae | `#92a9e8` on `#142043` | `#25418d` on `#d3dbf3` |

The 8 original hues were picked by eye; the 12 new ones were generated to maximize pairwise hue
spacing against the fixed 7 saturated originals (windsurf's desaturated blue-gray is a deliberate
one-off outlier — see the Triage section below — and stays out of the spacing pool), holding
lightness/saturation within the same range the originals occupy (~70-80% dark-fg lightness, one
saturated hue per agent). None of the 12 new chips repeat windsurf's desaturated treatment.

Chips are always rendered as ` agent ` (one leading and trailing space) in bold.

**Glyphs** — kind: `≣` sessions, `◰` cache, `⌇` logs, `⚙` config, `▤` rules.
Risk: `●` safe, `◐` review, `★` keep. Bars: `█` filled, `░` empty, `▰`/`▱` for discrete meters.
Selection marker `▌`. Section heading marker `▍`. Delete `⌫`. Spinner `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`.
Borders are rounded: `╭ ╮ ╰ ╯ ─ │`, with the title inset as `┤ title ├`.
All of these are in the ratatui/crossterm-safe range; avoid emoji in the grid — they are double-width and break
column alignment (that is why the bot/scope mark is box-drawing art, not `🤖🎯`).

## Assets

None. Everything is text and box-drawing characters. No images, no icon font.

## Files

- `Aikill.dc.html` — the interactive prototype (all five layouts, splash, modals, both themes, three accents).
  Open it in a browser; keys `1`–`5`, `t`, `T`, `g`… all work.
- `support.js` — runtime needed to open the prototype locally; not part of the design.

## Notes for implementation

- Structure the Rust side as `scanner` (parallel walk, per-agent adapters, size/mtime aggregation) → `model`
  (`Vec<Target>` + selection/marks) → `ui` (one `draw_*` fn per layout). The layouts share the header, key-hint
  row, status bar and modal stack — build those once.
- The scan must stream: the splash shows results as they arrive, and the main view should be usable before the
  walk finishes (npkill's key affordance).
- Ship the headless mode shown in the mock's "Same thing, headless" panel: `--safe --yes`, `--older-than <dur>`,
  `--json`. It makes the tool usable in CI and is cheap once the scanner is separate from the UI.
- Nx monorepo: the Rust crate builds per-platform binaries; the npm package resolves the right prebuilt binary on
  `npx aikill` and falls back to `cargo install` only if no prebuilt matches.

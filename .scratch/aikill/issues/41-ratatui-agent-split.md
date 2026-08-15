Type: task
Status: resolved
Blocked by: 39

## Question

Build the Agent split view (view 2) per `design/README.md`'s "2. Agent split" section, against the
chrome/modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
screen](39-ratatui-chrome-splash-scanner.md) establishes. Second of the 4 remaining views —
introduces `AppState`'s other selection family (`move_agent_selection`/`agent_index`), which
[Triage](42-ratatui-triage.md) also shares, so building this one first lets Triage reuse whatever
agent-selection rendering conventions land here.

Three regions: a 34-cell left sidebar `Agents` (2 lines/agent: chip + name + `N paths`, then a
14-cell size bar + total size; selected agent gets `sel` background + `▌` markers — **lists every
agent**, not found-only, per the design doc's explicit contrast with Triage; with 20 agents this
can exceed the sidebar's height, clip to what fits + trailing `+ N more`, matching the sidebar
overflow fix already ported into `design/README.md`/`Aikill.dc.html` by [Chip colors + Triage
layout for 20 agents](34-chip-colors-triage-layout-20-agents.md)); a top-right per-agent list
(`≈56%` of body height, titled `<Agent name> · N paths`, rows = checkbox/kind glyph/path/age/size/
risk dot); a bottom-right `Detail` block (path, label/value rows, wrapped note, action-hint line).

`AppState::all_agent_ids()` (declared order, all 20) and `targets_for_agent()` already back this
directly — no `AppState` changes expected, but note any real gap if one surfaces.

Register this view's sidebar rows, list rows, and detail action hints in the shared mouse hit-test
registry from ticket 39. Add this view's key hints (including `←`/`→`/`h`/`l` for agent switching,
already wired in `AppState`) to the shared key-hint row.

Out of scope: `TestBackend` snapshot tests (deferred to the map's "Testing strategy" fog — verify
via pty run instead, same as ticket 39).

Verify with a real pty run against this dev machine's real installs, showing the sidebar's overflow
clipping (this machine likely has fewer than 20 agents installed — verify the `+ N more` logic with
a fixture if the real install count doesn't exercise it) and agent-switching updating both the list
and detail panes. `cargo build/test/clippy -D warnings/fmt --check` and the full Nx workspace must
stay green.

## Answer

Built `crates/aikill/src/ui/agent_split.rs`: a 34-cell `Agents` sidebar (`Layout` `Length(34)` +
`Min(0)`), a `Percentage(56)`/`Min(0)` vertical split on the right for the per-agent list and
`Detail` block, following the reference ticket's `Block`/`RowBuilder`/`HitRegistry` conventions
throughout.

**Real deviation from the mock, flagged deliberately**: `Aikill.dc.html`'s `sidebarMaxVisible()`
hard-caps keyboard navigation at whatever the sidebar can show — agents past the visible window
are simply unreachable via `←`/`→` in the mock. That's a fixed-grid simplification that doesn't
hold up here: `AppState::move_agent_selection` (from ticket 38, well before this one) already
clamps across the *full* `all_agent_ids()` range with no notion of "visible," and giving it one
would mean threading terminal dimensions into the state layer for a UI-only concern — a real
`AppState` change the ticket didn't anticipate needing. Instead, the sidebar **scrolls its window**
to keep the selected agent inside it (a render-only fix, `AppState` untouched): scrolled to the
top shows a trailing `+ N more`, scrolled to the bottom shows `+ N more ↑`, and mid-list shows
both (`↑ N · M more ↓`). This satisfies the design doc's "navigation is bounded to the same visible
set" in spirit — the selection is always inside what's rendered — while keeping every agent
reachable, which the mock's literal behavior doesn't. Verified via pty: walking `l` 19 times from
Claude Code lands on Trae with `+ 2 more ↑`; one more `l` stays clamped at Trae (no wrap); walking
back `h` 10 times lands mid-list on Cline with the window scrolled to keep it visible.

Small, noted amendments (the ticket flagged these as expected if a real gap surfaced):
- `AppState::targets_for_agent` bumped from private to `pub(crate)` — the ticket's own framing
  ("already back this directly") assumed it was reachable from `ui::agent_split`, but nothing
  outside `app.rs` had needed it before.
- `AppState::select_list_index` (mouse click → list selection, added by ticket 39) was hardcoded to
  clamp against `visible_targets().len()` — correct for Scanner/Path tree, wrong for Agent split's
  `targets_for_agent`-backed list. Made it view-aware, mirroring `move_selection`'s own per-view
  branch.
- New `AppState::select_agent_index` (mouse click → sidebar row), mirroring
  `move_agent_selection`'s `AgentSplit` arm including its `list_index` reset.
- New `theme::agent_display_name` — nothing needed the friendly form ("Claude Code", "GitHub
  Copilot", …) before this ticket; ported verbatim from `Aikill.dc.html`'s `AGENTS[...].name` table.

Hit-testing: registered sidebar rows (`HitAction::SelectAgentIndex`), list rows (reused
`SelectListIndex`), and — per the ticket's explicit "register... detail action hints" instruction —
the two action-hint segments that map to a real `AppState` call (`[space] mark` →
`ToggleMarkSelected`, `[d] delete` → `OpenDeleteConfirm`, both new `HitAction` variants wired in
`main.rs::handle_click`). `[o] reveal in $EDITOR`/`[i] ignore rule` stay decorative text, unregistered
— same precedent as Scanner's `[b]` tar-backup hint (no feature behind them). The whole action-hint
line renders in `faint` with no per-key accent styling, per `design/README.md`'s explicit color
call for this one line (unlike Path tree's bulk actions, which do bold the key).

**Real bug caught during pty verification, fixed before this was ever left for review**: the
`Detail` block originally read `items.first()` instead of `items.get(state.selection.list_index)` —
selecting a different row (by keyboard or by clicking) moved the list's own highlight correctly but
left `Detail` frozen on the first item. Caught by scripting a real mouse click on the list's 2nd row
and diffing the `Detail` block's rendered path/size against what was actually selected; fixed and
re-verified.

**Verified end-to-end** via a Python pty driver + `pyte` (same approach as ticket 39/40) against
this dev machine's real installs (429 targets, 6 populated agents: claude/copilot/cursor/junie/
windsurf/zed): sidebar lists all 20 agents with correct chip/name/count/size-bar/total per agent,
`+ N more` overflow scrolling exercised in both directions (this machine has only 6 populated
agents, but the sidebar lists all 20 regardless of what's found, so the 20 > visible-capacity
overflow is real, not a fixture), agent switching (`l`/`h`, both keyboard and mouse) updates the
list and Detail panes correctly, empty agents (e.g. Codex, 0 paths) show "nothing found for this
agent on this machine" without a panic, and the delete-confirm mouse click opens a real Confirm
modal scoped to exactly the one marked path (never confirmed — `Enter` was deliberately never
sent, so nothing was actually deleted from this dev machine). `cargo build/test/clippy -D
warnings/fmt --check` and the full Nx workspace pipeline stay green; no new `#[test]`s (62
unchanged) per this ticket's own deferral to the map's "Testing strategy" fog, same as ticket 39's
precedent. Nothing committed — left for the user to review. [Triage](42-ratatui-triage.md) is next
(built after this one so it can reuse whatever agent-selection rendering conventions landed here);
[Overview](43-ratatui-overview.md) remains last.

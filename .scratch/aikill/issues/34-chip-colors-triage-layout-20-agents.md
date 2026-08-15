Type: prototype
Status: resolved

## Question

`design/README.md`'s agent-chip color table (`[foreground, background]`, dark + light) only defines
8 entries — the original agent set. All 20 `AgentId` variants now exist in the Rust model (per
[Agent path detection: orphan-detection logic consolidation](14-orphan-detection-logic.md) and the
three scanner-adapter batch tickets), so the other 12 (amp, cline, zed, goose, opencode, junie,
devin, droid, rovodev, kilocode, qwen, trae) have no chip color yet.

Separately, `design/README.md`'s Triage view (screen 5) is specified as a fixed **2-row × 4-card
grid, one card per agent** — exactly sized for 8. With 20 agents this either needs to become
scrollable/paginated, show only installed/nonzero agents, or something else entirely.

Resolve both, as one design pass against `Aikill.dc.html`:

- Pick chip `[fg, bg]` pairs (dark + light) for the 12 new agents, following whatever rule made the
  original 8 look distinct and coherent (hue spacing, saturation/lightness range, contrast ratio).
- Decide how the Triage view handles >8 agents: fixed grid that grows/scrolls, cards only for
  agents with ≥1 target found, pagination, a different card size, or a different layout entirely.
- Port the decision back into `design/README.md` (the color table + the Triage view section) and,
  if the grid mechanics change, into `Aikill.dc.html` itself — per the map's Notes, UX truth lives
  only in those two files, never forked into this ticket.

## Answer

Grilled to 4 decisions, then checked them against a throwaway prototype
(`design/prototype-triage-20-agents.html`, captured on the `prototype/triage-20-agent-chips` branch,
not on `develop`) before porting anything back:

1. **Triage cards are found-only** — an agent with 0 targets on this machine gets no card, matching
   how `byAgent()` is filtered everywhere else and how this dev machine's real runs actually look
   (6 of 20 installed at a time).
2. **Grid caps at 2 visible rows and scrolls**; the detail strip below never shrinks to make room —
   it stays pinned at exactly the height/position it always had.
3. **Overflow affordance: an edge scrollbar** (`▲`/`▼` end caps, `accent` thumb over a `border`
   track on the grid's right edge) — the winning pick from 3 prototyped variants (partial-row
   peek-and-fade, edge scrollbar, text row-counter footer).
4. **The 12 new chip colors follow the existing 8's saturated-hue recipe**, not clustered by product
   lineage — max pairwise distinguishability was judged more valuable than grouping VS-Code-fork
   agents visually. Windsurf's desaturated outlier stays a one-off; none of the 12 new chips repeat
   it.

Colors were derived, not hand-picked: read the existing 7 saturated agents' hues (~21°-332°,
windsurf excluded as the deliberate desaturated outlier), then greedily inserted 12 new hues to
maximize minimum pairwise spacing around the wheel, holding lightness/saturation to the same range
the originals occupy (dark-fg ~L74/S65, dark-bg ~L17/S55, light-fg ~L35/S58, light-bg ~L89/S58).
Final spacing is fairly even (13°-25° gaps; tightest cluster is the existing blue/purple region
around copilot/cursor, unavoidable since those hues were fixed).

**Ported into `design/README.md`**: 12 new rows in the chip color table plus a note on how they were
derived; the Triage section rewritten for found-only cards, the 2-row cap + scroll, the edge
scrollbar, and the pinned detail strip; the Agent-split (screen 2) section gained a note that its
sidebar is deliberately *not* found-only (it's a scoping list, not a results grid) and now clips
with a `+ N more` line past whatever height fits, since 20 agents can also overflow that sidebar —
a real gap this ticket's scope didn't originally name but that extending `AGENT_ORDER` to 20
immediately exposed.

**Ported into `Aikill.dc.html`**: `AGENTS` + `AGENT_ORDER` extended to all 20 (declared order matches
the Rust `AgentId` enum); new `foundAgents()` and `sidebarMaxVisible()` helpers; `drawCards()`
rewritten for the capped/scrolled grid, fixed detail-strip position, and the edge-scrollbar draw;
`onKey`/`currentListLen`/`currentItem` fixed to index the found-agent list for view 5 instead of
raw `AGENT_ORDER` (previously hard-coded to `Math.min(7, …)`, a latent bug once the array grew past
8); `drawSplit()` (view 2) similarly fixed from a hard-coded 7-agent bound to a clipped, dynamically
sized visible window with overflow indicator. Verified: extracted and ran the file's inline script
through `new Function()` for a syntax check (clean), and ran the data/derivation logic (`AGENT_ORDER`,
`AGENTS`, `byAgent`) standalone in Node — confirms all 20 agents present with 20 unique dark-fg
hues, and that the fixture `ITEMS` array (only ever covered the original 8 agents) makes `foundAgents()`
return exactly the original 8 in the live demo. That means **the Triage scrollbar path is
implemented and correct but not visually exercised by the current interactive mock** — the fixture
dataset was deliberately not expanded to cover the 12 new agents (would have meant touching every
other view's hardcoded totals, e.g. the header's "18 targets" string, for a demo-only payoff); the
Agent-split overflow-clip path *is* exercised live (20 agents against a ~14-visible cap). No
automated browser/visual check was run — only Node-level logic verification; a human should eyeball
`Aikill.dc.html` views 2 and 5 before treating this as fully verified.

Nothing else changed. The prototype file was removed from `develop` after being captured on its own
branch, per the prototype skill's capture step.
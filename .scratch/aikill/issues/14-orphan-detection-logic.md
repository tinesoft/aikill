Type: grilling
Status: resolved
Blocked by: 01, 02, 03, 04, 05, 06, 07, 08, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26

## Question

`design/README.md`'s Path tree view has an `[O]` bulk action for "orphans (repo gone)" and the
`Target` model implies each target can carry orphan status as part of its `risk`/`note`. This
ticket is blocked on all per-agent path-detection research tickets (the original 8 plus the 12
added when agent scope expanded to spec-kit's list) because it needs their findings to answer:

- Which of the 8 agents even have project-scoped (as opposed to only-global) config/cache/session
  state? Orphan detection only applies to project-scoped state.
- For those that do, what's the actual signal that "the repo is gone" — is the project path
  recorded inside the agent's own state (so aikill can read it and check `Path::exists()`), or does
  aikill have to infer it structurally (e.g. a project-local `.claude/` with no enclosing `.git/`
  after some directory that used to be a repo root)?
- Should orphan detection require the parent to specifically be a now-deleted **git repo**, or any
  now-deleted directory the config once lived under?
- How this interacts with the `Risk` classification: is "orphan" a status independent of
  Safe/Review/Keep (an orphaned session history is presumably still `Review`, just also flagged
  orphaned), or does going orphaned demote something from `Keep` to `Safe`?

Use `/grilling` to work through this with the user; use `/domain-modeling` if new terminology
surfaces. This ticket's resolution is what unblocks the (currently fog) scanner-implementation
work.

## Answer

Terminology (`OrphanStatus`, `Confidence`, "self-orphaning") is now codified in
[`CONTEXT.md`](../../../CONTEXT.md); the additive-to-`Risk` rule is recorded as
[ADR-0001](../../../docs/adr/0001-orphan-status-is-confidence-tiered-and-additive-to-risk.md).
This ticket settles the design; the field itself isn't implemented yet.

**1–2. `Target` model change and definition of "gone".** Add `orphaned: OrphanStatus` to `Target`
(mechanical port-back to `design/README.md`'s struct, same class of edit as the pending `AgentId`
update). "Gone" means the recorded path no longer exists on disk — not specifically "was a git
repo"; none of the 20 agents' own state distinguishes that, so checking it isn't possible with the
data actually available.

**3. Relationship to `Risk`.** Additive only (ADR-0001). `Risk` is decided solely by the adapter;
orphan status never changes `Safe`/`Review`/`Keep`, it only adds sort priority and `[O]`
bulk-action eligibility.

**4. `OrphanStatus` shape.** Four states, not a bool:
- `NotApplicable` — structurally can't be orphaned: self-orphaning project-local files (Aider's
  `.aider*` family, `.continue/`, `.clinerules`, `.codex/`, project-local rules files generally),
  or purely global/non-project-scoped items (Copilot's hash-keyed project-context cache, Amp's
  global skills/plugins dirs, Zed's `threads.db` as a whole).
- `Unknown` — project-scoped in principle, no detection mechanism found yet. A research gap
  expected to close, not permanent: Devin (session format undocumented), Factory Droid
  (`<project-id>` scheme undocumented), Zed's Agent threads (no workspace column exists),
  Trae's `ModularData` (explicitly no partitioning evidence — do not attempt), Kilo Code's
  current era (field unconfirmed, not confirmed absent).
- `NotOrphaned` — checked, the project still exists.
- `Orphaned(Confidence)` — checked, the project's recorded path is gone.
  - `Confirmed`: Gemini, Amp, Claude Code, Codex, Continue, Copilot, Cline, Goose, Cursor,
    Windsurf, Qwen (per-transcript `cwd`, no cheap registry but still directly recorded),
    opencode (root-commit-SHA check, same certainty tier via a different mechanism), Kilo Code
    *legacy era only*.
  - `Inferred`: RovoDev (undocumented `workspace` field), Junie (name-keyed, collision-prone),
    Trae's standard VS-Code-fork layer (not `ModularData`).

**Cursor/Windsurf pointer-vs-content split.** Only the `workspaceStorage/<hash>/` pointer directory
is orphan-eligible (`Safe` once confirmed orphaned). The shared global chat DB it points into is a
separate, single, non-orphanable `Target` (`NotApplicable`, `Review`, shown once — not per
project). There is no per-project "reclaim just this project's chat rows" operation; don't model
one.

**Devin/`devin-cli` path collision.** Handled at the adapter level, not as a universal rule: the
adapter trait (scanner-implementation ticket's job, not this one) should allow an optional
"verify ownership" hook beyond path-matching. Only Devin's adapter needs it for v1 — no other
agent's research surfaced a same-path collision.

**Shared rules-file dedup.** Out of this ticket's scope — it's an attribution problem (which
adapter owns a file multiple tools read), not an orphan-detection problem. Left exactly where it
already sat in the map's "Not yet specified," for the scanner-implementation ticket.


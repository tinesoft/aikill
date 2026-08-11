Type: grilling
Status: open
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


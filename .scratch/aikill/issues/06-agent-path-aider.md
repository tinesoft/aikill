Type: research
Status: resolved

## Question

What on-disk paths does **Aider** use for config, cache, logs, and session/chat history, on macOS,
Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state (Aider is known for `.aider*` files dropped directly into the repo
  root — enumerate them).
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full findings: [`.scratch/aikill/research/agent-path-aider.md`](../research/agent-path-aider.md).

**Global (`~/.aider/` + home-dir dotfiles):** `~/.aider.conf.yml`, `~/.env`,
`~/.aider.model.settings.yml`, `~/.aider.model.metadata.json` (config — all **Keep**);
`~/.aider/analytics.json` (**Review** — regenerable but re-triggers opt-in with a new UUID if
deleted), `~/.aider/oauth-keys.env` (**Keep** — live API key), `~/.aider/installs.json` and
`~/.aider/caches/*` (model pricing/OpenRouter list/help index — all **Safe**, time-boxed caches).
Windows uses the same `Path.home()`-relative layout (`%USERPROFILE%\...`); docs don't call out
OS-specific differences.

**Project-local (repo root or cwd if no git repo) — the `.aider*` family:**
`.aider.conf.yml`, `.env` (config, **Keep**); `.aider.input.history` (**Safe**);
`.aider.chat.history.md` — single append-only Markdown transcript per project, new sessions append
`####`-timestamped sections rather than one-file-per-session (**Review**, may hold pasted
secrets/code); `.aider.llm.history` — opt-in raw LLM log (**Review**); `.aider.model.settings.yml`
/ `.aider.model.metadata.json` (**Keep**); `.aider.tags.cache.v3/` or `.v4/` — a `diskcache`
directory keyed by file mtime for the repo-map tag parser (**Safe**, aider itself falls back to
memory cache if it can't be written, per GH #3915/#4136/#2855); `.aiderignore` (**Keep**,
user-authored). Aider also defaults to appending `.aider*` (and untracked `.env`) to the repo's
`.gitignore` on startup (`check_gitignore()` in `aider/main.py`) — confirming these are meant to
stay untracked/local. A single `.aider*` glob plus the `.tags.cache.v*` directory variant covers
essentially all of it.

**Session transcripts:** one growing `.aider.chat.history.md` per project (not per-session files);
age/size read from that single file's mtime, no session-UUID directory to enumerate.

**Orphan detection:** weak/moot for Aider specifically — there is no global manifest under
`~/.aider/` mapping projects to paths, so project-local `.aider*` files can't become "orphaned"
independently of their repo: if the repo directory exists they're live, if it's deleted they go
with it. aikill needs its generic "does this still look like a live project dir" check, not an
Aider-specific orphan signal; the only global state (`~/.aider/*`) never references a project path
at all.

Gaps flagged in the research doc (not confirmed against source, only a secondary
source/agent-safehouse.dev): `~/.aider/caches/help.<version>/` vector index, and temp-dir usage
for voice/clipboard artifacts.


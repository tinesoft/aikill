# Research: Aider on-disk paths (config, cache, logs, sessions)

Label: wayfinder:research · Ticket: `06-agent-path-aider.md`

Aider (Aider-AI/aider, Python, pip/pipx/uv install) is unusual among the eight agents aikill
targets: most of its state is **project-local dotfiles dropped directly in the repo root / cwd**,
not a global per-user store. The global `~/.aider/` directory is comparatively small and mostly
non-conversational (analytics, cache, install bookkeeping, OAuth token).

Aider was not installed in this environment, so findings are sourced from aider.chat docs and
the Aider-AI/aider GitHub source (raw file fetches), not local inspection. Every path below is
tagged with its primary source.

## Global (per-user) paths

| OS | Purpose | Path | Source |
|---|---|---|---|
| macOS/Linux | Global YAML config | `~/.aider.conf.yml` | [aider_conf.html](https://aider.chat/docs/config/aider_conf.html) |
| Windows | Global YAML config | `%USERPROFILE%\.aider.conf.yml` | same (docs don't call out Windows separately; `Path.home()` resolves there) |
| macOS/Linux | Global `.env` | `~/.env` | [dotenv.html](https://aider.chat/docs/config/dotenv.html) |
| Windows | Global `.env` | `%USERPROFILE%\.env` | same |
| all | Global model settings | `~/.aider.model.settings.yml` | [adv-model-settings.html](https://aider.chat/docs/config/adv-model-settings.html) |
| all | Global model metadata | `~/.aider.model.metadata.json` | same |
| all | Analytics opt-in + anonymous UUID | `~/.aider/analytics.json` | `aider/analytics.py` — `data_file = Path.home() / ".aider" / "analytics.json"` |
| all | OAuth-obtained API keys (e.g. OpenRouter PKCE flow) | `~/.aider/oauth-keys.env` | `aider/main.py`, `load_dotenv_files()` — `oauth_keys_file = Path.home() / ".aider" / "oauth-keys.env"` |
| all | First-run-per-version tracking | `~/.aider/installs.json` | `aider/main.py`, `is_first_run_of_new_version()` — `installs_file = Path.home() / ".aider" / "installs.json"` |
| all | Cache root | `~/.aider/caches/` | `aider/models.py` — `Path.home() / ".aider" / "caches"` |
| all | Cached LiteLLM model pricing/context-window table (24h TTL) | `~/.aider/caches/model_prices_and_context_window.json` | same |
| all | Cached OpenRouter model list | `~/.aider/caches/openrouter_models.json` | via GitHub source search, same cache dir convention |
| all | `/help` command's local vector index (llama-index) | `~/.aider/caches/help.<version>/` | secondary source (agent-safehouse.dev sandbox report); not independently confirmed in fetched source excerpts — treat as **unverified**, flag for future confirmation |
| all (`--gui`) | Streamlit's own config, only created if `aider --gui` is ever used | Streamlit's standard config dir (`~/.streamlit/`) | secondary source; Streamlit-owned, not Aider-owned — out of scope for an Aider adapter, note only |

Docs are explicit that **`.aider.conf.yml`, `.env`, `.aider.model.settings.yml`, and
`.aider.model.metadata.json` are each searched in the same three-tier order: home directory → git
repo root → current directory**, with later files overriding earlier ones (`--config`,
`--env-file`, `--model-settings-file`, `--model-metadata-file` can override the default filename
entirely). This means a global file may not exist at all if the user only ever configures
per-project.

## Project-local paths (dropped in git repo root, or cwd if no git repo)

This is the signature Aider behavior the ticket calls out. All of the following default filenames
are documented CLI options with overridable names (`--chat-history-file`, etc.):

| File / dir | Purpose | Format | Source |
|---|---|---|---|
| `.aider.conf.yml` | Project-level config, overrides global | YAML | [aider_conf.html](https://aider.chat/docs/config/aider_conf.html) |
| `.env` | Project-level env vars (API keys), overrides global `~/.env` | dotenv | [dotenv.html](https://aider.chat/docs/config/dotenv.html) |
| `.aider.input.history` | Readline history of what the user typed at the aider prompt | plain text, one entry per line, append-only | [options.html](https://aider.chat/docs/config/options.html) `--input-history-file` |
| `.aider.chat.history.md` | Full transcript of every chat session (prompts + LLM responses) in this repo, appended across runs | Markdown, `#### <timestamp>` session headers | [options.html](https://aider.chat/docs/config/options.html) `--chat-history-file`; behavior corroborated by `--restore-chat-history` flag |
| `.aider.llm.history` | Raw LLM request/response log — **off by default**, only created if `--llm-history-file` is set | text | [options.html](https://aider.chat/docs/config/options.html) `--llm-history-file` |
| `.aider.model.settings.yml` | Project-level model settings (extra models / params) | YAML | [adv-model-settings.html](https://aider.chat/docs/config/adv-model-settings.html) |
| `.aider.model.metadata.json` | Project-level model metadata (context window, cost) | JSON | same |
| `.aider.tags.cache.v3/` or `.aider.tags.cache.v4/` | Repo-map tag cache — a `diskcache`-backed **directory** (SQLite-based on-disk cache), keyed by absolute file path → `{mtime, tags}`, used to avoid re-parsing unchanged files for the repo map | binary/SQLite via `diskcache` | `aider/repomap.py` — `TAGS_CACHE_DIR = f".aider.tags.cache.v{CACHE_VERSION}"`, `CACHE_VERSION = 3` (or `4` when `USING_TSL_PACK`); rooted at `Path(self.root) / self.TAGS_CACHE_DIR` where `root` defaults to `os.getcwd()` if aider isn't given a repo root |
| `.aiderignore` | Aider-specific ignore file (like `.gitignore` but for aider's own file discovery); **user-authored**, not generated | plain text, gitignore syntax | [options.html](https://aider.chat/docs/config/options.html) `--aiderignore` |
| `.gitignore` (modified, not created) | Aider offers/defaults to appending `.aider*` (and `.env` if present and untracked) to the repo's existing `.gitignore` on startup | — | `aider/main.py`, `check_gitignore()` — `if not repo.ignored(".aider"): patterns_to_add.append(".aider*")`; controlled by `--gitignore`/`--no-gitignore` (default: on) |

Every one of these follows the `.aider*` naming convention except `.env` and the mutated
`.gitignore` — which is exactly why the ticket's premise (enumerate `.aider*` files precisely)
matters for aikill's scan glob: a single `.aider*` glob at repo root, plus `.aider.tags.cache.v*`
as a directory variant, catches nearly everything project-local **except** the shared `.env`
(too broad/dangerous to treat as an aider artifact) and the `.gitignore` line (a mutation, not a
file to delete).

Location precision: `.aider.tags.cache.v{3,4}` is rooted at whatever `root` `RepoMap` receives —
in normal git-repo usage that's the git root; run outside a git repo, it falls back to
`os.getcwd()`. The other `.aider.*` project files are placed via the same three-tier
home/git-root/cwd resolution as the global configs, so **in a plain (non-git) working directory
they land in cwd**, not some hidden fallback — aikill should not assume "project-local aider
files ⇒ inside a `.git` repo."

## Session / conversation transcript details

- **Primary transcript**: `.aider.chat.history.md` in the project root. It is a single
  append-only Markdown file per project (not one file per session) — new sessions append new
  `####`-delimited entries with timestamps, rather than creating separate files. `--restore-chat-history`
  reloads it back into context on the next run.
- **Input history**: `.aider.input.history` is the analogous readline-style log of just the raw
  commands/messages the user typed (no LLM output), also append-only per project.
- **Raw LLM log**: `.aider.llm.history`, opt-in only (`--llm-history-file`), same per-project
  append-only pattern.
- No evidence of per-session UUID-named transcript files (unlike Claude Code's per-session JSONL)
  — Aider's model is "one growing history file per project," so age/size read from that single
  file's mtime, not a session directory listing.
- Voice-mode recordings and other ephemeral artifacts (clipboard-image paste, editor scratch
  files) are written under the OS temp dir (`$TMPDIR`/`%TEMP%`) and cleaned up by aider itself —
  secondary-source claim (agent-safehouse.dev), not confirmed against source in this pass; low
  priority for aikill since they shouldn't outlive the process.

## Safe / Review / Keep classification

Per `design/README.md`'s `Risk` enum (`Safe` = `●`, `Review` = `◐`, `Keep` = `★`):

| Path | Verdict | Why |
|---|---|---|
| `.aider.tags.cache.v3/` / `.v4/` | **Safe** | Pure derived cache (diskcache of parsed tags keyed by mtime); aider regenerates it transparently and even falls back to an in-memory cache if it can't write one (see GH issues #3915, #4136, #2855 about SSH/network-FS fallback) |
| `.aider.input.history` | **Safe** | Convenience readline history only; no unique data, not referenced by config |
| `~/.aider/caches/*` (pricing/model-list JSON, help vector index) | **Safe** | Explicitly time-boxed caches (24h TTL) re-fetched on demand |
| `~/.aider/installs.json` | **Safe** | Pure bookkeeping for first-run-per-version nags; regenerated |
| `~/.aider/analytics.json` | **Review** | Regenerable, but deleting it silently re-opts the user into analytics with a *new* anonymous UUID and can re-trigger the opt-in prompt; low-risk data loss but a behavior change worth surfacing, not auto-deleting |
| `.aider.chat.history.md` | **Review** | This *is* the conversation history the ticket calls out — may contain pasted secrets/proprietary code discussed with the LLM; user should see size/age before deleting, same tier as Claude Code session transcripts |
| `.aider.llm.history` | **Review** | Same rationale as chat history, opt-in and typically larger/more sensitive (raw API payloads) when present |
| `.aider.conf.yml`, `.aider.model.settings.yml`, `.aider.model.metadata.json` (project and global) | **Keep** | Active user configuration — model routing, credentials-adjacent settings, custom model definitions; deleting silently changes aider's behavior on next run |
| `.env` (project or global) | **Keep** | Contains API keys; never delete, and arguably out of aikill's scope entirely since it's not aider-exclusive (shared convention with countless other tools) |
| `~/.aider/oauth-keys.env` | **Keep** | Live API credentials obtained via OAuth; equivalent to a secrets file |
| `.aiderignore` | **Keep** | User-authored ignore rules, not generated |
| `.gitignore` | **Keep** (do not touch) | Aider only appends to it; it's a shared, user/repo-owned file never fully "owned" by aider |

## Orphan-detection signal

Aider gives aikill **weaker** orphan signal than agents that keep a global per-project registry
(e.g. Claude Code's project-keyed session index): there is no central manifest anywhere under
`~/.aider/` that lists "projects aider has touched" or maps a project id back to a filesystem
path. Consequences for aikill's orphan-detection logic (per ticket `14-orphan-detection-logic.md`):

- **Project-local files are self-orphaning by construction.** Because `.aider.chat.history.md`,
  `.aider.input.history`, `.aider.tags.cache.v*`, and per-project `.aider.conf.yml` live *inside*
  the repo working tree itself, they cannot become orphaned independently of the repo — if the
  repo directory exists, the files are "live" (or at least co-located with something the user
  still has); if the repo directory is deleted, the files are deleted with it. There is no
  separate "pointer" state to reconcile. This means Aider needs **no orphan-detection heuristic
  for its project-local files** the way, say, a global `~/.cache/tool/<repo-hash>/` layout would
  — the standard "does this directory still look like a live project?" scan (e.g. `.git` present,
  recently modified non-aider files nearby) is what matters, not an aider-specific signal.
- **The only global, non-project-local state is `~/.aider/`'s handful of files**
  (`analytics.json`, `oauth-keys.env`, `installs.json`, `caches/*`), and none of them reference a
  specific project path at all — they are pure per-user, per-install bookkeeping. There is nothing
  to orphan-detect there either; they're either current (small, always relevant) or safe caches.
- **Practical implication for aikill's scanner**: Aider doesn't need the "is the parent repo
  gone?" check that agents with a global session-index need. Instead, aikill's *general* directory
  walk will naturally find `.aider*` clutter only in repos that still exist (since the scan walks
  live directories), and the interesting question for Aider specifically is just staleness (mtime
  of `.aider.chat.history.md` / `.aider.tags.cache.v*`) — not existence-of-parent. Docs are silent
  on any other cross-reference mechanism; no manifest, no repo-id file, no `.aider/project.json`
  was found in the docs or source examined.

## Gaps / things docs and fetched source did not confirm

- `~/.aider/caches/help.<version>/` (llama-index vector store for `/help`) — only seen in a
  secondary source (agent-safehouse.dev), not independently verified against `aider/help.py` or
  similar in this pass. Flag as **unconfirmed** before hard-coding into an adapter.
- Exact Windows path casing/behavior — aider.chat docs state search order (home / git root / cwd)
  without OS-specific caveats; assumed `Path.home()` semantics (`%USERPROFILE%`) since aider is a
  standard Python/`pathlib` app, not independently confirmed by fetching Windows-specific source
  paths.
- Temp-dir usage (voice recordings, clipboard images) — secondary source only, not confirmed in
  `aider/utils.py`/`aider/voice.py` in this pass; low priority since temp files aren't aikill's
  concern (OS already reclaims `$TMPDIR`).
- No changelog/HISTORY.html entries were reviewed for when each path was introduced/renamed
  (e.g. cache version v3→v4 bump); if precise version-gating matters later, `aider/HISTORY.html`
  is the place to check.

## Sources

- https://aider.chat/docs/config/aider_conf.html
- https://aider.chat/docs/config/dotenv.html
- https://aider.chat/docs/config/options.html
- https://aider.chat/docs/config/adv-model-settings.html
- https://aider.chat/docs/git.html
- https://aider.chat/docs/more/analytics.html
- https://aider.chat/docs/install.html
- https://raw.githubusercontent.com/Aider-AI/aider/main/aider/analytics.py
- https://raw.githubusercontent.com/Aider-AI/aider/main/aider/main.py
- https://raw.githubusercontent.com/Aider-AI/aider/main/aider/repomap.py
- https://raw.githubusercontent.com/Aider-AI/aider/main/aider/utils.py (checked, no relevant hits)
- https://github.com/Aider-AI/aider/blob/main/aider/models.py (cache dir constant)
- GitHub issues cross-checked for tags-cache behavior: Aider-AI/aider#2325, #2855, #3915, #4136
- https://agent-safehouse.dev/docs/agent-investigations/aider (secondary/community source, used
  only to cross-check and flag gaps, not as sole authority for any Safe/Review/Keep verdict above)

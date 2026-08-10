# OpenAI Codex CLI — on-disk paths (config, cache, logs, sessions)

Research for `.scratch/aikill/issues/02-agent-path-codex.md`. Codex CLI was not installed in the
research sandbox (`which codex` → not found, `~/.codex` absent), so this is doc/source-derived, not
directly observed. Primary sources: `openai/codex` GitHub repo (source + `docs/`) and OpenAI's
Codex docs site. Where the two disagreed or a claim only appears in a mirror/blog, that is flagged.

**Docs-site note:** `developers.openai.com/codex/*` now 308-redirects to `learn.chatgpt.com/docs/config-file/*`
(a recent docs migration) — treated as the same primary source. Several `codex-rs/*.md` files in the repo
(e.g. `docs/config.md`) are now stubs that just point at that site.

## 1. Global (per-user) state — all under `CODEX_HOME`

Codex resolves a single root directory for all local state, `CODEX_HOME`, defaulting to `~/.codex`
and overridable via the `CODEX_HOME` environment variable. Confirmed directly in source:
`codex-rs/core/src/config/mod.rs` documents the `codex_home: AbsolutePathBuf` field as "Directory
containing all Codex state (defaults to `~/.codex` but can be overridden by the `CODEX_HOME`
environment variable)", and `log_dir: PathBuf` defaults to `$CODEX_HOME/log`.
(https://github.com/openai/codex/blob/main/codex-rs/core/src/config/mod.rs)

| OS | Default `CODEX_HOME` |
|---|---|
| macOS | `~/.codex` (i.e. `/Users/<user>/.codex`) |
| Linux | `~/.codex` (i.e. `/home/<user>/.codex`) |
| Windows | `%USERPROFILE%\.codex` (i.e. `C:\Users\<user>\.codex`) |

Codex does **not** follow the XDG Base Directory spec on Linux — this is a long-standing open
feature request, not current behavior. See GitHub issues
[#1980](https://github.com/openai/codex/issues/1980) "Adhere to XDG Base Desktop Specification on
Linux platforms" and [#4407](https://github.com/openai/codex/issues/4407) "Change the hardcoded
`$HOME/.codex` path" — both open as of this research, confirming `~/.codex` is unconditional apart
from the `CODEX_HOME` override. So: no `XDG_CONFIG_HOME`/`XDG_CACHE_HOME` split to account for —
everything (config *and* cache *and* logs *and* sessions) lives in one tree.

A separate override, `CODEX_SQLITE_HOME` (or `--sqlite-home`), can relocate *only* the SQLite state
DBs away from `CODEX_HOME` — see §3. Also on Unix there's a system-wide layer,
`/etc/codex/config.toml`, lower precedence than the user config; not per-user state, likely
admin-managed, and out of scope for a per-user leftover scanner.

### Contents of `$CODEX_HOME` (`~/.codex` by default)

| Path (relative to `CODEX_HOME`) | Purpose | Kind | Risk |
|---|---|---|---|
| `config.toml` | Main user config (model, sandbox policy, MCP servers, `[projects]` trust table, `[otel]`, etc.) | Config | **Keep** |
| `auth.json` | Credentials — ChatGPT OAuth tokens (`id_token`/`access_token`/`refresh_token`/`account_id`) or a plaintext `OPENAI_API_KEY`, plus `auth_mode` and `last_refresh` | Config | **Keep** (sensitive — treat like a password; never surface contents, only existence) |
| `<profile-name>.config.toml` | Named profile overrides selected via `--profile` | Config | **Keep** |
| `AGENTS.md` / `AGENTS.override.md` | Global custom instructions, concatenated with any project-level `AGENTS.md` found walking down to cwd | Config | **Keep** (user-authored, not regenerable) |
| `hooks.json` | Global hook definitions | Config | **Keep** |
| `rules/*.rules` (esp. `rules/default.rules`) | execpolicy approval rules — `default.rules` is auto-appended by Codex as you approve commands in the CLI; other `*.rules` files are user-authored | Rules | **Review** (losing `default.rules` discards learned command approvals — annoying but not destructive; user-authored rule files are closer to Keep) |
| `history.jsonl` | Lightweight **command-only** log: one JSON line per turn with `session_id`, `timestamp`, and the text typed (not the model's replies) | Sessions | **Review** |
| `sessions/YYYY/MM/DD/rollout-<timestamp>-<uuid>.jsonl` (older/cold ones may carry a `.zst` suffix, Zstandard-compressed) | Full conversation transcripts — user/assistant messages, tool calls + output, file diffs, token usage. `codex resume`/`codex resume --last`/`codex resume --all` replay from these | Sessions | **Review** |
| `log/codex-tui.log` (older versions) or `logs/codex-tui-<timestamp>.log` (current, auto-rotated) | Plaintext debug/trace log, gated by `RUST_LOG` | Logs | **Safe** — the docs state directly: "Log files are rotated automatically. Old logs are kept for debugging but can be safely deleted." |
| `state_5.sqlite`, `logs_2.sqlite` (and similar versioned `*_N.sqlite` files) | SQLite index derived from the rollout files — thread metadata, searchable session attributes (see §3) | Cache | **Safe** — a rebuilt/backfilled index, not source of truth (rollout `.jsonl` files are); GitHub issues about corrupted `state_5.sqlite` ([#21750](https://github.com/openai/codex/issues/21750), [#23787](https://github.com/openai/codex/issues/23787)) are treated as recoverable by re-deriving from rollouts, which corroborates it's a cache |

**Known bloat, corroborating the "Safe"/"Review" split above (not from official docs, but from the
project's own issue tracker, which is a reasonable signal for what actually accumulates on disk):**
- `codex-tui.log` reported growing to **67 GB** from an unbounded retry loop
  ([#23722](https://github.com/openai/codex/issues/23722)).
- Individual session rollout files reported at **700 MB–2 GB** from repeated compaction history
  ([#24948](https://github.com/openai/codex/issues/24948)); one report of a single **732 MB** session
  file.
- Rollout `.jsonl` files are created world-readable, mode `0644`, on Unix
  ([#21660](https://github.com/openai/codex/issues/21660)) — reinforces that sessions can contain
  sensitive pasted content and should be `Review`, not silently auto-deleted, even though they're
  regenerable in the sense that losing them doesn't break Codex.

## 2. Project-local state

Codex reads project-scoped overrides from a `.codex/` directory inside a repo, and — unlike the
Claude Code ticket's `.claude/` — this is loaded only if the project is **trusted**. Trust is
recorded not in the project directory itself but centrally, in the *global* `~/.codex/config.toml`,
as a keyed table:

```toml
[projects."/absolute/path/to/repo"]
trust_level = "trusted"
```

If a project isn't trusted, Codex skips its `.codex/` layer entirely (config, hooks, rules) — user
and system config still load. Confirmed in the docs (learn.chatgpt.com/docs/config-file/config-basic,
redirected from developers.openai.com) and cross-referenced against GitHub issue
[#15433](https://github.com/openai/codex/issues/15433) ("Separate project trust state from
`~/.codex/config.toml` so global config can be VCS-managed"), which confirms trust currently lives
*inside* the global config file, not as a project-local marker file.

Project config is discovered by walking from the project root down to the current working
directory, loading every `.codex/config.toml` found along the way (closest wins). The project root
itself isn't git-derived by Codex as far as the docs describe — it's simply "wherever you invoke
codex from, walked upward/downward through nested `.codex/config.toml`s"; an open feature request
([#18334](https://github.com/openai/codex/issues/18334), "Make the location of project-scoped
`.codex` directory customizable") confirms the directory name/location isn't currently configurable.

| Path (relative to repo root) | Purpose | Kind | Risk |
|---|---|---|---|
| `.codex/config.toml` | Project-scoped config overrides (loaded only when trusted) | Config | **Keep** |
| `.codex/hooks.json` | Project-scoped hooks | Config | **Keep** |
| `.codex/rules/*.rules` | Project-scoped execpolicy rules | Rules | **Review** |
| `AGENTS.md` (repo root, **not** inside `.codex/`) | Team instructions | — | **out of scope** — this is a normal tracked source file (like a README), not agent-managed leftover state; aikill should not treat it as a target |

**Docs are silent on any project-local cache, log, or session directory** — every source describes
sessions, the debug log, and the SQLite index as living exclusively under the global `CODEX_HOME`
(tagged internally with the originating `cwd`/git info — see §3), not per-project. I found no
evidence of a `.codex/sessions/`, `.codex/log/`, or `.codex/cache/` anywhere in docs, source
references, or issues. So for aikill's scanner: project-local Codex footprint is small and
config/rules-only (`Keep`/`Review`, not `Safe`) — the actual reclaimable disk space is concentrated
in the global tree, unlike agents that keep a full mirror per project.

## 3. Orphan-detection signal

Two independent, complementary signals — both point at the global tree, since (per §2) there's no
project-local session/cache data to check for orphaning directly.

### Signal A — the `[projects]` trust table in `~/.codex/config.toml`

Each trusted (or previously-trusted) project appears as a `[projects."<absolute-path>"]` table keyed
by its absolute path at time of trust. aikill can parse `~/.codex/config.toml`, enumerate these keys,
and check `Path::exists()` (and optionally whether `<path>/.git` exists) to report "N trusted
projects, M of which no longer exist on disk." This is small (a few bytes per entry, not a disk-space
target itself) but it is a clean, structured, official signal — no path-guessing required — for
surfacing stale trust entries and as a worklist of candidate project roots whose `.codex/` dirs (if
still present at that path) should be checked.

Caveat: this table only reflects the *outcome* of `codex-rs`'s own trust bookkeeping, not something
I could verify field-for-field against a live install (no local Codex available). The `trust_level =
"trusted"` shape is corroborated across the docs site and issue #15433's discussion of the same
structure, which is enough to treat it as reliable, but the exact TOML shape should be spot-checked
against an actual `~/.codex/config.toml` if one becomes available before implementing the parser.

### Signal B — `cwd`/git metadata recorded inside each session rollout file

Per a source-derived analysis of the `codex-rs` rollout/state crates (via DeepWiki's code-linked
summary of `openai/codex`, not a page I could fetch source text from directly — see caveat below),
every rollout file begins with a `SessionMeta` line that records, among other fields, `cwd` (the
working directory Codex was run from), and separately captures `git_sha`, `git_branch`, and
`git_origin_url` when the session started inside a git repo. These are extracted into the
`state_*.sqlite` index for search, but they originate in the `.jsonl` itself, so they're readable
without a working SQLite index — just read the first line of each `rollout-*.jsonl` file (cheap, no
need to parse the full transcript) and test whether `cwd` still exists, or whether `<cwd>/.git`
resolves.

This is the finer-grained signal: it works per-session (not just per-trusted-project) and survives
even if the user never ran `codex` again to update/remove the stale `[projects]` entry, or if the
project was never explicitly "trusted" via that table at all (e.g. `codex exec` in CI).

**Caveat on Signal B:** I could not get a raw, verbatim source-code quote of the `SessionMeta` struct
— GitHub's raw file fetch for `codex-rs/core/src/config/mod.rs` didn't surface it (may live in a
different module, e.g. under `codex-rs/core/src/rollout/` or the `state` crate, which I wasn't able
to fetch directly), so field names (`cwd`, `git_sha`, `git_branch`, `git_origin_url`) are attested via
a secondary, code-derived source (DeepWiki's `openai/codex` wiki, which is generated from the actual
repo but is not itself an OpenAI-published doc) rather than a direct source read. It is corroborated
by GitHub issue [#22075](https://github.com/openai/codex/issues/22075) ("Codex Desktop project rename
updates label but leaves workspace root and cwd metadata stale"), whose title independently confirms
Codex persists a "workspace root and cwd" per session that can go stale. Recommend a quick spot-check
against a real `rollout-*.jsonl` file's first line before wiring this into the scanner.

### Recommendation for aikill

Use both: Signal A (global config table) for a cheap, structured "orphaned trust entries" summary
useful for the `[O]` orphans bulk action described in `design/README.md`'s Path-tree view; Signal B
(per-rollout `cwd`) to flag individual `Review`-risk session files as orphaned when their originating
project directory is gone — orphaned status is additive to the `Safe`/`Review`/`Keep` risk (an
orphaned session is still `Review`, just also flagged orphaned in its `note`), consistent with how
ticket 14 frames the question.

## 4. Summary path table

| OS | Purpose | Path | Kind | Risk |
|---|---|---|---|---|
| macOS/Linux | Root of all state | `~/.codex/` (`$CODEX_HOME`) | — | — |
| Windows | Root of all state | `%USERPROFILE%\.codex\` (`$CODEX_HOME`) | — | — |
| all | User config | `$CODEX_HOME/config.toml` | Config | **Keep** |
| all | Credentials | `$CODEX_HOME/auth.json` | Config | **Keep** (sensitive) |
| all | Named profiles | `$CODEX_HOME/<profile>.config.toml` | Config | **Keep** |
| all | Global instructions | `$CODEX_HOME/AGENTS.md`, `AGENTS.override.md` | Config | **Keep** |
| all | Global hooks | `$CODEX_HOME/hooks.json` | Config | **Keep** |
| all | Approval rules | `$CODEX_HOME/rules/*.rules` | Rules | **Review** |
| all | Command-only history | `$CODEX_HOME/history.jsonl` | Sessions | **Review** |
| all | Full transcripts | `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-*.jsonl[.zst]` | Sessions | **Review** |
| all | Debug logs | `$CODEX_HOME/log/codex-tui.log` or `$CODEX_HOME/logs/codex-tui-<ts>.log` | Logs | **Safe** (docs say explicitly deletable) |
| all | Derived search index | `$CODEX_HOME/state_5.sqlite`, `logs_2.sqlite` (or under `$CODEX_SQLITE_HOME` if set) | Cache | **Safe** (rebuilt from rollouts) |
| Unix only | System config | `/etc/codex/config.toml` | Config | **Keep** (not per-user; likely out of scanner scope) |
| all | Project config override | `<repo>/.codex/config.toml` | Config | **Keep** |
| all | Project hooks | `<repo>/.codex/hooks.json` | Config | **Keep** |
| all | Project approval rules | `<repo>/.codex/rules/*.rules` | Rules | **Review** |
| all | Project instructions (not agent-managed) | `<repo>/AGENTS.md` | — | out of scope (tracked source file) |

## Sources

- https://github.com/openai/codex (repo)
- https://github.com/openai/codex/blob/main/codex-rs/core/src/config/mod.rs (primary source — `codex_home`/`log_dir` fields and doc comments)
- https://github.com/openai/codex/blob/main/docs/config.md (stub, redirects readers to the docs site)
- https://learn.chatgpt.com/docs/config-file/config-basic (official docs; `developers.openai.com/codex/config-basic` 308s here)
- https://learn.chatgpt.com/docs/config-file/config-advanced (official docs; `developers.openai.com/codex/config-advanced` 308s here)
- https://developers.openai.com/codex/auth (auth.json format)
- https://developers.openai.com/codex/guides/agents-md (AGENTS.md / AGENTS.override.md loading order)
- https://mintlify.wiki/openai/codex/advanced/tracing (third-party mirror of the tracing/logging doc — cross-checked, not sole source, for the `logs/codex-tui-<timestamp>.log` path and "safely deleted" language)
- https://deepwiki.com/openai/codex/3.5.2-rollout-persistence-and-replay (code-derived wiki, secondary source — used only for the `SessionMeta`/`cwd`/git-metadata claim in §3, flagged as needing spot-check)
- GitHub issues (openai/codex): #1980, #4407 (XDG non-compliance), #9932 (`~/.codex` treated as project config), #15433 (project trust table location), #18334 (project `.codex` dir not customizable), #16452 (`rules/` directory structure), #21660 (rollout file permissions), #21750, #23787 (`state_5.sqlite` corruption/recovery), #22075 (stale cwd/workspace metadata), #23722 (`codex-tui.log` unbounded growth), #24948 (session `.jsonl` bloat)
- https://inventivehq.com/knowledge-base/openai/where-configuration-files-are-stored (third-party knowledge base — used only to cross-check the Windows `%USERPROFILE%\.codex` path, not as a primary claim source)

## Open questions / where docs are silent

- No official doc states a canonical retention/archival policy for `sessions/` (when, if ever, cold
  rollouts get `.zst`-compressed automatically vs. requiring a manual `codex` housekeeping command) —
  the `.zst` detail comes from the secondary DeepWiki source, not confirmed in official docs.
  Verify with a local install before hard-coding compression-suffix handling.
- Exact byte-for-byte TOML shape of `[projects."<path>"]` (e.g. are there additional fields beyond
  `trust_level`, like a last-used timestamp?) wasn't confirmed against a live config file.
- Whether `state_*.sqlite`/`logs_*.sqlite` version-number suffixes are migration counters that change
  across Codex versions (several issues reference schema-mismatch crashes across upgrades) — if so,
  aikill should match on a glob (`*.sqlite`) rather than the literal `state_5.sqlite` name.

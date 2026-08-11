# opencode (sst/opencode → anomalyco/opencode) — on-disk paths (config, cache, logs, sessions)

Research for `.scratch/aikill/issues/19-agent-path-opencode.md`. opencode was **not installed** in the
research sandbox (`which opencode` → not found, no `~/.config/opencode` / `~/.local/share/opencode`),
so this is doc/source-derived, not directly observed. Primary sources: the `sst/opencode` GitHub repo
(source, at both the `dev` branch and the currently-published release tag), the official docs at
`opencode.ai/docs`, and `npmjs.com/package/opencode-ai` for the actual shipped version. Where a claim
comes from a secondary source (mirrors, third-party blogs), that is flagged.

**Repo-identity note:** `github.com/sst/opencode` now 301-redirects to `github.com/anomalyco/opencode`
(a GitHub org transfer, issue numbers/history preserved). Same project, new org. Cited below as
`anomalyco/opencode`; the ticket's `sst/opencode` and this are the same codebase.

**Version note:** the repo's default branch (`dev`) contains in-progress work, but a direct diff of the
path-resolution files (`packages/core/src/global.ts`, `packages/opencode/src/storage/storage.ts`,
`packages/opencode/src/project/project.ts`) between `dev` and the tag matching the latest published
npm release (`opencode-ai@1.18.16`, published 2026-08-10) showed **no differences** for anything in
this report — the SQLite-backed project/session store described below is already shipped, not
speculative. Findings are cited against the `v1.18.16` tag where a tag reference is given.

## 1. Global (per-user) state — XDG-based, via the `xdg-basedir` npm package

All global state is rooted under **four separate XDG directories**, computed once at process start in
`packages/core/src/global.ts` and exported as `Global.Path`:

```ts
// packages/core/src/global.ts (identical on `dev` and tag v1.18.16)
const data   = path.join(xdgData!,   "opencode")   // $XDG_DATA_HOME/opencode
const cache  = path.join(xdgCache!,  "opencode")   // $XDG_CACHE_HOME/opencode
const config = path.join(xdgConfig!, "opencode")   // $XDG_CONFIG_HOME/opencode
const state  = path.join(xdgState!,  "opencode")   // $XDG_STATE_HOME/opencode
const tmp    = path.join(os.tmpdir(), "opencode")
// bin  = cache/bin ($XDG_CACHE_HOME/opencode/bin)
// log  = data/log  ($XDG_DATA_HOME/opencode/log)
// repos= data/repos($XDG_DATA_HOME/opencode/repos)
```

Confirmed directly: https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/global.ts

`xdg-basedir` (sindresorhus) resolves each of `xdgData`/`xdgCache`/`xdgConfig`/`xdgState` as
`env.XDG_*_HOME || path.join(os.homedir(), <posix-default>)` — **unconditionally**, with no
platform branch for Windows:

```js
// sindresorhus/xdg-basedir index.js
export const xdgData   = env.XDG_DATA_HOME   || path.join(homeDirectory, '.local', 'share')
export const xdgConfig = env.XDG_CONFIG_HOME || path.join(homeDirectory, '.config')
export const xdgState  = env.XDG_STATE_HOME  || path.join(homeDirectory, '.local', 'state')
export const xdgCache  = env.XDG_CACHE_HOME  || path.join(homeDirectory, '.cache')
```

### Default paths per OS

| OS | Config | Data | Cache | State |
|---|---|---|---|---|
| macOS | `~/.config/opencode` | `~/.local/share/opencode` | `~/.cache/opencode` | `~/.local/state/opencode` |
| Linux | `~/.config/opencode` | `~/.local/share/opencode` | `~/.cache/opencode` | `~/.local/state/opencode` |
| Windows | `%USERPROFILE%\.config\opencode` | `%USERPROFILE%\.local\share\opencode` | `%USERPROFILE%\.cache\opencode` | `%USERPROFILE%\.local\state\opencode` |

**Windows is not native-Windows-conventions (`%APPDATA%`/`%LOCALAPPDATA%`) — it's the same POSIX
dotfile layout as macOS/Linux, just rooted at `os.homedir()` (`C:\Users\<user>`).** This is
source-confirmed (no Windows branch in `xdg-basedir`, and opencode never overrides it) and independently
corroborated by an open, maintainer-labeled `bug`+`windows` GitHub issue,
[#8235](https://github.com/anomalyco/opencode/issues/8235) ("Config and Data directories follow the
Linux XDG standard even on windows"), open as of this research with no fix landed. So for aikill's
Windows scanner: use the dotfile paths above, **not** `%APPDATA%\opencode`.

Env var overrides: `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME` all work as
expected (standard XDG). Additionally opencode-specific: `OPENCODE_CONFIG_DIR` (overrides just the
config directory search — see §2) and `OPENCODE_CONFIG`/`OPENCODE_CONFIG_CONTENT` (override the config
*file*, not the directory). Confirmed in official docs: https://opencode.ai/docs/config/

**Docs vs. source discrepancy, explicitly flagged:** the official Troubleshooting page
(https://opencode.ai/docs/troubleshooting/) describes an older data-directory layout —
`~/.local/share/opencode/project/<slug>/storage/` for git repos and `.../project/global/storage/` for
non-git — that **does not match current source** (no `project/` subdirectory is created by
`packages/core/src/global.ts`, and structured project/session data now lives in a SQLite database, not
per-project directories — see §3). This is independently confirmed by a still-open docs bug the project
itself filed: [#11560](https://github.com/anomalyco/opencode/issues/11560) "docs Data directory
documentation is outdated - project/ directory doesn't exist". Treat the source-derived layout below as
authoritative; the docs page is known-stale on this one point.

### Contents of `$XDG_DATA_HOME/opencode` (data root)

| Path (relative to data root) | Purpose | Kind | Risk |
|---|---|---|---|
| `auth.json` | Provider credentials — API keys / OAuth tokens. Docs explicitly instruct users to hand-edit this file (`cat > ~/.local/share/opencode/auth.json`) | Config | **Keep** (sensitive) |
| `mcp-auth.json` | MCP server auth tokens | Config | **Keep** (sensitive) |
| `opencode.db` (or `opencode-<channel>.db` for non-`latest`/`beta`/`prod` install channels, e.g. a `dev`/nightly build) `+ -wal` / `-shm` sidecars (WAL journal mode) | **SQLite database** — the structured source of truth for `project`, `session`, `workspace`, and message/event tables (Drizzle ORM, `packages/core/src/database/`). This is the current (already-shipped) architecture, not a future rewrite. | Sessions | **Review** — this is source-of-truth session/project history, not a rebuildable index; deleting it loses all session history and the project registry (see §3) |
| `storage/` (JSON blob store, `packages/opencode/src/storage/storage.ts`) | Auxiliary per-key JSON blobs: `session_diff/<sessionID>.json` (file-diff snapshots for `session revert`), plus legacy pre-SQLite session/message JSON files for installs that pre-date the DB migration (auto-migrated in place, marker at `storage/migration`) | Sessions | **Review** |
| `log/` — files named `<timestamp>.log` (e.g. `2026-08-10T123456.log`), auto-rotated, **most recent 10 kept** per docs | Debug/trace logs | Logs | **Safe** — bounded, auto-rotated, and official docs recommend deleting the parent `~/.cache/opencode` (see below) for troubleshooting; `log/direct/<ts>-<pid>.jsonl` + `log/direct/latest.json` (from `opencode run --trace`) follow the same pattern |
| `repos/<host>/<owner>/<repo>[@ref]` | Cached clones of remote repos referenced via `@github.com/owner/repo`-style references | Cache | **Safe** (regenerable, re-cloned on demand) — mis-placed under `data` rather than `cache` per XDG spec, a known issue (see below), but functionally a cache |

Confirmed: https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/database/sqlite.node.ts
(DB path/channel logic), https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/storage/storage.ts,
https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/auth/index.ts (`auth.json`),
https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/mcp/auth.ts (`mcp-auth.json`),
https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/util/repository.ts (`repos/`).

### Contents of `$XDG_CONFIG_HOME/opencode` (config root)

| Path | Purpose | Kind | Risk |
|---|---|---|---|
| `opencode.json` / `opencode.jsonc` | Global user config (providers, models, MCP servers, etc.) | Config | **Keep** |
| `tui.json` | Terminal-UI settings | Config | **Keep** |
| `agents/`, `commands/`, `modes/`, `plugins/`, `skills/`, `tools/`, `themes/` (plural directory names) | Global custom agents/commands/modes/plugins/skills/tools/themes | Config | **Keep** (user-authored) |
| `AGENTS.md` | Global instructions, concatenated with project-level `AGENTS.md` | Config | **Keep** |

Confirmed via official docs: https://opencode.ai/docs/config/

### Contents of `$XDG_CACHE_HOME/opencode` (cache root)

| Path | Purpose | Kind | Risk |
|---|---|---|---|
| `bin/` | Downloaded auxiliary binaries — bundled `rg` (ripgrep), extracted LSP servers (e.g. `clangd`) | Cache | **Safe** — official Troubleshooting docs literally say `rm -rf ~/.cache/opencode` to fix provider/package issues |

Confirmed: https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/ripgrep/binary.ts,
https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/lsp/server.ts, and
official docs Troubleshooting page (`rm -rf ~/.cache/opencode`).

### Contents of `$XDG_STATE_HOME/opencode` (state root)

| Path | Purpose | Kind | Risk |
|---|---|---|---|
| `plugin-meta.json` | Plugin metadata cache | Cache | **Safe** |
| `model.json` | Last-used-model preference | Cache | **Safe** (trivial preference, regenerated) |
| lock files (via internal `Flock` util) | Process-coordination locks | — | **Safe** (ephemeral) |
| daemon state (`packages/cli/src/services/daemon.ts`) | Background-daemon bookkeeping | — | **Safe** |

**Known XDG-spec mismatch, doc-worthy but not fixable by aikill:** logs, session data, and history are
placed under `XDG_DATA_HOME` rather than `XDG_STATE_HOME`, which is where the spec says persistent
state/logs belong. Reported and closed **"not planned"** by maintainers:
[#18633](https://github.com/anomalyco/opencode/issues/18633) "Opencode does not follow XDG Base
Directory Specification (state files)". Practical upshot for aikill: don't expect `state/` to hold the
big, reclaimable stuff — that's almost entirely in `data/`.

### `opencode uninstall` — an official manifest of what opencode itself considers removable

opencode ships its own uninstaller (`packages/opencode/src/cli/cmd/uninstall.ts`) that is a strong,
maintainer-authored signal for Safe/Review/Keep classification:

```ts
const directories = [
  { path: Global.Path.data,   label: "Data",   keep: args.keepData   },  // --keep-data flag: "keep session data and snapshots"
  { path: Global.Path.cache,  label: "Cache",  keep: false           },  // always removed
  { path: Global.Path.config, label: "Config", keep: args.keepConfig },  // --keep-config flag
  { path: Global.Path.state,  label: "State",  keep: false           },  // always removed
]
```
(https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/cli/cmd/uninstall.ts)

This independently corroborates the table above: Cache and State are unconditionally safe to wipe even
in the maintainers' own eyes; Data is user-protectable specifically because it's session history
("keep session data and snapshots"); Config is user-protectable because it's live configuration.

**Binary/install location (out of scope for a leftover scanner, included for completeness):** the curl
installer places the actual running binary at `~/.opencode/bin/opencode` (note: **not** XDG — a
separate, older, non-XDG dotfile directory, distinct from `$XDG_CACHE_HOME/opencode/bin`). This is a
live, in-use binary and its PATH shim in the shell rc file, not a leftover — aikill should not target it
except perhaps to flag "opencode appears uninstalled but `~/.opencode/bin` still exists" if the tool
event supports full-uninstall detection. Confirmed via `uninstall.ts`'s `getShellConfigFile`/
`cleanShellConfig` functions, which specifically look for `.opencode/bin` PATH entries.

## 2. Project-local state

Project config is discovered by walking from the current directory up to the nearest `.git` directory,
per official docs: "it first looks for a config file in the current directory, then traverses up to the
nearest Git directory" (https://opencode.ai/docs/config/).

| Path (relative to repo root) | Purpose | Kind | Risk |
|---|---|---|---|
| `opencode.json` / `opencode.jsonc` | Project-scoped config, merged with global config | Config | **Keep** |
| `.opencode/agents/`, `.opencode/commands/`, `.opencode/modes/`, `.opencode/plugins/`, `.opencode/skills/`, `.opencode/tools/`, `.opencode/themes/` | Project-scoped customization, same shape as the global config dir | Config | **Keep** (typically team-shared/committed, like `.claude/` or `.codex/`) |
| `AGENTS.md` (repo root) | Project instructions | — | **out of scope** — a normal tracked source file, not agent-managed leftover state, same reasoning as the Codex ticket's treatment of `AGENTS.md` |

`OPENCODE_CONFIG_DIR` env var can redirect where opencode looks for `agents`/`commands`/`modes`/
`plugins` instead of `.opencode/`, per docs.

**No project-local cache, log, or session directory exists.** All session/message/project data — even
data *about* a specific project's git worktree — lives in the global SQLite DB (§1, §3), keyed by a
git-derived project ID, not stored inside the repo itself. This mirrors the Codex ticket's finding for
`~/.codex`: the reclaimable disk space is concentrated in the global tree, and a project's on-disk
footprint (`opencode.json` + `.opencode/`) is small and Keep-only, not a scanner target for space
reclamation.

## 3. Orphan-detection signal

This is opencode's most distinctive design point relative to the other agents researched so far: **the
project identifier is not the absolute path** — it's derived from the repo's own git history — so
aikill cannot infer orphan status by pattern-matching a directory name against a live path the way it
can for e.g. Claude Code's `~/.claude/projects/<slugified-path>/`.

From `packages/opencode/src/storage/storage.ts`'s migration code (the same logic that seeded the
current SQLite `project` table from the old per-directory layout), the project ID is:

```ts
const result = yield* git.run(["rev-list", "--max-parents=0", "--all"], { cwd: worktree })
const [id] = result.text().split("\n").filter(Boolean).map((x) => x.trim()).toSorted()
projectID = id  // the (sorted-first) root commit hash of the repo
```

i.e. the **root commit SHA** of the repository (stable across renames/moves/re-clones of the same repo,
unlike a path-based ID). Each project row then separately stores a `worktree` column — the absolute
path opencode last saw that project at (`packages/opencode/src/project/project.ts`, `ProjectTable`,
confirmed identical at `dev` and `v1.18.16`).

**Recommended signal for aikill:** open `$XDG_DATA_HOME/opencode/opencode.db` **read-only** (do not
write — it's a live WAL-mode SQLite DB opencode may have open) and query the `project` table's `id` /
`worktree` columns, then `Path::exists()` each `worktree`. This is a single, structured, cheap query —
no path-guessing, no globbing session files. A `sandboxes` array column additionally tracks secondary
checkout paths (e.g. git worktrees) associated with the same project ID — check those too for a more
complete "how much of this project's footprint is orphaned" answer.

Session rows (`session` table) carry their own `project_id` foreign key and (per a 2026-04-28 migration,
`add_session_path.ts`) a `path`/`directory` column of their own — so individual sessions can in
principle be flagged orphaned even if only some of a project's sandboxes vanished, mirroring the
Codex ticket's Signal-B (`cwd`)/Signal-A (project-trust-table) split. I did not fetch the full
`session` table schema (would require pulling `packages/core/src/session/sql.ts` and the migration
chain in `packages/core/src/database/migration/`), so treat "per-session path" as directionally
correct but not verified column-for-column — flagged as an open question below.

**Caveat on this whole section:** verified against source only (schema files, migration file names,
the `storage.ts` migration logic), not against a live install — I could not open a real `opencode.db`
and inspect it with `sqlite3` since opencode isn't installed in this sandbox. The table/column names
above (`project`, `worktree`, `sandboxes`, `session.project_id`) are read directly from
`packages/opencode/src/project/project.ts` (`ProjectTable`, `.worktree`, `.sandboxes`,
`SessionTable.project_id`), which is as close to primary-source-certain as static reading gets, but a
spot-check against a real DB (`sqlite3 ~/.local/share/opencode/opencode.db ".schema project"`) is
recommended before wiring a parser.

## 4. Summary path table

| OS | Purpose | Path | Kind | Risk |
|---|---|---|---|---|
| macOS/Linux | Config root | `~/.config/opencode/` (`$XDG_CONFIG_HOME/opencode`) | — | — |
| Windows | Config root | `%USERPROFILE%\.config\opencode\` (non-native; open bug, not `%APPDATA%`) | — | — |
| all | Data root | `~/.local/share/opencode/` (`%USERPROFILE%\.local\share\opencode` on Windows) | — | — |
| all | Cache root | `~/.cache/opencode/` (`%USERPROFILE%\.cache\opencode` on Windows) | — | — |
| all | State root | `~/.local/state/opencode/` (`%USERPROFILE%\.local\state\opencode` on Windows) | — | — |
| all | Global config | `$XDG_CONFIG_HOME/opencode/opencode.json[c]`, `tui.json` | Config | **Keep** |
| all | Global customization | `$XDG_CONFIG_HOME/opencode/{agents,commands,modes,plugins,skills,tools,themes}/` | Config | **Keep** |
| all | Global instructions | `$XDG_CONFIG_HOME/opencode/AGENTS.md` | Config | **Keep** |
| all | Credentials | `$XDG_DATA_HOME/opencode/auth.json`, `mcp-auth.json` | Config | **Keep** (sensitive) |
| all | Session/project database | `$XDG_DATA_HOME/opencode/opencode.db` (+`-wal`/`-shm`) or `opencode-<channel>.db` | Sessions | **Review** (source of truth, not a cache) |
| all | Auxiliary session data | `$XDG_DATA_HOME/opencode/storage/` (diffs, legacy pre-DB JSON) | Sessions | **Review** |
| all | Logs | `$XDG_DATA_HOME/opencode/log/*.log` (+ `log/direct/*.jsonl`) | Logs | **Safe** (auto-rotated, keeps 10, docs endorse deleting) |
| all | Cached remote-repo clones | `$XDG_DATA_HOME/opencode/repos/<host>/<owner>/<repo>` | Cache | **Safe** |
| all | Downloaded binaries | `$XDG_CACHE_HOME/opencode/bin/` (ripgrep, LSP servers) | Cache | **Safe** (docs: `rm -rf ~/.cache/opencode`) |
| all | Plugin/model preference cache | `$XDG_STATE_HOME/opencode/{plugin-meta,model}.json`, locks | Cache | **Safe** |
| all | Temp scratch | `<os tmpdir>/opencode/` | — | **Safe** / likely out of scope (OS-managed tmp) |
| curl-install only | Binary + shim | `~/.opencode/bin/opencode` (non-XDG legacy path) | — | **out of scope** — live binary, not a leftover |
| all | Project config | `<repo>/opencode.json[c]` | Config | **Keep** |
| all | Project customization | `<repo>/.opencode/{agents,commands,modes,plugins,skills,tools,themes}/` | Config | **Keep** |
| all | Project instructions (not agent-managed) | `<repo>/AGENTS.md` | — | out of scope (tracked source file) |

## Sources

- https://github.com/anomalyco/opencode (repo; `github.com/sst/opencode` 301-redirects here)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/global.ts (primary — `Global.Path` definitions)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/storage/storage.ts (JSON blob store, migration history, `storage/` layout)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/project/project.ts (`ProjectTable`, `worktree`, `sandboxes`)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/database/sqlite.node.ts and `.../database/path.ts` (`opencode.db` path/channel logic)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/cli/cmd/uninstall.ts (official Data/Cache/Config/State removal manifest)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/auth/index.ts, `.../mcp/auth.ts` (`auth.json`, `mcp-auth.json`)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/core/src/util/repository.ts (`repos/` cache)
- https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/installation/index.ts (install methods: curl/npm/yarn/pnpm/bun/brew/scoop/choco)
- https://opencode.ai/docs/config/ (official docs — config paths, env vars, `.opencode/` subdirectories)
- https://opencode.ai/docs/troubleshooting/ (official docs — data dir layout **[partially stale, see §1]**, log retention/naming, `rm -rf ~/.cache/opencode` guidance)
- https://github.com/sindresorhus/xdg-basedir (the exact npm package opencode uses for XDG resolution; source shows no Windows-native branch)
- https://registry.npmjs.org/opencode-ai (confirms `v1.18.16` as latest published release as of this research, used to pick the tag diffed against `dev`)
- GitHub issues (anomalyco/opencode): [#8235](https://github.com/anomalyco/opencode/issues/8235) (Windows not using native conventions, open/unfixed), [#18633](https://github.com/anomalyco/opencode/issues/18633) (state files under `XDG_DATA_HOME` instead of `XDG_STATE_HOME`, closed not-planned), [#11560](https://github.com/anomalyco/opencode/issues/11560) (docs data-directory page confirmed stale by the project itself), [#5176](https://github.com/anomalyco/opencode/issues/5176) / [#3097](https://github.com/anomalyco/opencode/issues/3097) (curl-installer non-XDG `~/.opencode/bin` binary path), [#6669](https://github.com/anomalyco/opencode/issues/6669) (docs previously missed documenting XDG support), [#3191](https://github.com/anomalyco/opencode/issues/3191) (global config folder pollution)

## Open questions / where docs are silent

- The `session` table's exact schema (whether it carries its own per-session `path`/`directory` column
  independent of the parent `project.worktree`, as a 2026-04-28 migration filename
  `add_session_path.ts` suggests) was not verified column-by-column — I read the migration's *filename*
  and `project.ts`'s use of `SessionTable.project_id`/`.directory`, not the full CREATE TABLE. Worth a
  live spot-check (`sqlite3 opencode.db ".schema session"`) before an aikill implementation depends on
  per-session (rather than per-project) orphan granularity.
- No official doc states a retention/eviction policy for `$XDG_DATA_HOME/opencode/repos/` (cached
  remote-repo clones) — unlike `log/`, which docs confirm keeps only the most recent 10 files, `repos/`
  appeared unbounded in the source I read. Worth flagging as a likely bloat source (same shape as the
  Codex ticket's session-file bloat reports) but unconfirmed without a live install.
  install to grow it enough to observe.
- Whether the `opencode-<channel>.db` naming (for non-`latest`/`beta`/`prod` channels) actually
  accumulates multiple `.db` files per user over time (e.g. someone who tried a `dev`/nightly build
  once) is source-confirmed as *possible* but I found no issue or doc discussing it as an observed
  problem — flagging as a plausible but unconfirmed edge case for aikill's scanner to glob
  (`opencode*.db*`) rather than hard-code a single filename.
- `OPENCODE_DB` (env var that can relocate the DB file entirely) is real (present in source) but
  appears undocumented on the public docs site — treat as an internal/debug flag, not a stable
  user-facing override, until confirmed otherwise.

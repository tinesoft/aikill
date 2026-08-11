# Kilo Code — on-disk paths

Status note (relevant context, not a path): Kilo underwent a **ground-up rebuild in April 2026**
("The New Kilo Code for VS Code Is Now Generally Available"). Before that, the VS Code extension
was a classic Cline/Roo Code-style fork storing everything in VS Code's `globalStorageUri` folder.
After it, the extension, the CLI, and Cloud Agents all share one core (`packages/opencode/` in the
monorepo, itself a fork of OpenCode) and one on-disk layout rooted in XDG base directories. **Both
layouts matter to aikill**: any user who installed Kilo before April 2026 and later updated will have
both an old `globalStorage/kilocode.kilo-code/` tree *and* a new `~/.local/share/kilo/` tree, and the
migration path that copies old data into the new system does not appear to delete the old data
afterward (see "Legacy-to-current migration" below) — that's a prime orphaned-leftover target.

Primary sources used (no blog posts, unless explicitly marked "secondary"):

- `Kilo-Org/kilocode` GitHub repo source, read directly via `gh api` (not just search summaries):
  - `packages/core/src/global.ts` — the actual `Global.Path` resolver (data/cache/config/state/tmp/bin/log/repos)
  - `packages/opencode/src/config/paths.ts` and `packages/opencode/src/config/config.ts` — project/global
    config file discovery order
  - `packages/kilo-vscode/src/legacy-migration/migration-service.ts` and `.../task-store.ts` — what the
    old VS Code extension stored and how it's read during migration
  - `packages/kilo-vscode/src/services/cli-backend/server-manager.ts` (existence confirmed) — the new
    extension spawns/connects to a `kilo serve` process rather than storing its own data
- `kilocode-legacy` GitHub repo, `docs/legacy-ides/getting-started/file-locations.md` — the official
  reference for the **pre-rebuild** VS Code extension and JetBrains plugin paths
- `kilo.ai/docs` (rebranded from `kilocode.ai` in 2026): `code-with-ai/platforms/vscode`,
  `code-with-ai/platforms/vscode/whats-new`, `code-with-ai/platforms/cli`,
  `code-with-ai/features/checkpoints`, `contributing/architecture/cli-runtime`, `customize/custom-rules`,
  `customize/custom-modes`
- Secondary/lower-confidence: `agent-safehouse.dev`'s Kilo Code sandbox/dynamic-analysis report — a
  third-party tool, used only for a handful of paths not found in the above and flagged explicitly
  where used.

## Two eras of storage

### Era 1 — Legacy VS Code extension (pre-April-2026, extension id `kilocode.kilo-code`)

Classic `globalStorageUri`-rooted layout, confirmed both by `kilocode-legacy`'s docs and by the current
repo's migration code that still reads it:

| OS | Global storage root |
|---|---|
| macOS | `~/Library/Application Support/Code/User/globalStorage/kilocode.kilo-code/` |
| Linux | `~/.config/Code/User/globalStorage/kilocode.kilo-code/` |
| Windows | `%APPDATA%\Code\User\globalStorage\kilocode.kilo-code\` |

(VS Code variants — Insiders, VSCodium, remote/SSH/WSL/Dev Container hosts — use their own
user-data-dir equivalent; overridable via the `kilo-code.customStoragePath` setting.)

Confirmed contents, from `packages/kilo-vscode/src/legacy-migration/task-store.ts` and
`migration-service.ts`:

- `tasks/<taskId>/api_conversation_history.json` + `tasks/<taskId>/ui_messages.json` — one directory
  per chat/agent task, same two-file shape Cline and Roo Code use.
- `context.globalState` key `taskHistory` — an array of `LegacyHistoryItem` (id, task title, timestamp,
  **`workspace`** field) acting as the index over `tasks/`. This is *not* a plain file: VS Code's
  `ExtensionContext.globalState` persists into a shared, cross-extension `state.vscdb` SQLite database
  in the user-data dir, not inside the extension's own `globalStorage/kilocode.kilo-code/` folder — so
  aikill cannot cleanly delete just Kilo's entries from it (same caveat as other VS Code-extension
  tickets for Continue/Cursor/Copilot).
- VS Code `SecretStorage` (OS keychain, not a plaintext file) holding two keys:
  `roo_cline_config_api_config` (provider/API-key profiles — note the literal `roo_cline_` prefix,
  direct evidence of the Cline→Roo Code→Kilo Code fork lineage persisting at the code level) and
  `openai-codex-oauth-credentials`.
- `context.globalState` `kilo.legacyMigrationStatus` — `"completed" | "completed_with_errors" | "skipped"`,
  the flag that gates whether the migration wizard offers to run again.

Per `kilocode-legacy`'s file-locations doc, the JetBrains plugin used its own, differently-rooted
layout instead of the IDE's native plugin-data dir:

- `~/.kilocode/globalStorage/` — shared extension state and task data
- `~/.kilocode/workspaceStorage/` — per-workspace extension state
- `~/.kilocode/secrets.json` — stored provider credentials (plaintext, unlike VS Code's keychain-backed
  `SecretStorage`)
- `kilocode-extension-storage.xml` (inside JetBrains' own IDE config dir) — plugin settings
- `~/.kilocode-shell-integrations/` — generated shell-integration scripts

Legacy project-local paths (same doc), largely superseded but still read for backward compatibility
(see Era 2 below):

- `.kilocode/rules/`, `.kilocode/rules-<mode>/` — project and mode-specific rules
- `.kilocode/workflows/` — workflows/slash commands
- `.kilocode/mcp.json` — project MCP config
- `.kilocode/skills/` — project skills
- `.kilocodemodes` — custom mode definitions (root-level dotfile)
- `.kilocodeignore` — indexing/context exclusions (root-level dotfile)
- Even-older single-file form: `.kilocoderules`, `.kilocoderules-<mode>` (mentioned as legacy by
  third-party guides; not itself in the primary doc but consistent with it)

### Era 2 — Current, post-April-2026 unified core (VS Code extension, CLI, Cloud Agents)

The April 2026 rebuild put VS Code, the CLI (`@kilocode/cli`, a fork of OpenCode), and Cloud Agents on
one shared engine (`packages/opencode/`). The VS Code extension now spawns/connects to a local
`kilo serve` process (`packages/kilo-vscode/src/services/cli-backend/server-manager.ts`) instead of
keeping its own store — **all persistent state now lives in the CLI's storage root, not in VS Code's
`globalStorageUri` at all.**

That root is computed in `packages/core/src/global.ts` via the `xdg-basedir` npm package, app name
`"kilo"`. Critically, `xdg-basedir` (confirmed by reading its source directly) has **no OS branching
whatsoever** — it's pure `XDG_*_HOME` env var lookup with POSIX fallback defaults, applied identically
on macOS, Linux, *and* Windows (`os.homedir()` still resolves correctly on Windows, so the paths are
real, just non-native-looking — this exact behavior is filed as a known issue upstream in OpenCode,
`anomalyco/opencode#8235`, "Config and Data directories follow the Linux XDG standard even on windows"):

| Purpose | Path (all three OSes, absent `XDG_*` overrides) |
|---|---|
| Data root | `~/.local/share/kilo` |
| Cache | `~/.cache/kilo` |
| Config | `~/.config/kilo` |
| State | `~/.local/state/kilo` |
| Tmp | `<os.tmpdir()>/kilo` |

Derived subpaths, all under the data root unless noted:

| Subpath | Purpose |
|---|---|
| `~/.local/share/kilo/auth.json` | provider credentials (API keys, OAuth tokens) — **plaintext JSON**, `chmod 0600` |
| `~/.local/share/kilo/kilo.db` | primary SQLite store (sessions, structured records); overridable via `KILO_DB` |
| `~/.local/share/kilo/log/` | daemon/CLI logs |
| `~/.local/share/kilo/repos/` | cached clones of repos referenced by cloud/sub-agents (`tool/repo_clone.ts`, `util/repository.ts`) |
| `~/.local/share/kilo/snapshot/<project-id>/<worktree-hash>/` | checkpoint/snapshot data — a **detached git work-tree outside the project**, `git write-tree` run before/after each agent step; the project's own `.git` is never touched; background `git gc --prune=7.days` runs hourly |
| `~/.cache/kilo/bin/` | downloaded/updated CLI binaries |
| `~/.local/state/kilo/daemon.json` | daemon metadata/credentials, `chmod 0600` |
| `~/.config/kilo/kilo.jsonc` (or `.json`) | **global config** — providers, models, permissions, MCP servers; legacy filenames `opencode.jsonc`/`opencode.json`/`config.json` are still read as fallbacks (`config/config.ts` line ~201, ~684) |
| `~/.config/kilo/tui.jsonc` | terminal UI prefs (notifications, sounds, themes, keybindings) — CLI-only |

Notably, `~/.local/share`, `~/.cache`, and `~/.local/state` are explicitly excluded from macOS
Spotlight indexing at startup (`markNoIndex` in `packages/core/src/kilocode/spotlight.ts`, referenced
from `global.ts`) — a deliberate "this is cache/scratch, not user documents" signal from Kilo itself,
useful corroboration for aikill's own Safe/Review/Keep calls below.

**Config file discovery order** is more layered than the flat table above suggests
(`config/paths.ts`'s `directories()` + `files()`, `config/config.ts`): Kilo checks, in order,
`Global.Path.config` (`~/.config/kilo`), then walks *up* from the current project directory looking
for `.kilocode/` or `.kilo/` folders, then walks up from `$HOME` itself looking for the same two names
(so `~/.kilocode/` or `~/.kilo/` — home-rooted, not `~/.config/kilo` — are *also* valid global config
locations, a direct legacy-compat carryover), plus an optional `KILO_CONFIG_DIR` env override. Root-level
`kilo.jsonc`/`kilo.json` (and the `opencode.*`/`config.json` fallbacks) are searched separately via
`files()`, walking from the working directory up to the git worktree root.

## Project-local state (current)

| Path (relative to repo root) | Purpose |
|---|---|
| `kilo.jsonc` / `kilo.json` (repo root) | project config (merges with/overrides global); `opencode.jsonc`/`opencode.json`/`config.json` still accepted as legacy filenames |
| `.kilocode/kilo.jsonc` or `.kilo/kilo.jsonc` | equivalent, nested form — both directory names accepted, `.kilocode` and `.kilo` are fully interchangeable in current code |
| `.kilocode/rules/`, `.kilocode/rules-<mode>/` (or `.kilo/...`) | still read for backward compatibility per official customize docs, though `kilo.jsonc` is now the recommended single source of truth |
| `.kilo/agents/*.md` | custom agent definitions (renamed from "modes" in the 2026 rebuild) |
| `.kilocode/mcp.json` | legacy project MCP config; current docs say MCP config now lives inside `kilo.jsonc` |
| `.kilocodemodes`, `.kilocodeignore` | legacy root-level dotfiles, still read for back-compat |

No project-local cache/log/session directory exists in the current system — all of that (snapshots,
sessions/db, logs) lives in the single global `~/.local/share/kilo/` store, keyed internally by
project/worktree, exactly like Continue's `~/.continue/index/`.

## Session/chat history

- **Current**: sessions live in `~/.local/share/kilo/kilo.db` (SQLite), not as loose JSON files —
  docs don't publish the schema, but the CLI exposes it via `/sessions`, `/new`, `/export` slash
  commands and session titles can carry a `(fork #N)` suffix. Docs are silent on whether a
  project/workspace path is stored per-session in the DB the way Continue's `sessions.json` does;
  I could not confirm this from the source files fetched. **This is a real orphan-detection gap** —
  unlike Continue, Cline, or Roo Code (which all use flat per-session JSON files with an explicit
  `workspace`/`workspaceDirectory` field aikill can `stat()`), Kilo's current session store is opaque
  to a file-scanning tool without either querying SQLite directly or shelling out to `kilo` itself.
- **Legacy** (pre-2026 VS Code extension): one directory per task at
  `globalStorage/kilocode.kilo-code/tasks/<taskId>/` containing `api_conversation_history.json` +
  `ui_messages.json`, indexed by `context.globalState["taskHistory"]` entries that each carry a
  `workspace` field — directly orphan-detectable the same way Continue/Cline are, *if* aikill can read
  `taskHistory` out of VS Code's shared `state.vscdb` (may not be worth the complexity given it's a
  cross-extension shared DB — see caveat above). The task directories themselves are scannable directly
  regardless.

## Safe / Review / Keep classification

| OS | Purpose | Path | Verdict | Why |
|---|---|---|---|---|
| all | checkpoint/snapshot git store | `~/.local/share/kilo/snapshot/` | **Safe** | Detached work-tree, self-pruning after 7 days already; fully regenerable, never the project's real `.git` |
| all | cached repo clones | `~/.local/share/kilo/repos/` | **Safe** | Re-cloned on demand |
| all | logs | `~/.local/share/kilo/log/` | **Safe** | Regenerated on next run |
| all | downloaded binaries | `~/.cache/kilo/bin/` | **Safe** | Re-downloaded on next update/launch |
| all | session/task database | `~/.local/share/kilo/kilo.db` | **Review** | Contains full chat/agent transcripts across every project; large and potentially wanted, but no per-project field confirmed for staleness scoring |
| all | credentials | `~/.local/share/kilo/auth.json`, `~/.local/state/kilo/daemon.json` | **Keep** | Live plaintext provider/daemon credentials, `chmod 0600` — flag as sensitive, never bulk-delete |
| all | global config | `~/.config/kilo/kilo.jsonc` (+ legacy filename fallbacks), `tui.jsonc` | **Keep** | Active user configuration |
| all | project config | `<repo>/kilo.jsonc`, `<repo>/.kilocode/` or `.kilo/` | **Keep** (unless orphaned) | User-authored, project-scoped; reclaim only if the parent repo is gone |
| all | legacy VS Code globalStorage tasks | `globalStorage/kilocode.kilo-code/tasks/` | **Review** | Old chat transcripts; almost certainly superseded by the new store post-migration, but migration doesn't appear to delete them — see caveat below before treating as pure leftover |
| all | legacy VS Code globalStorage root (post-migration) | `globalStorage/kilocode.kilo-code/` (minus `tasks/`) | **Safe**-leaning, unverified | Settings/cache the extension no longer reads once on the new backend; no explicit "safe to delete" statement found in docs — treat as high-confidence-but-not-doc-confirmed |
| Linux/macOS (unverified, JetBrains legacy) | JetBrains plugin store | `~/.kilocode/globalStorage/`, `~/.kilocode/workspaceStorage/` | **Review**/**Keep** split, same as VS Code legacy | Same task/settings split as legacy VS Code; JetBrains plugin still ships, unclear if it's also moved to the unified backend — not confirmed either way |
| all (secondary source only) | provider credentials, JetBrains | `~/.kilocode/secrets.json` | **Keep** | Plaintext credentials file (per `kilocode-legacy` docs) |
| all (secondary source only) | shell integration scripts | `~/.kilocode-shell-integrations/` | **Safe** | Regenerated scripts, per `kilocode-legacy` docs |

Two items from the third-party `agent-safehouse.dev` sandbox report are **not** corroborated by any
primary source found (repo code or official docs) and are flagged as low-confidence rather than
included in the table above: platform-specific `.../Kilo-Code/MCP/` directories, and enterprise MDM
config files at paths literally named `RooCode`/`roo-code` (e.g. `/etc/roo-code/mdm.json`) — the
`RooCode` naming suggests the sandbox tool may have picked up Roo Code's own MDM feature bleeding
through shared fork code rather than a genuinely Kilo-specific path; do not implement against these
without independent confirmation.

## Orphan-detection signal

Mixed, and meaningfully worse than Continue/Cline/Roo Code for the *current* Kilo:

1. **Legacy VS Code task store** (`globalStorage/kilocode.kilo-code/tasks/<id>/`): strong signal.
   Each `LegacyHistoryItem` in `taskHistory` carries a `workspace` path; `stat()`-ing it (and/or its
   `.git`) tells you whether the originating repo is gone, same pattern as Continue and Cline.
2. **Current session store** (`~/.local/share/kilo/kilo.db`): **no confirmed per-session workspace
   field** from the source/docs examined — this is a real gap, stated explicitly rather than guessed
   per the ticket's instructions. If aikill needs this signal, it likely has to either open the SQLite
   file directly (schema undocumented, would need reverse-engineering) or shell out to `kilo` CLI
   commands (`/sessions` equivalent) rather than relying on filesystem inspection alone.
3. **Project-local `.kilocode/`/`.kilo/`** (either era): orphan-detectable the standard way — if the
   containing repo directory (check for `.git`) no longer exists, the folder is definitionally
   orphaned, consistent with every other IDE-extension agent ticket.
4. **Snapshot/checkpoint store** (`~/.local/share/kilo/snapshot/<project-id>/<worktree-hash>/`): the
   `<project-id>` component is plausibly derived from the project path (not confirmed — docs don't
   specify the hashing/ID scheme), so this may or may not be independently useful for orphan detection
   without also correlating against `kilo.db`; treat as **not confirmed** rather than assume it works.

# Research: Amp on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/15-agent-path-amp.md`

## Method & sourcing notes

- **Amp is not installed on this research machine** (no `amp` binary, no `~/.config/amp`,
  `~/.local/share/amp`, or `~/Library/Application Support/amp` found). All findings below come
  from web research — no `[verified]` (direct-inspection) rows exist in this doc, unlike some
  sibling research files.
- **Primary source**: `ampcode.com/manual`, `ampcode.com/security`, `ampcode.com/manual/appendix`,
  `ampcode.com/manual/sdk` — Sourcegraph's official docs for the Amp CLI. Marked **[docs]** below.
- **Strong secondary source**: [`block/thread-manager-for-amp`](https://github.com/block/thread-manager-for-amp),
  an open-source local dashboard for Amp threads, built by Block Inc. and published under an
  active GitHub repo. Its TypeScript source reads Amp's on-disk files *directly* (not through a
  documented API) and its constants/types are effectively reverse-engineered ground truth for
  Amp's local file formats — more precise than the prose docs for exact paths and JSON field
  names. Marked **[source: thread-manager]** below, with the exact file/line quoted.
- **Tertiary/corroborating source**: [`ben-vargas/ai-amp-cli`](https://github.com/ben-vargas/ai-amp-cli),
  a repo of documentation extracted by static analysis of Amp's own minified CLI bundle
  (`@sourcegraph/amp`). Used only to confirm the *existence* of undocumented environment variables
  (`AMP_HOME`, `AMP_LOG_FILE`, `AMP_MAX_LOG_FILE_SIZE`); it does not expose literal path strings
  from the bundle (the extraction captures the settings *schema*, not string literals), so it
  can't independently confirm default path values — those come from `thread-manager`'s source
  instead. Marked **[docs-silent, corroborated by bundle extraction]** where used.
- Where docs are silent and no corroborating source was found, this is stated explicitly rather
  than guessed.

## Path table

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes,
logs), **Review** (session/conversation history the user may want to keep), **Keep** (live
config, credentials, anything matching a keep-list; never delete without `--force`).

**Notable cross-platform quirk**: unlike Electron-based agents (Windsurf, Cursor, VS Code forks),
Amp is a Node/Go-style CLI that uses the **same relative dotfile layout on all three OSes** —
`~/.config/amp/...` and `~/.local/share/amp/...` — rather than switching to
`%APPDATA%`/`Application Support` conventions per platform. The official docs confirm this
explicitly for both the settings file and the credentials file (see rows below): Windows paths
are given as `%USERPROFILE%\.config\amp\...` and `%USERPROFILE%\.local\share\amp\...`, i.e. the
Unix dotfile segments are kept verbatim under `%USERPROFILE%` rather than mapped to
`AppData\Roaming` or `AppData\Local`.

### Global / per-user (macOS & Linux — identical paths)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| User settings (global config) | `~/.config/amp/settings.json` or `~/.config/amp/settings.jsonc` | **Keep** | [docs: ampcode.com/manual] |
| Auth token / credentials for ampcode.com | `~/.local/share/amp/secrets.json` — JSON object keyed `apiKey@{url}/` → token string (`url` defaults to `https://ampcode.com`, overridable via `amp.url` setting) | **Keep** — never delete; deletes login, and the raw API token is stored in plaintext JSON here | [docs: ampcode.com/security (path); source: thread-manager `server/lib/utils.ts` `getAmpToken()` (exact key format, confirms plaintext JSON, not OS keychain)] |
| **Thread/session transcripts** | `~/.local/share/amp/threads/T-<uuid>.json` — one JSON file per thread, filename = thread ID (`T-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`) | **Review** | [docs: manual describes threads as "conversations with the agent, containing all your messages, context, and tool calls"; source: thread-manager `server/lib/threadTypes.ts` (`THREADS_DIR = join(AMP_HOME, '.local','share','amp','threads')`) and `threadProvider.ts` (reads/writes `T-*.json` directly)] |
| MCP OAuth credentials | `~/.amp/oauth/` (note: **different root** than the rest — `~/.amp/`, not `~/.local/share/amp/` or `~/.config/amp/`) | **Keep** | [docs: ampcode.com/manual, `amp mcp oauth login`/`logout`] |
| Global plugins | `~/.config/amp/plugins/` | **Review/mixed** — third-party plugin packages (likely re-downloadable, Safe) mixed with any locally-authored plugins (Keep); docs don't distinguish install-time vs. hand-written plugins at this path | [docs: ampcode.com/manual] |
| Global skills directories (several accepted locations) | `~/.config/agents/skills/`, `~/.agents/skills/`, `~/.config/amp/skills/` | **Keep** — user-authored skill definitions | [docs: ampcode.com/manual] |
| Global code-review checks | `~/.config/amp/checks/` or `~/.config/agents/checks/` | **Keep** — user-authored check definitions | [docs: ampcode.com/manual] |
| Global agent guidance | `~/.config/amp/AGENTS.md` or `~/.config/AGENTS.md` | **Keep** — user-authored personal instructions | [docs: ampcode.com/manual, ampcode.com/news/AGENT.md] |
| Log file | *no default path documented* — `AMP_LOG_FILE` env var can redirect logs, and `AMP_MAX_LOG_FILE_SIZE` implies a default log sink exists, but no default on-disk path is given anywhere in the official docs or in thread-manager's source | unknown — treat as **docs-silent** | [docs-silent; env var names corroborated by bundle-extraction repo `ben-vargas/ai-amp-cli`, `amp-extractions/config/settings.md`] |
| Cache directory | *not found anywhere* — no docs page, changelog, or third-party source mentions a distinct Amp cache directory (e.g. no `~/.cache/amp` analog was found) | unknown — treat as **docs-silent** | [docs-silent] |
| Custom settings file override | env var `AMP_SETTINGS_FILE=<path>`, or CLI flag `--settings-file <path>` | n/a (override mechanism, not a fixed path) | [docs] |
| Custom data-root override | env var `AMP_HOME` (overrides the base of `~/.local/share/amp/...`; thread-manager's own constants fall back to `homedir()` if unset, matching Amp's own apparent default) | n/a (override mechanism) | [docs-silent on ampcode.com itself; corroborated by thread-manager source treating it as the literal override for `~/.local/share/amp`, and by bundle-extraction repo confirming the env var name exists in Amp's own settings registry] |

### Global / per-user (Windows)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| User settings | `%USERPROFILE%\.config\amp\settings.json` or `...\settings.jsonc` | **Keep** | [docs: ampcode.com/manual — Windows path given explicitly] |
| Auth token / credentials | `%USERPROFILE%\.local\share\amp\secrets.json` | **Keep** | [docs: ampcode.com/security — Windows path given explicitly] |
| Thread/session transcripts | `%USERPROFILE%\.local\share\amp\threads\T-<uuid>.json` (inferred: docs don't give this exact subpath for Windows, but it follows directly from the documented `secrets.json` sibling path plus thread-manager's `join(AMP_HOME, '.local','share','amp','threads')` construction, which is OS-path-library-based and would resolve the same way on Windows) | **Review** | [docs+inferred] |
| MCP plugins/skills/checks/AGENTS.md | `%USERPROFILE%\.config\amp\plugins\`, `...\skills\`, `...\checks\`, `%USERPROFILE%\.config\AGENTS.md` | same verdicts as macOS/Linux table | [docs — Windows path pattern given for plugins in ampcode.com/manual; skills/checks/AGENTS.md Windows paths inferred by the same `%USERPROFILE%\.config\...` substitution the docs use elsewhere] |
| MCP OAuth credentials | *not given for Windows specifically*; macOS/Linux is `~/.amp/oauth/` — Windows equivalent not documented | **Keep** (if found) | [docs-silent for the Windows-specific form] |

### Enterprise / admin-managed (out of scope for aikill — not user-scoped)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Managed settings (macOS) | `/Library/Application Support/ampcode/managed-settings.json` | **Keep**, out of scan scope | [docs] |
| Managed settings (Linux) | `/etc/ampcode/managed-settings.json` | **Keep**, out of scan scope | [docs] |
| Managed settings (Windows) | `%ProgramData%\ampcode\managed-settings.json` | **Keep**, out of scan scope | [docs] |
| Enterprise/system AGENTS.md | `/etc/ampcode/AGENTS.md` (macOS: `/Library/Application Support/ampcode/AGENTS.md`; Windows: `%ProgramData%\ampcode\AGENTS.md`) | **Keep**, out of scan scope | [docs] |

### Project-local

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Project agent guidance | `<repo>/AGENTS.md` (also honored: parent dirs up to `$HOME`; subdirectory-level `AGENTS.md` files for monorepos; legacy `AGENT.md` or `CLAUDE.md` read as fallbacks if `AGENTS.md` is absent) | **Keep** — user-authored, meant to be committed | [docs: ampcode.com/manual, ampcode.com/news/AGENT.md] |
| Workspace settings | `<repo>/.amp/settings.json` or `.amp/settings.jsonc` — searched upward from cwd to the repo root; overrides user settings when keys collide | **Keep** | [docs: ampcode.com/manual, ampcode.com/news/cli-workspace-settings] |
| Workspace plugins | `<repo>/.amp/plugins/` | **Review/mixed**, same reasoning as global plugins | [docs] |
| Project skills | `.agents/skills/` (current), `.claude/skills/` (documented as a **legacy** fallback location Amp also reads) | **Keep** | [docs] |
| Project code-review checks | `.agents/checks/` (whole repo), or scoped e.g. `api/.agents/checks/` for a subdirectory | **Keep** | [docs] |

## Thread/session storage — detail

Amp calls conversations **"threads"**, and yes, this maps to a distinct on-disk file per thread:
`~/.local/share/amp/threads/T-<uuid>.json` (plain JSON, not a binary/protobuf format like some
other agents). This was confirmed directly from `thread-manager`'s TypeScript source, which reads
these files with plain `fs.readFile` + `JSON.parse`:

```ts
// server/lib/threadTypes.ts
export const THREADS_DIR = join(AMP_HOME, '.local', 'share', 'amp', 'threads');
// AMP_HOME defaults to homedir() unless the env var is set
```

Each thread JSON (`ThreadFile` shape, per `threadTypes.ts`/`threadProvider.ts`) includes, among
other fields:
- `title`, `created` (epoch ms), `messages[]` (full conversation), `visibility`, `agentMode`
- `relationships[]` — handoff parent/child links to other threads (forking/continuation)
- `env.initial.trees[0].uri` — a `file://` URI for the workspace root the thread was opened in
- `env.initial.trees[0].displayName` — human-readable workspace name
- `env.initial.trees[0].repository.url` — the git remote URL, if the workspace is a git repo

**Important nuance for aikill**: Amp threads are **primarily server-side** (Sourcegraph's own
docs: "Thread data ... stored on Amp Server", syncing across devices), and the local `threads/`
directory is best understood as a **local cache/mirror written during a session**, not the sole
copy. `thread-manager`'s own listing logic confirms this: it calls Amp's server API first (capped
at the 500 most-recent threads) and only *falls back to scanning local JSON files* for older or
not-yet-synced threads; and `readThreadFile()` tries the local file first, then falls back to
shelling out to `amp threads export <id>` to re-fetch from the server if no local copy exists.
**Practical implication**: deleting a local `threads/T-*.json` file is lower-risk than deleting
the only copy of a conversation would normally be — if the thread was ever synced, it likely still
exists on ampcode.com and is recoverable via `amp threads export`/`amp threads continue`. This
still supports a **Review** verdict (not **Safe**) because (a) whether a given thread was actually
synced before the file is deleted isn't verifiable from the filesystem alone, and (b) re-fetching
requires network + auth, which may not be available at delete time.

No official Amp doc or the `thread-manager` source describes a **project-local** thread file (no
`.amp/threads/` or similar was found) — all thread storage is per-user-global, keyed by thread ID,
not nested under the project directory.

## Orphan-detection signal

**Reliable, and directly confirmed from Amp's own on-disk data**: each local thread JSON file
embeds the absolute workspace path the thread was run in, as a `file://` URI at
`env.initial.trees[0].uri`, parsed to a plain path by `thread-manager`:

```ts
// server/lib/utils.ts
export function parseFileUri(uri: string | undefined | null): string | null {
  if (!uri) return null;
  if (uri.startsWith('file://')) return fileURLToPath(new URL(uri));
  return uri.startsWith('/') ? uri : null;
}
```

This gives aikill a direct, per-thread orphan check: parse `env.initial.trees[0].uri` out of each
`~/.local/share/amp/threads/T-*.json`, and if the resulting path no longer exists on disk, the
project that thread belongs to is gone — the thread is an orphan candidate (still **Review**, not
auto-**Safe**, since the user may still want the transcript for reference even after the repo is
deleted; orphan status should change the *sort/surfacing priority* in the UI, not silently bump it
to Safe). `env.initial.trees[0].repository.url` additionally gives a git remote to cross-check
against (e.g. distinguishing "repo moved to a new local path" from "repo is truly gone" if aikill
also knows other clones' remotes).

Project-local files (`AGENTS.md`, `.amp/settings.json`, `.amp/plugins/`, `.agents/skills/`,
`.agents/checks/`) need no separate orphan-detection mechanism: they live inside the project
directory itself, so if the repo is deleted they're deleted with it — nothing is left on disk to
detect as "orphaned" on that side.

No orphan signal was found for the global `~/.config/amp/plugins/` or `~/.config/amp/skills/`
directories — these are not per-project, so "orphan" doesn't apply to them the way it does to
threads or workspace-scoped VS-Code-style storage in other agents.

## Open questions / docs-silent areas

- **No default log file path** is documented anywhere (official docs or the two GitHub sources
  used). `AMP_LOG_FILE` and `AMP_MAX_LOG_FILE_SIZE` env vars exist (confirmed via
  `ben-vargas/ai-amp-cli`'s static extraction of Amp's own settings registry), implying a default
  log sink exists, but its default path is not documented and wasn't discoverable without a live
  install to inspect.
- **No cache directory** (index cache, downloaded-binary cache, etc.) was found documented or
  referenced anywhere. Amp's docs are explicit that the client does *not* clone/index the whole
  codebase server-side, but this doesn't rule out local caching — it's simply undocumented either
  way.
- The Windows path for MCP OAuth credentials (`~/.amp/oauth/` equivalent) is not given anywhere;
  only the macOS/Linux form is documented.
- Whether `~/.local/share/amp/threads/` holds *every* thread ever created, or only a rolling/
  recent subset (with older ones existing only server-side), is not directly stated — inferred
  from `thread-manager`'s hybrid API+local-scan approach, which treats the local directory as
  incomplete by design (it explicitly falls back to `amp threads export` for threads with no local
  file).
- This research had no live Amp install to verify any of the above by direct inspection — every
  row is sourced from docs or third-party open-source code reading Amp's files, not from a
  first-party test on this machine. A future pass with `amp` actually installed should downgrade
  the `[docs]`/`[source: thread-manager]` confidence tags to `[verified]` where confirmed, and fill
  the log-file and cache-directory gaps by direct inspection (e.g. `lsof`/`fs_usage` while running
  `amp`).

## Sources

- https://ampcode.com/manual — Owner's Manual: settings file locations (user + workspace + custom
  override), AGENTS.md discovery order, plugin locations, skills directories, code-review checks
  locations, MCP OAuth (`~/.amp/oauth/`, `amp mcp oauth login`/`logout`), thread commands (`amp
  threads new|continue|list|fork|share|compact`), `/compact` slash command, enterprise
  managed-settings paths
- https://ampcode.com/manual/appendix — technical appendix (no additional on-disk paths beyond the
  main manual; confirms `amp threads report <thread>` diagnostic command)
- https://ampcode.com/manual/sdk — SDK docs: confirms `logFile`/`settingsFile`/`skills` are
  caller-supplied paths with no documented defaults baked into the SDK itself
- https://ampcode.com/security — Security Reference: credentials path
  (`~/.local/share/amp/secrets.json`, with explicit Windows form
  `%USERPROFILE%\.local\share\amp\secrets.json`), thread data described as stored on Amp Server
  (GCP, multi-tenant), confirms client does not clone/index the full codebase, AES-256 at rest /
  TLS 1.2+ in transit
- https://ampcode.com/news/cli-workspace-settings — workspace settings (`.amp/settings.json`
  search-upward behavior, override priority vs. user settings)
- https://ampcode.com/news/shared-settings, https://ampcode.com/news/enterprise-managed-settings —
  enterprise/admin managed-settings paths per OS
- https://ampcode.com/news/AGENT.md — rationale for the `AGENTS.md` naming convention
- https://github.com/sourcegraph/amp-examples-and-guides/blob/main/guides/cli/README.md — official
  Sourcegraph-maintained CLI guide; confirms `AMP_API_KEY`, `AMP_LOG_LEVEL`, `AMP_SETTINGS_FILE`
  env vars and the `amp threads new|continue|list|fork|share|compact` command surface
- https://github.com/block/thread-manager-for-amp — third-party (Block Inc.) local dashboard for
  Amp threads; source code is the most precise available reference for Amp's local file formats:
  - `server/lib/threadTypes.ts` — `THREADS_DIR = join(AMP_HOME, '.local','share','amp','threads')`,
    `ARTIFACTS_DIR` (the tool's own, not Amp's), full `ThreadFile` shape
  - `server/lib/threadProvider.ts` — reads `T-<uuid>.json` files directly, hybrid API+local-scan
    listing strategy, `env.initial.trees[0].uri`/`.repository.url` field usage
  - `server/lib/utils.ts` — `getAmpToken()` reads `~/.local/share/amp/secrets.json` and its exact
    `apiKey@{url}/` key format; `getAmpConfig()` reads `~/.config/amp/settings.json` (confirms
    JSONC `//` comment support); `parseFileUri()` (the function this doc's orphan-detection
    section is built on); `runAmp()` shells out to the real `amp` CLI binary
  - `server/lib/workspaces.ts` — `getKnownWorkspaces()`, confirming `workspacePath`/`repo` are
    read per-thread and used exactly the way this doc proposes for orphan detection
  - `server/lib/constants.ts` — `AMP_HOME` env var fallback to `homedir()`
- https://github.com/ben-vargas/ai-amp-cli — static-analysis extraction from Amp's own minified
  CLI bundle (`@sourcegraph/amp`); used only to confirm the existence of undocumented env vars
  (`AMP_HOME`, `AMP_LOG_FILE`, `AMP_MAX_LOG_FILE_SIZE`, `AMP_PWD`,
  `AMP_RESUME_OTHER_USER_THREADS_INSECURE`, etc.) in `amp-extractions/config/settings.md`; does not
  expose literal default path strings from the bundle

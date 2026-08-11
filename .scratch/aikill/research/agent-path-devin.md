# Research: Devin for Terminal on-disk paths (config, cache, logs, sessions)

Ticket: `.scratch/aikill/issues/21-agent-path-devin.md`

## Method & sourcing notes

- **No local install available**: Devin for Terminal (the `devin` binary, installed via
  `curl -fsSL https://cli.devin.ai/install.sh | bash` or `brew install --cask devin-cli`) is not
  present on this research machine. Every path below comes from **docs.devin.ai** (fetched
  directly, not from search-engine summaries alone) plus one official changelog entry that
  documents a directory rename. Nothing here is **[verified]** by direct filesystem inspection —
  everything is **[docs]**. A future pass should re-run this against a real install to confirm the
  undocumented parts (see *Open questions*).
- **Scope**: this ticket is about **Devin for Terminal / Devin CLI** — the standalone local
  terminal agent (`devin` binary) — which is a **separate product** from **Devin Desktop** (the
  rebranded Windsurf editor, covered in `.scratch/aikill/research/agent-path-windsurf.md`). They
  are built by the same company (Cognition) and share some terminology (`.devin/rules/`), but have
  independent installers, independent global storage roots, and Devin CLI can run standalone with
  no editor involved at all. See *Overlap with Windsurf/Devin Desktop* below for exactly where they
  do and don't intersect.
- **Important landmine found during research**: there is a **same-named, unaffiliated third-party
  package** on PyPI, `devin-cli` (github.com/revanthpobala/devin-cli), whose own README states
  *"Devin CLI is an unofficial community project and is not affiliated with Cognition AI."* It is a
  thin Python wrapper around the **cloud** Devin API (session creation/polling), not a local coding
  agent, and — confusingly — it **also defaults to writing `~/.config/devin/config.json`**, the
  exact same path the official tool uses. Several web sources describing "Devin CLI" SQLite session
  migration, multi-profile management, and SHA-256 prompt-hash caching describe **this unofficial
  package**, not Cognition's product; those claims are **excluded** from the tables below and only
  the official docs.devin.ai-sourced facts are included. Practical implication for aikill: a
  `~/.config/devin/config.json` file cannot be attributed to "the real Devin CLI" from its path
  alone — see the *Orphan-detection signal* section for a content-sniffing suggestion.

## Path table

Risk verdicts use `design/README.md`'s `Risk` enum: **Safe** (regenerable — caches, indexes,
logs), **Review** (session/conversation history the user may want to keep), **Keep** (live
config, credentials, anything matching a keep-list; never delete without `--force`).

### Global / per-user (macOS & Linux)

Devin CLI uses **XDG-style paths uniformly on macOS and Linux** (`~/.config/devin/`,
`~/.local/share/devin/`, `~/.cache/devin/`) — notably *not* Apple's `~/Library/Application
Support/...` convention that Devin Desktop/Windsurf uses. This is a real architectural difference
between the two Cognition products, not an oversight.

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| User settings (model choice, theme, permissions, sandbox, etc.) | `~/.config/devin/config.json` | **Keep** | [docs: `cli/reference/configuration/config-file`] |
| User-wide MCP server config | `~/.config/devin/mcp_config.json` | **Keep** — may contain secrets/env-var refs for MCP servers | [docs: same page] |
| Global rules (one of two documented global-rules locations, see note below) | `~/.config/devin/AGENTS.md` | **Keep** | [docs: `cli/extensibility/rules`] |
| Global skills (XDG-style root) | `~/.config/devin/skills/<name>/SKILL.md` | **Keep** — user-authored/team-shared | [docs: `cli/extensibility/skills/overview`] |
| Global rules, **second** documented root (home-dir-style, distinct from `~/.config/devin/`) | `~/.devin/rules/*.md` | **Keep** | [docs: `cli/extensibility/rules`] |
| Global "always-on" rules file | `~/.devin/global_rules.md` | **Keep** | [docs: same page] |
| CLI data directory root | `~/.local/share/devin/cli/` | mixed (see subpaths) | [docs: `cli/troubleshooting`] |
| Per-run log files (one file per process launch) | `~/.local/share/devin/cli/logs/devin_<timestamp>_<pid>.log` | **Safe** — auto-gzipped to `.log.gz` at startup once untouched 48h; may contain `Authorization` headers/tokens at trace level per the docs' own warning, so treat as sensitive-but-regenerable, not credential storage | [docs: `cli/troubleshooting`] |
| Rest of the data directory (session storage almost certainly lives here — see *Session summary*) | `~/.local/share/devin/cli/*` (subpath/format undocumented) | **Review** until confirmed | docs silent |
| Cache directory (purpose/contents undocumented — likely downloaded binaries, indexes, or similar) | `~/.cache/devin/` | **Safe** (presumed — it's explicitly named "cache" in the migration changelog) but contents unconfirmed | [docs: changelog `v2026.3.20-2`, see below] |
| **Legacy pre-rename roots** (Mar 2026 changelog renamed `cognition` → `devin`; old paths are now compatibility **symlinks** to the new ones, not separate storage) | `~/.config/cognition/`, `~/.local/share/cognition/`, `~/.cache/cognition/` | **Safe to skip** — symlinks, not real bytes; a filesystem walk should recognize and not double-count these | [docs: changelog `v2026.3.20-2`] |
| Enterprise/admin system policy (machine-wide, not user- or project-scoped; out of scan scope) | macOS `/Library/Application Support/Devin/system.json`; Linux `/etc/devin/system.json` | **Keep**, out-of-scope for aikill (outside `$HOME` and outside any project) | [docs: `cli/enterprise/system-config`] |

**Note on the two global rules roots**: the rules doc documents *both* `~/.config/devin/AGENTS.md`
(XDG root) and `~/.devin/rules/*.md` + `~/.devin/global_rules.md` (separate home-dir root) as valid
global locations, alongside `~/.claude/CLAUDE.md` for Claude Code compatibility. This mirrors the
project-local pattern (`.devin/rules/*.md` sits directly under the project's `.devin/`, not under
some XDG-equivalent), i.e. the "rules" subsystem consistently uses a `.devin`/`~/.devin`-rooted
convention while "config/mcp/skills" consistently uses the XDG-rooted convention. Both are real,
independently documented paths — not a docs error.

### Global / per-user (Windows)

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| User settings | `%APPDATA%\devin\config.json` (e.g. `C:\Users\<user>\AppData\Roaming\devin\config.json`) | **Keep** | [docs: `cli/reference/configuration/config-file`] |
| User-wide MCP config | `%APPDATA%\devin\mcp_config.json` | **Keep** | [docs: same page] |
| Global rules | `%APPDATA%\devin\AGENTS.md` | **Keep** | [docs: `cli/extensibility/rules`] |
| Global skills | `%APPDATA%\devin\skills\<name>\SKILL.md` | **Keep** | [docs: `cli/extensibility/skills/overview`] |
| Per-run logs | `%APPDATA%\devin\cli\logs\devin_<timestamp>_<pid>.log` (same gzip-after-48h behavior as Unix) | **Safe** | [docs: `cli/troubleshooting`] |
| Rest of data directory | `%APPDATA%\devin\cli\*` | **Review** until confirmed | docs silent |
| Cache directory | *not explicitly given a Windows path in docs* — by analogy with the Unix `~/.cache/devin/` → `~/.config/devin/`-sibling pattern, likely also under `%APPDATA%\devin\` rather than `%LOCALAPPDATA%` | unknown | [inferred only — not corroborated] |
| Home-dir-style global rules equivalent (`~/.devin/rules/*.md` analog) | *not given a distinct Windows path in docs* — the Windows section of the rules page lists only `%APPDATA%\devin\AGENTS.md`, no separate `~/.devin`-style root | unknown | [docs silent — do not assume `%USERPROFILE%\.devin\rules` exists] |
| Enterprise/admin system policy | `C:\ProgramData\Devin\system.json` | **Keep**, out-of-scope | [docs: `cli/enterprise/system-config`] |

### Project-local

| Purpose | Path | Verdict | Confidence |
|---|---|---|---|
| Project rules (recommended primary file) | `<repo>/AGENTS.md` | **Keep** | [docs: `cli/extensibility/rules`] |
| Personal rule overrides (meant to be gitignored) | `<repo>/AGENTS.local.md` | **Keep** | [docs] |
| Alternative rule filenames treated identically | `<repo>/AGENT.md`, `<repo>/CLAUDE.md`, `<repo>/.windsurfrules` (legacy) | **Keep** | [docs] |
| Organized project rules | `<repo>/.devin/rules/*.md` | **Keep** | [docs] |
| Project always-on rules | `<repo>/.devin/global_rules.md` | **Keep** | [docs] |
| Project settings (meant to be committed) | `<repo>/.devin/config.json` | **Keep** | [docs: `cli/reference/configuration/config-file`] |
| Project local overrides (meant to be gitignored; may hold secrets/API keys) | `<repo>/.devin/config.local.json` | **Keep** | [docs] |
| Project MCP servers (committed) | `<repo>/.devin/mcp_config.json` | **Keep** | [docs] |
| Project MCP local overrides (gitignored) | `<repo>/.devin/mcp_config.local.json` | **Keep** | [docs] |
| Project skills | `<repo>/.devin/skills/<name>/SKILL.md` (equivalently `<repo>/.agents/skills/<name>/SKILL.md` or `<repo>/.windsurf/skills/<name>/SKILL.md` — all three documented as interchangeable) | **Keep** — user-authored, meant to be committed | [docs: `cli/extensibility/skills/overview`] |
| Legacy project dir name (pre Mar-2026 rename, still read with a deprecation warning) | `<repo>/.cognition/` | **Keep** — active/migratable config, not an orphan signal by itself; flag as "should be renamed to `.devin/`" | [docs: changelog `v2026.3.20-2`] |

### Cross-tool paths Devin CLI *reads but does not write* (`read_config_from`)

Devin CLI has an opt-out import feature (`read_config_from: {cursor, windsurf, claude}`, all
default `true`) that reads — **never writes** — other tools' project config so it can pick up
existing rules/skills/MCP servers without duplicating them. These paths belong to their own
adapters (Cursor, Windsurf/Devin Desktop, Claude Code) in aikill's model, **not** to a Devin
adapter, and aikill should not double-attribute or double-count them:

- Cursor: `.cursor/rules/*.md`, `.cursor/rules/*.mdc`, `.cursor/mcp.json`
- Windsurf: `.windsurf/rules/*.md`, `.windsurf/global_rules.md`, `.windsurf/skills/`,
  `~/.codeium/<channel>/skills/`, `~/.codeium/<channel>/mcp_config.json`
- Claude Code: `CLAUDE.md`, `~/.claude/CLAUDE.md`, `.claude/skills/**/SKILL.md`,
  `.claude/commands/**/*.md`, `.mcp.json`, `.claude/settings.json`, `~/.claude.json`, and others

[docs: `cli/reference/configuration/read-config-from`]

## Overlap with Windsurf / Devin Desktop (per the ticket's cross-check request)

- **Global storage is fully independent.** Devin CLI's global roots (`~/.config/devin/`,
  `~/.devin/`, `~/.local/share/devin/`, `~/.cache/devin/`) share nothing on disk with Devin
  Desktop/Windsurf's global roots (`~/.codeium/windsurf/`, `~/Library/Application Support/Windsurf/`
  or its eventual Devin Desktop rename). A user can have one, the other, or both installed with zero
  path collisions at the global level.
- **Project-local `.devin/rules/*.md` is a genuinely shared path**, not just shared terminology:
  both products' docs describe the *identical* path `<repo>/.devin/rules/*.md` as their preferred
  project rules location (Devin Desktop per the Windsurf ticket's finding; Devin CLI confirmed here).
  Devin CLI's skills doc goes further and explicitly lists `.devin/skills/` and `.windsurf/skills/`
  as interchangeable equivalents using the same `SKILL.md` format. **Practical consequence for
  aikill**: a project's `.devin/` directory cannot be reliably attributed to "Devin CLI" vs. "Devin
  Desktop" from the path alone — either tool (or both, sharing the same files) could have created or
  read it. Treat `.devin/` as belonging to "the Cognition tool family" generically rather than to a
  single adapter; do not build an orphan/attribution heuristic that assumes exclusivity.
- **The `read_config_from: windsurf` import is one-directional and read-only.** Devin CLI reads
  `.windsurf/rules/`, `.windsurf/skills/`, and `~/.codeium/<channel>/mcp_config.json` but does not
  write to them, so there's no risk of Devin CLI silently creating duplicate content inside
  Windsurf's own directories.

## Session/conversation transcript summary

Devin CLI persists conversation history **per working directory**: `devin -c`/`--continue` resumes
the most recent session in the current directory; `devin -r`/`--resume` opens an interactive picker
scoped to the current directory (or all directories with `/ls --all`); sessions have
human-friendly generated IDs (docs' own example: `devin -r brisk-otter`, an adjective-noun
pattern); `/rm-session <id>` is a documented, user-invoked deletion command.

**The physical on-disk storage location/format for session data is not documented anywhere on
docs.devin.ai.** It almost certainly lives somewhere under the CLI's data directory
(`~/.local/share/devin/cli/` on macOS/Linux, `%APPDATA%\devin\cli\` on Windows) alongside the
documented `logs/` subdirectory, since that's the only data-directory root the docs describe — but
the exact filename, format (flat files vs. SQLite vs. per-session JSON/JSONL), and whether it
records the originating project path are all unconfirmed. **Do not** treat the "SQLite migration,
per-profile session caches, SHA-256 prompt-hash dedup" claims found via general web search as fact
for this product — those describe the unaffiliated third-party `devin-cli` PyPI package (see
*Method & sourcing notes*), not Cognition's official tool.

Given `/rm-session <id>` exists as a first-class command, the safest interim approach for aikill is
to shell out to it (or document it as the recommended deletion path) rather than deleting raw files
directly, until direct inspection of a real install confirms the on-disk layout.

## Orphan-detection signal

**Plausible but unconfirmed**: because sessions are explicitly indexed "per directory" (the docs'
own description of `-c`/`-r` scoping), there is almost certainly a stored project-path-to-session
mapping somewhere in `~/.local/share/devin/cli/` (or the Windows equivalent) — structurally
analogous to Windsurf's `workspaceStorage/<hash>/workspace.json` mechanism found in the sister
research ticket. **This cannot be confirmed from docs alone** — the data directory's internal
layout beyond `logs/` is undocumented. A follow-up pass with a real install (`ls -la
~/.local/share/devin/cli/`, and inspecting whatever session-storage file/db is found) is needed
before aikill can implement project-liveness checking for Devin CLI sessions. Until then, treat
session data as **Review**, staleness-by-mtime only, no orphan detection.

**Content-sniffing needed, not just path-matching**: because the unaffiliated third-party
`devin-cli` PyPI package also defaults to `~/.config/devin/config.json`, aikill should not assume a
file at that path was created by the official Cognition tool. A cheap disambiguator: the official
config schema uses keys like `agent.model`, `permissions`, `mcpServers`, `theme_mode`,
`sandbox.allowed_domains` (per the config-file doc); if a candidate `config.json` instead looks
API-token/profile-shaped, flag it as "unknown Devin-named tool" rather than confidently labeling it
Cognition's Devin CLI.

**No orphan-detection need**: project-local `.devin/` (config, rules, skills) and the legacy
`.cognition/` directory live inside the project directory itself — if the repo is gone, they're
gone with it. The legacy `~/.config/cognition/`, `~/.local/share/cognition/`, `~/.cache/cognition/`
paths are compatibility symlinks post-March-2026, not independent storage — a scanner should
resolve/skip symlinks here rather than counting them as separate orphaned targets.

## Open questions / docs-silent areas

- Exact format and filename(s) of session/conversation storage within `~/.local/share/devin/cli/`
  (or `%APPDATA%\devin\cli\`) — not documented; needs direct inspection of a real install.
- Whether that session storage records the originating project path (needed for real orphan
  detection) — not documented.
- Contents/purpose of `~/.cache/devin/` — only known to exist via a changelog rename entry; docs
  never describe what's cached there (models, indexes, downloaded binaries, etc.).
- Windows path for the cache directory and for the `~/.devin/rules`-equivalent home-dir rules root
  — the Windows section of the rules doc only lists `%APPDATA%\devin\AGENTS.md`; no separate
  `%USERPROFILE%\.devin\` root is documented for Windows the way `~/.devin/` is for Unix.
- No install was available on this research machine to verify any of the above by direct
  inspection (unlike the Windsurf ticket, which had a live macOS install).

## Sources

- https://docs.devin.ai/cli — Devin CLI quickstart/overview (what it is, install methods)
- https://docs.devin.ai/cli/reference/configuration/config-file — user/project config.json,
  mcp_config.json paths (macOS/Linux/Windows), full documented config key list
- https://docs.devin.ai/cli/extensibility/configuration — config precedence (user < project <
  project-local < session grants < org/enterprise)
- https://docs.devin.ai/cli/reference/configuration/read-config-from — Cursor/Windsurf/Claude Code
  import paths, read-only behavior
- https://docs.devin.ai/cli/extensibility/rules — AGENTS.md conventions, `.devin/rules/*.md`,
  `.devin/global_rules.md`, global rules roots (`~/.config/devin/AGENTS.md`, `~/.devin/rules/*.md`,
  `~/.devin/global_rules.md`), `.devin/` preferred-over-`.windsurf/` precedence statement
- https://docs.devin.ai/cli/extensibility/skills/overview — project/global skills paths,
  `.devin/skills/` = `.windsurf/skills/` equivalence
- https://docs.devin.ai/cli/troubleshooting — data directory (`~/.local/share/devin/cli/` /
  `%APPDATA%\devin\cli\`), log file paths and naming, 48h gzip rotation, trace-log sensitivity
  warning
- https://docs.devin.ai/cli/essential-commands — `devin -c`, `devin -r`, `/ls`, `/ls --all`,
  `/rm-session <id>`, per-directory session scoping
- https://docs.devin.ai/cli/changelog/stable — `v2026.3.20-2` (Mar 23, 2026): `cognition` →
  `devin` directory rename for config/data/cache roots with compatibility symlinks, and
  `.cognition/` → `.devin/` project-dir rename with deprecated-but-still-read fallback
- https://docs.devin.ai/cli/enterprise/system-config — `system.json` enterprise policy paths
  (macOS/Linux/Windows)
- https://pypi.org/project/devin-cli/ — unaffiliated third-party package explicitly disclaiming
  Cognition AI affiliation; flagged here only to explain why some web-search results about "Devin
  CLI" SQLite/session internals were excluded from this research
- `.scratch/aikill/research/agent-path-windsurf.md` — sister ticket's findings on Devin
  Desktop/Windsurf, used for the overlap cross-check above

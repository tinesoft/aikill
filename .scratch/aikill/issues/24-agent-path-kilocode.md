Type: research
Status: resolved

## Question

What on-disk paths does **Kilo Code** (the open-source VS Code extension) use for config, cache,
logs, and session/chat history, on macOS, Linux, and Windows? Kilo Code is IDE-based (a VS Code
extension, reportedly a Cline/Roo Code fork), so check both VS Code's standard `globalStorage`/
`workspaceStorage` conventions and any Kilo-specific directories layered on top (spec-kit's
integration notes mention it installs commands into `.kilo/commands`). Same breakdown as the other
agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at kilocode.ai, the `Kilo-Org/kilocode` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-kilocode.md`.

Not installed locally; sourced directly from `Kilo-Org/kilocode` GitHub source (`gh api`, not just
search summaries), the `kilocode-legacy` docs repo, and `kilo.ai/docs` (rebranded from
`kilocode.ai` in 2026). **Kilo underwent a ground-up rebuild in April 2026** — both storage eras
matter to aikill, since a user who installed pre-rebuild and later updated will have *both* trees
on disk, and the migration doesn't appear to delete the old one (a prime orphaned-leftover target).

- **Era 1 (legacy, pre-April-2026, VS Code extension id `kilocode.kilo-code`)**: classic
  `globalStorageUri` layout (`~/Library/Application Support/Code/User/globalStorage/kilocode.kilo-code/`
  macOS, equivalent on Linux/Windows) — `tasks/<taskId>/{api_conversation_history,ui_messages}.json`
  per chat task (**Review**), indexed by a `taskHistory` array in VS Code's shared `state.vscdb`
  where each entry carries a `workspace` field (same cross-extension-DB caveat as the Continue/
  Cursor/Copilot tickets). Legacy JetBrains plugin used its own separate root:
  `~/.kilocode/{globalStorage,workspaceStorage}/`, `~/.kilocode/secrets.json` (**Keep**, plaintext
  credentials, unlike VS Code's keychain-backed storage).
- **Era 2 (current, post-rebuild)**: VS Code, the CLI (`@kilocode/cli`, a fork of OpenCode), and
  Cloud Agents now share one core and one XDG-based storage root (app name `"kilo"`) — the VS Code
  extension itself keeps no data anymore, just spawns/connects to a `kilo serve` process. Like the
  opencode ticket, `xdg-basedir` has no Windows-native branch, so all three OSes use the same
  `~/.local/share`/`~/.cache`/`~/.config`/`~/.local/state` dotfile layout. Key paths: `kilo.db`
  (SQLite, sessions/records, **Review**), `auth.json`/`daemon.json` (**Keep**, plaintext
  credentials, chmod 0600), `snapshot/<project-id>/<worktree-hash>/` (detached git worktree
  checkpoints, self-pruning after 7 days, **Safe**), `repos/` (cached clones, **Safe**), `log/`
  (**Safe**), `~/.cache/kilo/bin/` (**Safe**). Kilo itself excludes its data/cache/state dirs from
  macOS Spotlight indexing — a "this is scratch, not documents" signal corroborating the verdicts.
- **Project-local** (current): `kilo.jsonc`/`.kilocode/`/`.kilo/` (`.kilocode` and `.kilo` are fully
  interchangeable) — **Keep**, no project-local cache/session dir, same shape as Continue/opencode.
- **Session/chat history**: current sessions live in `kilo.db`, schema undocumented — **this is a
  real orphan-detection gap**, unlike the legacy store or Continue/Cline/Roo Code (all of which use
  flat per-session JSON with an explicit workspace field). Legacy `tasks/` transcripts remain
  directly orphan-detectable via their `taskHistory` `workspace` field, if aikill is willing to read
  VS Code's shared `state.vscdb`.
- **Orphan detection overall**: mixed — legacy task store (strong signal via `workspace` field),
  current `kilo.db` (no confirmed per-session path field, real gap), project-local dirs (standard
  `.git`-gone check), snapshot store (`<project-id>` hashing scheme not confirmed, don't assume
  correlation with `kilo.db` works without verification).
- Two low-confidence, secondary-source-only paths (`.../Kilo-Code/MCP/`, and an `/etc/roo-code/
  mdm.json`-style enterprise config that may actually be Roo Code's, not Kilo's) are flagged in the
  research file as not corroborated by any primary source — don't implement against them yet.


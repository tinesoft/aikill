Type: research
Status: resolved

## Question

What on-disk paths does **Gemini CLI** use for config, cache, logs, and session/conversation
history, on macOS, Linux, and Windows? Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, changelogs, or the tool's own source/config-loading code) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: [`.scratch/aikill/research/agent-path-gemini.md`](../research/agent-path-gemini.md).
Sourced primarily from `google-gemini/gemini-cli` GitHub source (`storage.ts`, `projectRegistry.ts`,
`paths.ts`, `gitService.ts`) checked against both the latest stable tag (`v0.54.4`) and `main`, plus
official docs (`docs/reference/configuration.md`, `docs/cli/session-management.md`,
`docs/cli/checkpointing.md`, `docs/cli/telemetry.md`). Gemini CLI was not installed locally, so no
direct filesystem inspection was possible.

**Summary:**

- Everything global lives under one root, **`~/.gemini/`**, on all three OSes — Gemini CLI resolves
  home via Node's `os.homedir()` (overridable via `GEMINI_CLI_HOME`), not OS-specific
  cache/log special-folders. There's no separate `%LOCALAPPDATA%`/`~/Library/Caches`/`$XDG_CACHE_HOME`
  split; `~/.gemini/tmp/` is the de-facto cache dir. Only the *system-wide* (all-users) settings
  files are OS-specific (`/etc/gemini-cli/`, `C:\ProgramData\gemini-cli\`,
  `/Library/Application Support/GeminiCli/`) — out of scope for a per-user cleanup tool.
- **Project-local**: `<project>/.gemini/` holds config/extensions/commands — often git-tracked, so
  Review/Keep, not a deletion target. Ephemeral per-project state (sessions, logs, checkpoints)
  lives on the **global** side instead, keyed by a slug.
- **Sessions**: `~/.gemini/tmp/<slug>/chats/*.json[l]`, one file per session, auto-saved
  continuously; resumable with `gemini --resume`. Gemini CLI already self-prunes sessions older
  than 30 days by default (`general.sessionRetention`).
- **Safe to delete**: `~/.gemini/tmp/<slug>/{shell_history,logs,plans,tracker,checkpoints}`,
  `~/.gemini/tmp/bin/`. **Review**: chat transcripts, installed extensions, the checkpointing
  shadow-git repo (`~/.gemini/history/<slug>/`). **Keep**: `settings.json`, all credential/token
  files (`oauth_creds.json`, `google_accounts.json`, `*-oauth-tokens.json`), `projects.json`,
  `trustedFolders.json`, user commands/skills/agents/policies/keybindings.
- **Orphan detection**: strong, first-party signal. `~/.gemini/projects.json` maps every known
  project's normalized absolute path → slug id; each per-project dir also carries an independent
  `.project_root` marker file with the same path. aikill can `stat()` either source's path and,
  if gone, safely delete the whole `~/.gemini/tmp/<slug>/` and `~/.gemini/history/<slug>/` tree.
  Watch for pre-migration leftovers: older Gemini CLI versions keyed per-project dirs by
  `sha256(absolutePath)` instead of a slug; unmigrated 64-hex-char directories with no matching
  registry/marker entry are a heuristic (Review-level) orphan signal on their own. On Windows,
  paths are lower-cased before comparison in the registry — match that when orphan-checking.
- One unverified secondary-source claim (a `logs.json` capturing "everything typed") did not
  appear in current source and should not be relied on.


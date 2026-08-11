Type: research
Status: resolved

## Question

What on-disk paths does **opencode** (the open-source terminal coding agent, sst/opencode) use for
config, cache, logs, and session history, on macOS, Linux, and Windows? Same breakdown as the
other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs at opencode.ai, the `sst/opencode` GitHub repo/source, or
changelogs) over blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-opencode.md`.

Not installed locally; findings are source-derived from `anomalyco/opencode` (the current org —
`github.com/sst/opencode` now 301-redirects there), diffed between `dev` and the tag matching the
latest published npm release (`v1.18.16`, 2026-08-10) to confirm nothing below is speculative.

- **Global state lives under four separate XDG dirs** (`xdg-basedir` npm package, no Windows-native
  branch — confirmed by an open, maintainer-labeled bug, opencode issue #8235 — so Windows uses the
  same `~/.config`/`~/.local/share`/`~/.cache`/`~/.local/state` dotfile layout as macOS/Linux, rooted
  at `%USERPROFILE%`, **not** `%APPDATA%`).
- **Data root** (`$XDG_DATA_HOME/opencode`): `auth.json`/`mcp-auth.json` (**Keep**, credentials);
  `opencode.db` (+`-wal`/`-shm`) — a SQLite DB (Drizzle ORM) that is the structured source of truth
  for `project`/`session`/`workspace` tables, **Review**, not rebuildable; `storage/` (per-key JSON
  blobs — diff snapshots for `session revert`, legacy pre-DB session JSON, **Review**); `log/`
  (auto-rotated, keeps most recent 10, **Safe** — docs explicitly say deleting the parent cache dir
  is fine for troubleshooting); `repos/<host>/<owner>/<repo>` (cached remote-repo clones, **Safe**,
  misplaced under `data` rather than `cache` per XDG spec but functionally a cache).
- **Config root**: `opencode.json[c]`, `tui.json`, `agents/commands/modes/plugins/skills/tools/themes/`,
  `AGENTS.md` — all **Keep**, user-authored.
- **Cache root**: `bin/` — downloaded ripgrep + LSP server binaries, **Safe** (docs: `rm -rf
  ~/.cache/opencode` is the official troubleshooting fix).
- **State root**: `plugin-meta.json`, `model.json`, lock files — all **Safe**, trivial/regenerable.
  Note: opencode itself puts logs/sessions under `data` instead of `state` (known XDG-spec mismatch,
  closed "not planned" upstream) — don't expect the big reclaimable stuff to be under `state/`.
- **Official removability signal**: opencode ships its own `opencode uninstall` command whose source
  (`cli/cmd/uninstall.ts`) unconditionally wipes Cache+State and offers `--keep-data`/`--keep-config`
  flags for Data/Config — independently corroborating the Safe/Review/Keep split above from the
  maintainers' own code.
- **Project-local** (`<repo>/opencode.json[c]`, `<repo>/.opencode/{agents,commands,...}/`): small,
  **Keep**-only, discovered by walking up to the nearest `.git`. No project-local cache/log/session
  dir exists — all of that stays in the global SQLite DB, same shape as the Codex ticket's finding.
- **Orphan detection — opencode's most distinctive design point**: the project identifier is **not
  a path** but the repo's own root commit SHA (stable across renames/moves), with a separate
  `worktree` column on each `project` row recording the last-seen absolute path. Recommended signal:
  open `opencode.db` **read-only** (it's a live WAL-mode DB) and check `Path::exists()` on each
  project's `worktree` (and its `sandboxes` array, for git-worktree checkouts). Per-session orphan
  granularity may also be possible (`session.path`/`directory`, added by a 2026-04-28 migration) but
  wasn't verified column-by-column — flagged as needing a live-install spot-check.
- **Docs/source discrepancy flagged**: the official Troubleshooting page describes an older,
  now-incorrect `project/<slug>/storage/` layout — contradicted by current source and by a
  still-open docs-bug the project filed against itself (#11560). The SQLite-based layout above is
  authoritative.


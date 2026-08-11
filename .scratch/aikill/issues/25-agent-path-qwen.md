Type: research
Status: resolved

## Question

What on-disk paths does **Qwen Code** (Alibaba's CLI coding agent, reportedly a Gemini-CLI fork)
use for config, cache, logs, and session history, on macOS, Linux, and Windows? Given it's
reportedly derived from Gemini CLI, check whether it mirrors Gemini CLI's `~/.gemini`-equivalent
single-root-directory pattern and slug-keyed per-project state (see the Gemini CLI research ticket
for that shape) or has diverged. Same breakdown as the other agent tickets:

- Global (per-user) config/settings directory, and cache/log directories if separate.
- Project-local directory/state, if any.
- Session/conversation transcript location and naming.
- Safe/Review/Keep classification signal per subpath (per `design/README.md`'s `Risk` enum).
- Orphan-detection signal (can aikill tell a project-local config's repo is gone?).

Cite primary sources (official docs, the `QwenLM/qwen-code` GitHub repo/source, or changelogs) over
blog posts. Where docs are silent, say so explicitly rather than guessing.

## Answer

Full research: `.scratch/aikill/research/agent-path-qwen.md` (source-derived from a local clone of
`QwenLM/qwen-code` at tag `v0.21.10`; Qwen Code was not installed locally, so no live filesystem
was inspected).

Qwen Code confirms the fork lineage for the top-level shape but has **diverged on per-project
keying**. Like Gemini CLI, it keeps everything under one root — `~/.qwen/` on all three OSes, via
`os.homedir()`, override `$QWEN_HOME` — with no OS-conventional cache/log dirs. Project-local
config lives at `<project>/.qwen/` (often git-tracked; same "don't treat as junk" rule as Gemini),
plus new Qwen-only subpaths: `worktrees/` (real git worktrees, needs `git worktree remove`, not
`rm -rf`), `team-memory/` (git-tracked, never touch), `pending-skills/`/`archived-skills/`.

Where it diverges: Gemini uses one slug per project backed by a `projects.json` registry + a
`.project_root` marker file. Qwen uses **two independent, unregistered keying schemes** for the
same project — `sanitizeCwd(path)` (lossy, hyphen-for-non-alphanumeric, human-legible but not
losslessly reversible) for durable state (`~/.qwen/projects/<slug>/{chats,workflows,subagents}/`),
and `sha256(path)` (fully opaque) for ephemeral state (`~/.qwen/tmp/<hash>/{shell_history,
checkpoints,tool-results}/`). **No registry file and no marker file exist anywhere in source** —
confirmed by exhaustive grep. Chat transcripts (`chats/<uuid>.jsonl`) embed the literal project
`cwd` in their own metadata records, which is the only viable orphan-detection signal: aikill must
open one transcript file per project directory and read the `cwd` field, rather than doing one
cheap machine-wide registry lookup. The `tmp/<hash>/` ephemeral tree has no recovery path of its
own at all — it's only orphan-checkable by re-deriving `sha256()` from a path already confirmed
orphaned via the `projects/` side.

Qwen Code also ships its own background retention sweep (`general.cleanupPeriodDays`, default 30d)
that already prunes `file-history/` (its `/rewind` backing store — flat backups, not a shadow-git
repo like Gemini's checkpointing) and `subagents/` transcripts, plus a separate
`general.openAILogRetentionDays` (default 7d) for opt-in OpenAI-format request logs. Notably, chat
transcripts themselves are **not** auto-pruned by anything found in source (Gemini prunes these via
`sessionRetention`; Qwen does not) — old Qwen transcripts have not already survived a first-party
retention pass, unlike Gemini's.

One dead end worth flagging: `google_accounts.json`/`getGoogleAccountsPath()` is defined in
`storage.ts` but never called anywhere else — vestigial from the Gemini-CLI fork, should never
actually appear on disk. MCP OAuth tokens prefer the OS keychain (via `keytar`) over the plain
`~/.qwen/mcp-oauth-tokens.json` file when available — a genuine blind spot for a filesystem-only
tool like aikill when that path is active.


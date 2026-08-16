Type: task
Status: resolved

## Question

Graduate the "aikill's own docs" fog: write real user-facing and contributor-facing docs, mirroring
[tinesoft/spectatui](https://github.com/tinesoft/spectatui) (`develop` branch)'s docs as closely as
sensibly possible, per the map's Notes reference-template convention — this is the last piece the
map's Destination named that hadn't been built.

Concretely, done when:

- **Root `README.md`** replaces its stale scaffolding-era stub ("Early scaffolding. No scanning or
  UI yet") with real content: badges (CI, License, crates.io), a features list drawn from what's
  actually built (20-agent scanning, 5 views + splash, mark/delete/trash/restore, headless CLI,
  config), installation (install.sh, MSI, GitHub Releases, cargo install, npx, build from source —
  spectatui's exact set of methods, since aikill's release pipeline was built to match), usage
  (`aikill --help`'s real flag surface + `aikill restore`), key bindings (from
  `design/README.md`'s Interactions & Behavior table, the actual source of truth), and License.
- **`CONTRIBUTING.md`** (new file) mirroring spectatui's: devcontainer-based dev setup (aikill's
  `.devcontainer/` already matches spectatui's own, confirmed), git workflow (develop-based flow),
  commit conventions (already enforced by this repo's own commitlint config — describe what's
  already wired, don't invent new rules), building/testing/linting via both Nx and cargo directly,
  and the release process (`nx release`, tag push triggers `release.yml`).
- Both files describe only what's actually built and merged — no aspirational content, no
  restating design/README.md's screen-by-screen spec (link to it instead, same as the current
  stub does for `CONTEXT.md`).

Out of scope: this ticket doesn't fix the "no ticket has verified an actual CI run / npm publish"
gap the map's Not yet specified flags — that's pending user action (pushing to the remote,
triggering workflows), not a docs-content decision.

## Answer

Worked directly (AFK — task ticket, no decision needed a human; this map carries execution).

Fetched [tinesoft/spectatui](https://github.com/tinesoft/spectatui)'s live `README.md` and
`CONTRIBUTING.md` via `gh api` as the structural template, per the map's reference-template Note,
then substituted every fact with aikill's own: the real 20-agent list (not spectatui's Spec-Kit
integrations), the real flag surface transcribed from `crates/aikill/src/main.rs`'s `clap` derive
(not spectatui's `-p/--project`/`--theme`/`--accent`), the real key-binding table from
`design/README.md`'s Interactions & Behavior section (not spectatui's command-palette-driven
bindings), and aikill's own crate/version (`crates/aikill/Cargo.toml`, `0.1.0`).

**Root `README.md`**: badges (CI badge pointing at this repo's `ci.yml`, MIT license, crates.io —
the last will 404 until a real crates.io publish happens, matching spectatui's own badge which
assumes the release pipeline works); a features list built from what's actually shipped (not
aspirational) — 20-agent scan, 5 views + splash + modals, mark/delete/trash/restore, headless CLI
with JSON output, `~/.aikill/config.toml` persistence, cross-platform; installation section
mirrors spectatui's exact method set (install.sh, Windows MSI + ZIP, GitHub Releases table, cargo
install, build from source, attestation verification) since aikill's `release.yml`/`install.sh`
were built ticket-for-ticket to match spectatui's; usage section transcribed directly from the
`Cli`/`ScanOpts`/`RestoreArgs` clap structs (`--safe`/`--older-than`/`--agent`/`--config`/`--yes`/
`--force`/`--purge`/`--json`/`--root`, `restore [ID] [--all] [--list] [--json] [--yes]`); key
bindings table copied verbatim from `design/README.md`'s Interactions & Behavior table (the
project's own documented source of truth for this, not re-derived from source).

**`CONTRIBUTING.md`** (new): devcontainer setup section confirmed accurate against aikill's actual
`.devcontainer/devcontainer.json` (Rust 1.96.0 feature, `typescript-node:24-bookworm` base image —
identical to spectatui's, since it was scaffolded as a direct mirror in ticket [Scaffold the Nx
workspace](09-scaffold-workspace.md)); git workflow section kept as spectatui's develop-based
flow description (`main`/`develop`/`feat/`/`fix/` branches) — this repo's remote has no `main`
branch yet since nothing has been pushed, noted as a fact rather than silently copied; commit
conventions section describes this repo's actual `commitlint.config.mjs` (conventional-commits,
husky-enforced) rather than restating spectatui's, though the allowed-types table is identical by
convention; build/test/lint sections use aikill's real crate name (`-p aikill`, `--workspace`);
release process section describes `nx release` + tag push triggering `release.yml`, matching what
[CI/release pipeline build-out](27-ci-release-pipeline.md) actually built, including the
npm-publish job spectatui's own CONTRIBUTING.md doesn't have (aikill's own addition, flagged as a
delta from the template rather than silently merged in).

One judgment call: the crates.io badge and `cargo install aikill` line are included even though no
crates.io publish has happened yet (per the map's Not yet specified — the release pipeline exists
but has never been triggered) — kept because spectatui's own README makes the same forward-looking
claim, and because the ticket's own scope explicitly excludes fixing that gap. Flagged here rather
than silently included.

Verified: both files read correctly as Markdown (no broken internal links checked by hand against
`design/README.md`, `CONTEXT.md`, `LICENSE`, `install.sh`); no code changed, no tests to run.
Committed as `docs(aikill): write real README and CONTRIBUTING`.

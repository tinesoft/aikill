Type: grilling
Status: resolved

## Question

Settle and implement a testing strategy for `aikill`, the last fog patch this map's Notes and
Destination called for before "done" is reached (every screen ticket since [Shared chrome + Splash
+ Scanner reference screen](39-ratatui-chrome-splash-scanner.md) deferred `TestBackend` coverage
here explicitly, verifying instead via one-off real-pty runs — see [Model layer:
AppState + event loop skeleton](38-model-layer-appstate.md)'s precedent, repeated through
[Overview](43-ratatui-overview.md)).

Real rendered output now exists for all five views (Scanner, Path tree, Agent split, Triage,
Overview) plus Splash and the four modals, so there's something concrete to snapshot against for
the first time. Open questions this ticket needs to settle:

- **ratatui `TestBackend` snapshot tests** — which views/states get snapshotted (every screen at
  least once? key interaction sequences — mark, sort, filter, delete-confirm — per view?), what
  fixture data drives them (a small synthetic `Vec<Target>` fixture shared across snapshots, vs.
  ad hoc per test), and how snapshots are captured/reviewed/updated (hand-rolled `assert_eq!`
  against a stored `.txt`/`.snap` buffer dump, or pull in a snapshot-testing crate like `insta` —
  weigh against this workspace's existing dependency set, which has stayed lean throughout).
- **Scanner fixtures** — each of the 20 `AgentAdapter`s has so far only been verified either
  against this dev machine's real installs (where present) or trusted to its research ticket's
  fidelity (where absent, per [Wire all 20 scanner adapters into the CLI
  scan](33-wire-all-adapters-into-cli.md) and the three scanner-adapter batch tickets). Decide
  whether synthetic on-disk fixture trees (one per storage family — filesystem-walk,
  VS-Code-fork-SQLite, agent-owned-SQLite) get built so every adapter has at least one deterministic,
  non-machine-dependent unit test exercising real file/DB parsing, not just the trait-shape unit
  tests each adapter ticket already wrote.
- **CLI integration tests** — [CLI headless surface: implement flags & restore
  subcommand](37-cli-headless-execution.md) verified end-to-end by hand (real installs for
  read-only paths, a synthetic fixture `--root` for destructive ones) but left no `#[test]`
  exercising the binary itself. Decide whether integration tests spawn the built `aikill` binary
  (`assert_cmd`-style) against a fixture `--root`, covering dry-run plan/`--json`/filters/
  `restore --list`/`--yes` delete+trash+restore round-trip/exit codes, or whether the existing
  library-level unit tests (`app.rs`, `trash.rs`, `config.rs`) are judged sufficient and this stays
  scoped to snapshot tests only.
- **CI wiring** — whether/how these new test suites plug into `ci.yml`'s existing
  check/test/lint/fmt/commitlint jobs from [CI/release pipeline
  build-out](27-ci-release-pipeline.md), and whether snapshot mismatches should fail CI or just
  the local dev loop.

This map **carries execution** (see the map's Notes) — like every prior ticket, this one doesn't
stop at deciding the approach, it implements it: writes the fixtures, the snapshot tests, and any
CLI integration tests the decision calls for, then runs the full `cargo build/test/clippy -D
warnings/fmt --check` + Nx pipeline.

Out of scope: [aikill's own docs](../map.md) (README/CONTRIBUTING/install instructions) — separate
fog, not a testing concern.

## Answer

Grilled with the user; all 6 questions resolved with the recommended answer in each case:

1. **Snapshot mechanism**: `insta` (new dev-dependency, `crates/aikill/Cargo.toml`) — dev-only, so
   it doesn't touch the shipped binary or compromise the workspace's otherwise-lean runtime
   dependency set.
2. **Snapshot scope**: one populated-state render per view/modal as the floor, not an interaction-
   state matrix — `AppState`'s own transition functions already have exhaustive logic coverage;
   these snapshots exist to catch *rendering* regressions only.
3. **Fixture data source**: one shared builder, `crates/aikill/src/test_fixtures.rs`
   (`#[cfg(test)]`-gated, declared from `main.rs`) — `sample_targets()` returns 9 `Target`s across
   7 agents, every `Risk`, 4 `Kind`s, and every `OrphanStatus` variant; `fixture_home()` is a fixed
   non-existent `/home/dev` path (deliberately *not* a real temp dir — `AppState::new` never reads
   it from disk during a render, and a process-id-suffixed temp path would make the header's
   `scanning <path>…` text non-reproducible across runs).
4. **Scanner fixtures**: built for the 3 reference-family adapters only (Claude/filesystem-walk,
   Cursor/VS-Code-SQLite, opencode/agent-SQLite) — one `scan_real_fixture_tree_emits_expected_targets`
   test added to each of `crates/aikill-core/src/scanner/{claude,cursor,opencode}.rs`'s own
   `mod tests`, building a real on-disk tree (Cursor's includes a real `state.vscdb` with a
   populated `cursorDiskKV` table exercising `chat_db_note`'s live `COUNT(*)` query; opencode's
   includes a real `opencode.db` with a `project` table exercising `db_orphan_status`'s live query)
   and asserting real `Target`s come out with the right path/kind/risk/orphan-status. The other 17
   adapters stay covered by their existing trait-shape unit tests only, per the map's own "these
   are mechanical ports" framing.
5. **CLI integration tests**: added `crates/aikill/tests/cli.rs`, spawning the built binary via
   `env!("CARGO_BIN_EXE_aikill")` + `std::process::Command` (no `assert_cmd` — same
   lean-dependency reasoning as `insta` cut the other way here, since `Command` + `assert!` needed
   no extra ceremony). 3 tests: a dry-run `--safe --json` plan, an empty-trash `restore --list
   --json`, and a full `--yes` delete → trash → `restore --list` → `restore <id> --yes` →
   empty-trash round trip against a fixture `--root` with one real on-disk Claude Code Safe target.
   Can't import the binary crate's internal modules (no `lib.rs`), so this builds its own tiny
   on-disk fixture independently from `test_fixtures.rs`.
6. **CI wiring**: none needed, confirmed — `ci.yml`'s existing Test job (`pnpm nx run-many -t
   test`) already runs `cargo test` across the whole workspace, so the new snapshot/scanner/CLI
   tests are picked up automatically.

**Implemented, matching the map's "carries execution" Notes**:
- `crates/aikill/src/test_fixtures.rs` (new): shared `Target`/`AppState` fixture builder.
- `crates/aikill/src/ui/snapshot_tests.rs` (new, `#[cfg(test)]`-declared from `ui/mod.rs`): 10
  `TestBackend` (132×40, matching `design/README.md`'s reference grid) snapshot tests — Splash
  (mid-scan), Scanner, Path tree, Agent split, Triage, Overview (all populated + 2 marked), and all
  4 modals (Confirm/Deleting/Help/Quit). Compares plain cell-symbol text only, never color/style —
  `truecolor` only ever changes `Color::Rgb` values, never a glyph, so this is deterministic across
  machines/CI regardless of `COLORTERM`. 10 `.snap` baselines generated via `INSTA_UPDATE=always`
  and committed under `crates/aikill/src/ui/snapshots/`.
- 3 new fixture-based scanner tests (Claude/Cursor/opencode, described above), added to each
  adapter's existing `mod tests` — required moving Cursor's new `mod tests` block after its helper
  functions (`cursor_base`/`chat_db_note`) to satisfy clippy's `items_after_test_module` lint,
  since Cursor previously had no test module at all.
- `crates/aikill/tests/cli.rs` (new): 3 binary-level integration tests, described above.

**Verified**: `cargo build/test/clippy --all-targets -D warnings/fmt --check` across the whole
workspace, plus `pnpm nx run-many -t build,test,lint,fmt` for both projects — all green. Test
counts: `aikill-core` 24 (up from 21, +3 fixture-based scanner tests), `aikill` binary 82 unit +
10 snapshot = 92 (up from 72, +10 snapshot tests — no new unit tests, this ticket added no new
`AppState`/rendering logic), `aikill` integration (`tests/cli.rs`) 3 (new). Every new test passed
on first write with no assertion adjustments needed. Nothing committed — left for the user to
review, same precedent as every ticket since [Wire all 20 scanner adapters into the CLI
scan](33-wire-all-adapters-into-cli.md).

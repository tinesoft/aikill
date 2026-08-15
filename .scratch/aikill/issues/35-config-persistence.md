Type: task
Status: resolved

## Question

Implement `~/.aikill/config.toml` persistence in the `aikill` binary crate, per [Config
schema](11-config-schema.md)'s decisions:

- A `Config` struct (module `crates/aikill/src/config.rs`, per the map's Notes crate split) with
  `[ui]` (`theme: Dark | Light`, `accent: Indigo | Teal | Amber`), `keep_list: Vec<String>`
  (gitignore-style globs relative to `$HOME`, empty by default), and `project_scan_roots: Vec<{
  path: PathBuf, depth: u32 }>`.
- Written with defaults + explanatory comments on first run if the file doesn't exist; loaded
  (and re-saved) whenever `[ui]` changes via the `t`/`T` theme/accent toggles once the TUI exists —
  this ticket only needs the load/save/default-scaffold primitives, not the toggle wiring itself
  (that's [Model layer: AppState + event loop skeleton](38-model-layer-appstate.md)'s job).
- `keep_list` glob matching applied as a post-adapter override that forces `Risk::Keep` on any
  `Target` whose path matches, per Config schema's decision — this is where that override actually
  gets implemented (a plain function over `Vec<Target>`, callable from both the headless CLI path
  and the future interactive one).
- Missing file → in-memory defaults, no error. Corrupt/unparseable TOML → treated like the
  trash index's documented failure mode ([Trash/restore mechanics](12-trash-restore-mechanics.md))
  unless this ticket finds a reason to diverge: back up to `.bak`, fall back to defaults, surface a
  one-line notice rather than erroring the whole run.

`--config <path>` (from [CLI & headless surface](10-cli-headless-surface.md)) should be able to
override the config file location — expose the load function so [CLI headless surface:
implement flags & restore subcommand](37-cli-headless-execution.md) can pass a path through, but
wiring the actual `--config` flag is that ticket's job, not this one's.

Verify with unit tests (missing file, first-run scaffold, round-trip load/save, corrupt-file
fallback, keep-list glob matching against a few `Target` fixtures) plus `cargo build/test/clippy -D
warnings/fmt --check` and the full Nx workspace.

## Answer

Implemented `crates/aikill/src/config.rs` exactly per [Config schema](11-config-schema.md)'s
decisions:

- `Config { ui: Ui, keep_list: Vec<String>, project_scan_roots: Vec<ProjectScanRoot> }`, `Ui {
  theme: Theme, accent: Accent }`, `ProjectScanRoot { path: PathBuf, depth: u32 }` — all
  `Serialize`/`Deserialize`, `Theme`/`Accent` as enums with `#[default]` variants (`Dark`/`Indigo`)
  per clippy's `derivable_impls` lint, which fired on an initial hand-written `impl Default` and
  was fixed by deriving instead.
- `DEFAULT_CONFIG_TOML`: a raw string constant holding the exact scaffold from Config schema's
  Answer (comments included) — not a serialized `Config::default()`, since `toml`'s serializer
  can't emit prose comments. `Config::default()` itself parses this constant, so the in-memory
  default and the first-run file scaffold can never drift apart.
- `load_or_init(path) -> LoadResult { config, notice: Option<String> }`: missing file → scaffold
  written, defaults returned, no notice. Corrupt file → renamed to `<path>.toml.bak`, a fresh
  scaffold written in its place, defaults returned, with a notice describing what happened (mirrors
  the failure-mode shape [Trash/restore mechanics](12-trash-restore-mechanics.md) already committed
  to for `index.json`). Any other read/write I/O error also degrades to defaults plus a notice —
  never a hard error, per the ticket's requirement.
- `Config::save(path)`: plain `toml::to_string_pretty` round-trip, no comment preservation — matches
  Config schema's note that only `[ui]` gets rewritten by the app itself and needs no
  comment-clobbering writer.
- `default_path(home) -> PathBuf` (`home/.aikill/config.toml`) and `apply_keep_list(targets, home,
  patterns) -> Vec<Target>` (forces `Risk::Keep` on any target whose `$HOME`-relative,
  forward-slash-joined path matches a `globset` pattern; a malformed pattern skips the override
  rather than erroring the run) are both exposed as plain functions so [CLI headless surface:
  implement flags & restore subcommand](37-cli-headless-execution.md) and [Model layer: AppState +
  event loop skeleton](38-model-layer-appstate.md) can call them without re-deriving this logic.

Added `globset`, `serde` (derive), and `toml` to `crates/aikill/Cargo.toml`. `mod config;` is
wired into `main.rs` under `#[allow(dead_code)]` — nothing calls these functions yet, by design;
the `--config` flag and `t`/`T` toggle wiring are tickets 37 and 38's job.

8 new unit tests (missing-file scaffold, round-trip save/load, corrupt-file backup +
reset, `default_path`, keep-list match/no-match/empty/invalid-pattern) all pass. `cargo
build/test/clippy --all-targets -D warnings/fmt --check` and the full `pnpm nx run-many -t
build,test,lint,fmt` (8/8 targets, 2 projects) all pass. Nothing committed — left for the user to
review.

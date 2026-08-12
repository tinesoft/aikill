Type: task
Status: resolved

## Question

Scaffold the Nx workspace for aikill, mirroring [tinesoft/spectatui](https://github.com/tinesoft/spectatui)
(`develop` branch) as closely as sensibly possible (see the map's Notes for the exact template
details already researched: pnpm + Nx + `@monodon/rust`, husky/commitlint/lint-staged, `nx.json`
fixed-release config, crate split).

Concretely, done when:

- pnpm workspace + `nx.json` (fixed-release, `@monodon/rust` plugin, targets `crates/*`) exist.
- Two crates exist and build: `aikill-core` (empty lib for now) and `aikill` (binary crate with a
  `main.rs` that at least parses `--version`/`--help` via whatever CLI-arg crate is chosen —
  finalizing the full flag surface is a separate ticket; this just needs the crate to exist and
  build/run).
- husky + commitlint + lint-staged wired for conventional-commit-gated commits, matching
  spectatui's `commitlint.config.mjs` pattern.
- `pnpm nx run-many -t build/test/lint/fmt` all run successfully (even if trivially, on the
  near-empty crates).
- `package.json` name is `aikill` (not `spectatui`-style `private: true` placeholder — decide the
  real top-level package name here, since it's the npm entry point users will eventually
  `npx aikill` against).
- A root `README.md` stub and `LICENSE` exist (copy spectatui's license type unless the user
  specifies otherwise when this ticket is worked).

This ticket does **not** include CI/release workflows (ticket "CI/release pipeline build-out",
currently fog — waits on this ticket + the npm-packaging ticket) or any scanner/UI code (fog,
waits on the path-detection research + orphan-detection + CLI-surface tickets).

## Answer

Scaffolded directly (AFK — no decision needed a human). The local machine had neither pnpm nor a
Rust toolchain installed; both were set up first (pnpm via `npm install -g pnpm` — `corepack`'s
shim was broken on this Node build; Rust via `rustup`, stable 1.97.1).

Mirrors [tinesoft/spectatui](https://github.com/tinesoft/spectatui) (`develop` branch) exactly
where the map's Notes specify: pnpm + Nx + `@monodon/rust` (including its known
`patches/@monodon__rust@3.0.0.patch` for `nx release`'s publish/version-actions steps — copied now
even though release isn't wired up yet, so the release-pipeline ticket doesn't have to
rediscover it), `nx.json` fixed-release config (`projects: crates/*`), husky + commitlint +
lint-staged, `.editorconfig`/`.prettierrc`/`.prettierignore`/`.nxignore`/`.cargo/config.toml`.

Crate split per the map's Notes: `aikill-core` (empty lib, `crates/aikill-core`) + `aikill`
(binary, `crates/aikill`, depends on `aikill-core` via path). `aikill`'s `main.rs` uses `clap`
(derive, matching spectatui's choice) purely for `--version`/`--help` — verified directly:
`aikill --version` → `aikill 0.1.0`, `aikill --help` prints usage. No scanner/UI code, per scope.

Calls made beyond the checklist:
- **`package.json`**: name `aikill`, kept `"private": true` for now (this workspace-root manifest
  has no `bin`/`files` and isn't itself publishable yet — the npm-packaging ticket owns whether the
  real npx entry point is this package or a separate one under a packages/ dir).
- **No `nxCloudId`**: spectatui's is tied to their own Nx Cloud account; aikill needs its own
  signup, which is a human action, not scaffolded here. Nx works fine locally without it, just no
  distributed caching yet.
- **No `repository`/`homepage` fields** in `Cargo.toml`/`package.json`: no GitHub remote exists for
  this repo yet (`git remote -v` is empty) — didn't want to fabricate a URL. Fill in once a real
  repo exists (the release-pipeline ticket will need one anyway to push GitHub Releases).
- Crate `version`s start at `0.1.0` (spectatui's are already at `1.0.1`, a mature project); root
  `package.json` version `0.0.0` matches spectatui's pattern (`nx release`'s `projects: crates/*`
  never versions the root JS manifest).

Verified: `pnpm install` succeeds (hooks wired — `core.hooksPath` → `.husky/_`), and
`pnpm nx run-many -t build/test/lint/fmt` all pass across both crates (clippy clean with
`-D warnings`, `cargo fmt --check` clean, 0 tests as expected on empty crates). Nothing committed —
left for the user to review and commit.



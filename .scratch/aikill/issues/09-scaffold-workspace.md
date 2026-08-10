Type: task
Status: open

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


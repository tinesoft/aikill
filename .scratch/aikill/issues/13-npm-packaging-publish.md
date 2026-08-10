Type: grilling
Status: open

## Question

Design the npm-packaging side of the release pipeline — the piece that doesn't exist in the
spectatui template and has to be added net-new (per the map's Notes: spectatui only publishes to
crates.io; aikill also needs `npx aikill` to work).

Nail down, following the researched `optionalDependencies` pattern (per-platform packages + a thin
main package + Node shim, no required `postinstall`):

- Package names: main package `aikill` (per the earlier charting decision), platform packages —
  confirm naming convention (e.g. `aikill-darwin-arm64`, `aikill-linux-x64-gnu`,
  `aikill-win32-x64-msvc`, matching the 5 build-matrix targets already fixed in the map's Notes).
- Shim script: what the main package's `bin/aikill` does — locate the installed platform package's
  binary, exec it forwarding argv/stdio/exit code.
- Version sync: how npm package versions stay in lockstep with the `nx release` (fixed,
  conventional-commits) version already driving the Cargo crates — same fixed-release group, or a
  separate `nx release` group for the npm packages?
- Where in the release pipeline the npm-publish job slots in relative to spectatui's existing
  stages (test → version → build matrix → attest → upload → crates.io publish) — almost certainly
  a new parallel/sequential step after the build matrix, since it needs the built binaries.
- Auth: `NPM_TOKEN` secret alongside the existing `CARGO_REGISTRY_TOKEN`/`GITHUB_TOKEN`.

Use `/grilling` to work through this with the user; use `/domain-modeling` if new terminology
surfaces. This ticket's resolution is what unblocks the (currently fog) CI/release pipeline
build-out.

## Answer


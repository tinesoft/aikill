Type: grilling
Status: resolved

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

**Package names** — five platform packages, flat and unscoped (not `@aikill/*`-scoped — that would
require claiming and administering an npm org for no benefit, since there's no wider package family
under `aikill` beyond these shims), matching the five build-matrix targets already fixed in the
map's Notes: `aikill-darwin-arm64`, `aikill-darwin-x64`, `aikill-linux-x64-gnu`,
`aikill-linux-arm64-gnu`, `aikill-win32-x64-msvc`. Main package stays `aikill`. Verified all names
and the `@aikill` scope are unclaimed on the npm registry as of this ticket. Each platform package's
`package.json` sets `os`/`cpu` fields so npm's installer itself skips the non-matching ones — no
`postinstall` script needed, matching the researched `optionalDependencies` pattern.

**Shim** (`aikill`'s `bin/aikill`) — `require.resolve()`s whichever single platform package npm
actually installed (only one ever matches `os`/`cpu`), locates its binary path, `spawn()`s it
forwarding argv/stdio/exit code (spawn, not `require()`, since it's a native binary — mirrors
turbo's approach rather than esbuild/`@next/swc`'s otherwise-identical but scoped pattern). If
`require.resolve()` finds nothing (platform genuinely unsupported), the shim fails fast with a clear
error pointing at `cargo install aikill` — no automatic `cargo install` fallback in v1, since
silently kicking off a multi-minute, network- and toolchain-dependent compile from inside a tool
meant to feel instant (`npx aikill`) is a surprising failure mode with no progress UI. Can graduate
to a real ticket if unsupported-platform reports come in.

**Version sync** — confirmed via research against Nx's own `nrwl/release-js-and-rust` example and
`@monodon/rust` v3.0.0's source: a single Nx fixed release group *can* mix Rust and npm projects at
one version (Nx dispatches per-project versioning by ecosystem automatically), so there's no
technical barrier to adding the platform packages as real Nx projects. Chose not to anyway:
`nx.json`'s `release.projects` stays exactly `["crates/*"]`. The platform packages have no
`build`/`test`/`lint` targets and no source to version-diff — they're pure release-time artifacts (a
templated `package.json` + a copied-in binary), so making them fake Nx projects just to borrow the
fixed-group version bump would add project-graph noise for no benefit. Instead the npm-publish CI
job calls Nx's programmatic `releaseVersion()` API (confirmed as the idiomatic mechanism — Nx has no
`--print` flag or env var for this) to get the just-computed version, then templates each platform
package's `package.json` to that version, copies in its binary, and `npm publish`s it directly.

**Pipeline placement** — a new `npm-publish` job runs parallel to the existing crates.io-publish
job: both depend on `build matrix → attest → upload`, neither depends on the other, so there's no
reason to serialize them.

**Auth** — `NPM_TOKEN` repo secret (an npm "Automation" token, which bypasses CI 2FA prompts — the
standard choice for this exact use case) alongside the existing
`CARGO_REGISTRY_TOKEN`/`GITHUB_TOKEN`. Provisioning it (claiming the `aikill` name/account,
generating the token, adding the GitHub secret) is
[Provision npm publishing access](28-provision-npm-token.md), not decided further here.

This fully resolves the ticket. Graduates the "CI/release pipeline build-out" fog into
[CI/release pipeline build-out](27-ci-release-pipeline.md).


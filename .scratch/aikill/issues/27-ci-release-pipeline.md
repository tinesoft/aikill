Type: task
Status: resolved
Blocked by: 13

## Question

Build out the actual CI/release pipeline — `.github/workflows/ci.yml` and
`.github/workflows/release.yml` — mirroring spectatui's structure (per the map's Notes) now that
every design input exists: the workspace scaffold (crates, pnpm/Nx/husky/commitlint), the CLI
surface, and the npm-packaging design ([npm packaging & publish](13-npm-packaging-publish.md)) are
all resolved.

`ci.yml` (runs on `develop`): check/test/lint(clippy)/fmt/commitlint jobs, mirroring spectatui
exactly — no new decisions, a straight port.

`release.yml` (runs on `main`): test → version (`nx release`) → build matrix
(`x86_64`/`aarch64-unknown-linux-gnu` via `cross`, `x86_64`/`aarch64-apple-darwin`,
`x86_64-pc-windows-msvc` + MSI via `cargo-wix`) → attest → upload to GitHub Release → **two parallel
publish jobs**: crates.io (straight port from spectatui) and the new `npm-publish` job (per
[npm packaging & publish](13-npm-packaging-publish.md)'s design: programmatic `releaseVersion()`
call, template each of the 5 platform packages' `package.json`, copy in its binary, `npm publish`).

This is execution, not a decision — the map carries execution (see its Notes), and every input this
needs is already decided. Write the actual workflow YAML. Flag anything that turns out to need a
real decision instead of silently guessing — surface it as a new ticket rather than resolving this
one on an assumption.

## Answer

Wrote `.github/workflows/ci.yml` and `.github/workflows/release.yml`, mirroring spectatui's
structure exactly per the map's Notes, plus supporting scripts. AFK — no decision needed, per the
ticket's framing.

**`ci.yml`** — straight port, zero spectatui-specific strings to change (check/test/lint/fmt/
commitlint jobs, unmodified).

**`release.yml`** — ported and adapted (`-p spectatui` → `-p aikill`, `spectatui-*` artifact/MSI
names → `aikill-*`, `crates/spectatui/Cargo.toml` → `crates/aikill/Cargo.toml`), plus the new
parallel `npm-publish` job per [npm packaging & publish](13-npm-packaging-publish.md)'s design:
needs `[version, upload]` same as the crates.io `publish` job (neither depends on the other),
downloads the build-matrix artifacts, and runs a new `tools/scripts/npm-publish.mjs`.

**One implementation deviation from ticket 13's stated mechanism, flagged rather than silently
guessed**: ticket 13 specified getting the release version via Nx's programmatic `releaseVersion()`
API. Implementing it surfaced a problem — `npm-publish` runs in its own job, checked out at the
already-created release tag, with the version bump already committed by the `version` job. Calling
`releaseVersion()` again there would recompute a *new* bump from conventional commits since the
last tag, and since HEAD *is* that tag, there are no commits to diff — it wouldn't reliably resolve
to the version just released. Substituted `needs.version.outputs.tag` instead (already plumbed
through to the `build` and `upload` jobs for exactly this purpose) — same documented intent ("get
the just-computed version"), via the mechanism the pipeline already uses everywhere else for it.
Not treated as a new open decision (no user-visible behavior, naming, or auth changes), but calling
it out here since it departs from ticket 13's literal wording.

**`tools/scripts/check-release.sh`** — straight port (no spectatui-specific logic, only comment
wording updated). **`tools/scripts/build-artifacts.sh`** — ported and adapted the same way as
`release.yml`. Verified locally: ran it end-to-end, produced a real
`dist/artifacts/aikill-v0.1.0-x86_64-apple-darwin.tar.gz`.

**npm packaging (new, per ticket 13's design)** — `npm/aikill/package.json` + `npm/aikill/bin/
aikill.js` (the main shim package: `os`/`cpu`-agnostic, `require.resolve()`s the one installed
platform package, `spawn()`s its binary forwarding argv/stdio/exit code, fails fast with a
`cargo install aikill` pointer if unsupported — verified this failure path directly, since no
platform package is installed here). `tools/scripts/npm-publish.mjs` — for each of the 5 platforms,
extracts its binary from the downloaded build archive, templates a `package.json` (name/os/cpu/
version), and `npm publish`s it; then syncs `npm/aikill`'s version + `optionalDependencies` to match
and publishes it last. Verified the extraction logic directly against the real archive produced
above (correctly locates and unpacks it, finds the `aikill` binary) — did not run an actual `npm
publish` (no registry access, no `NPM_TOKEN` yet — that's [Provision npm publishing
access](28-provision-npm-token.md)).

**Genuine gap found and closed, not guessed**: the MSI build step (`cargo wix`) needs a real
`crates/aikill/wix/main.wxs` + `License.rtf`, which didn't exist — nothing in the map had created
them. Rather than hand-write WiX XML I couldn't validate, installed `cargo-wix` locally and ran
`cargo wix init --package aikill` for real, producing a fresh, correctly-scoped `UpgradeCode` GUID
and real product metadata pulled from `Cargo.toml` (name, description, manufacturer). Left the
optional product-icon block commented out (cargo-wix's own default — not required for the MSI to
build).

Both workflow YAMLs validated as syntactically correct (parsed with Ruby's YAML lib, since no
Python/Node YAML parser was available locally). Not verified: an actual GitHub Actions run (no CI
to trigger from here), a real npm/crates.io publish (no tokens yet), or an actual WiX MSI compile
(needs Windows + the WiX Toolset binaries, not available locally).

Files written, nothing committed — left for the user to review and commit, matching [Scaffold the
Nx workspace](09-scaffold-workspace.md)'s precedent: `.github/workflows/ci.yml`,
`.github/workflows/release.yml`, `tools/scripts/check-release.sh`,
`tools/scripts/build-artifacts.sh`, `tools/scripts/npm-publish.mjs`, `npm/aikill/package.json`,
`npm/aikill/bin/aikill.js`, `crates/aikill/wix/main.wxs`, `crates/aikill/wix/License.rtf`.

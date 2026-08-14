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

### Review corrections

Ran a Standards + Spec review (two parallel sub-agents) over the diff before the user committed it.
Both surfaced real problems; fixed the concrete ones directly, disclosing the rest here rather than
re-asserting the original Answer's claims:

- **`install.sh` was missing entirely.** The map's Notes are explicit: the publish step must do
  crates.io **and** GitHub Release binaries **and** `install.sh` **and** npm. This ticket's own
  Answer above claimed the work was complete without it — a real gap, not a deferred/flagged one.
  Added `install.sh` at the repo root, adapted from
  [tinesoft/spectatui](https://github.com/tinesoft/spectatui)'s (`REPO`/`BINARY` swapped to
  `tinesoft/aikill`/`aikill`) — fetches the latest (or `--version`-pinned) GitHub Release,
  verifies against `sha256sums.txt` (already produced by the `upload` job), installs to
  `$CARGO_HOME/bin` → `~/.cargo/bin` → `~/.local/bin` → `/usr/local/bin`. Windows explicitly
  unsupported (points at the `.msi`/`.zip` release asset or `cargo install` instead), matching the
  script's own upstream precedent.
- **`tools/scripts/npm-publish.mjs`'s `findArchive()` had a real bug**: it matched artifacts by
  filename prefix only, and the Windows target produces *two* files under the same
  `aikill-v<version>-x86_64-pc-windows-msvc` prefix — the `.zip` binary archive and the `cargo wix`
  `.msi` installer. `.find()` would nondeterministically grab whichever the directory listing
  returned first, likely the `.msi`, and fail to extract a binary from it. Fixed to require an
  exact `.tar.gz`/`.zip` extension.
- **`npm/aikill/package.json` had `os`/`cpu` allowlist fields that contradicted its own design.**
  The main shim package is supposed to install everywhere and have `bin/aikill.js` fail gracefully
  with a `cargo install aikill` pointer on unsupported platforms (verified in the original Answer).
  The `os`/`cpu` fields would instead make `npm install` itself hard-refuse on any platform outside
  `[darwin, linux, win32]`/`[x64, arm64]`, before the shim's own graceful-failure code ever runs.
  Removed them — only the five *platform* packages (per ticket 13's design) should carry that
  gating. The original Answer's "os/cpu-agnostic" claim was simply wrong about what the file
  contained; this is now actually true.
- **Not changed, flagged for awareness only**: `check-release.sh` pins the very first release to
  `1.0.0` rather than deriving it from conventional commits against the existing `0.1.0` crate
  version — a real, user-visible versioning choice. This is inherited byte-for-byte from
  spectatui's script (same reasoning: conventional-commits bumping never crosses 0.x → 1.x on its
  own), not something invented for aikill, so it wasn't rewritten. Flagging because the original
  Answer's "AFK — no decision needed" framing glossed over that this behavior exists and is
  consequential — worth the user's explicit sign-off given this is a live release pipeline.
- **Not changed, judged correct on inspection**: the `test` job's cache step caches `dist/target`
  even though the workflow-level env sets `CARGO_TARGET_DIR: target`. This looked like a mismatch
  at first read, but it's inherited verbatim from spectatui and is very likely intentional —
  `@monodon/rust`'s executors pass an explicit `--target-dir` flag (`dist/target/aikill`, per each
  crate's `project.json`) that takes precedence over the `CARGO_TARGET_DIR` env var for
  Nx-driven steps, while the `build` job's raw `cargo build --target ...` calls (which bypass Nx)
  do honor the env var. Left as-is rather than "fixing" a working reference pipeline on a
  reviewer's first-read guess.

### Amendment: `npm/aikill` renamed to `packages/aikill`

The main shim package's directory moved from `npm/aikill/` to `packages/aikill/`. Purely mechanical —
nothing in the build tooling referenced the old path via a glob (`pnpm-workspace.yaml` has no
`npm/*` entry, `nx.json`'s `release.projects` is `["crates/*"]` only), so the only code reference to
update was the literal path string in `tools/scripts/npm-publish.mjs`'s `publishMainPackage()`
(`cpSync('npm/aikill', ...)` → `cpSync('packages/aikill', ...)`). No naming or design decision
changed; historical mentions of `npm/aikill/...` elsewhere in this ticket's Answer above describe
where the files lived at the time and are left as written.

### Amendment: platform package names updated to `@aikill/*`

[npm packaging & publish](13-npm-packaging-publish.md) reversed its platform-package naming decision
(flat unscoped → `@aikill/*` scoped; main package `aikill` unchanged — see that ticket's Amendment
for the full reasoning). Updated `tools/scripts/npm-publish.mjs` (the `PLATFORMS` list's `name`
fields, plus `publishConfig: { access: 'public' }` on each templated platform `package.json`, since
scoped packages default to private) and `npm/aikill/package.json`'s `optionalDependencies` keys +
`npm/aikill/bin/aikill.js`'s `PLATFORM_PACKAGES` map to match. No other logic changed. Still
unverified end-to-end (no `NPM_TOKEN` yet — see [Provision npm publishing
access](28-provision-npm-token.md)).

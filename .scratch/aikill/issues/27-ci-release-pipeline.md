Type: task
Status: open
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

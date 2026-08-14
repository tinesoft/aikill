Type: task
Status: resolved
Blocked by: 13

## Question

Provision real npm publishing access for `aikill`, per
[npm packaging & publish](13-npm-packaging-publish.md)'s Auth decision:

- Create/claim the `aikill` account or org on npmjs.com (name confirmed unclaimed as of that
  ticket).
- Generate an npm "Automation" token (bypasses 2FA prompts — the standard choice for CI
  publishing).
- Add it to the repo's GitHub Actions secrets as `NPM_TOKEN`, alongside the existing
  `CARGO_REGISTRY_TOKEN`/`GITHUB_TOKEN`.

**Amendment**: ticket 13 reversed its platform-package naming to `@aikill/*`-scoped (main package
`aikill` stays unscoped). No npm Organization is needed for this — claiming the npm **username**
`aikill` in Stage 1 below automatically reserves the `@aikill` scope too, and publishing public
packages under it is free. The provisioning steps below are otherwise unchanged; the wizard script
(`.scratch/aikill/scripts/provision-npm-token.sh`) has been updated to reflect this.

This is manual work only the human can do (npm account/org creation, token generation) — HITL. Use
the `/wizard` skill to walk through the npmjs.com dashboard steps precisely once picked up.

The answer should record what was done and the resulting facts (secret name added, npm account/org
name used) — not needed to build the workflow YAML in
[CI/release pipeline build-out](27-ci-release-pipeline.md), but needed before that pipeline can
actually execute a real publish.

## Answer

Ran `.scratch/aikill/scripts/provision-npm-token.sh` (the generated `/wizard`) interactively.

- **npm personal account**: `tinesoft` (an existing account — not a fresh `aikill` signup, which
  the wizard's Stage 1 assumed; it failed to capture this since the human already had an identity
  and the wizard didn't prompt for "existing username differs from `aikill`" as a branch). Main
  package name `aikill` confirmed still unclaimed on the registry.
- **`@aikill` scope**: does **not** auto-belong to `tinesoft`. Claimed by creating an npm
  **Organization** named `aikill` (free tier, public packages), with `tinesoft` as owner — done by
  the human outside the wizard, after the gap was caught. See
  [npm packaging & publish](13-npm-packaging-publish.md)'s Amendment 2 for the full writeup; that
  ticket's "no Organization required" reasoning held only for the fresh-`aikill`-account case.
- **Token**: an npm Automation token was generated and pasted into the wizard.
- **GitHub secret**: `NPM_TOKEN` was set successfully via `gh secret set` (repo has a working `gh`
  auth session and remote) — visible in the wizard's `finish` summary (`✓ set GitHub secret
  NPM_TOKEN`).

**Known wizard bug, not re-run**: Stage 1's `ask NPM_USERNAME` captured an empty value (visible in
Stage 3's broken `https://www.npmjs.com/settings//tokens` URL and the blank final summary line),
even though the token step itself worked. Root cause not diagnosed — didn't block the outcome since
the token/secret steps don't actually depend on `$NPM_USERNAME` being correct, only the
Stage-3-URL and the closing "for the record" printout, both cosmetic. Not worth fixing since this
wizard is one-shot, throwaway per `/wizard`'s own convention — noted here only so a future re-run
(e.g. rotating the token) isn't surprised by it.

Provisioning is complete: `aikill` (npm org, scope `@aikill`) and `tinesoft` (owning account) exist,
`NPM_TOKEN` is live in GitHub Actions secrets. [CI/release pipeline build-out](27-ci-release-pipeline.md)
can now execute a real publish.

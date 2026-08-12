Type: task
Status: open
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

This is manual work only the human can do (npm account/org creation, token generation) — HITL. Use
the `/wizard` skill to walk through the npmjs.com dashboard steps precisely once picked up.

The answer should record what was done and the resulting facts (secret name added, npm account/org
name used) — not needed to build the workflow YAML in
[CI/release pipeline build-out](27-ci-release-pipeline.md), but needed before that pipeline can
actually execute a real publish.

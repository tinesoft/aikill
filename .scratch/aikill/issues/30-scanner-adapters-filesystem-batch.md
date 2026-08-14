Type: task
Blocked by: 29

## Question

Implement `AgentAdapter` for the remaining 10 filesystem-walk agents, following Claude Code's
reference adapter from [Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md)
— Codex, Gemini CLI, Aider, Continue, Amp, RovoDev, Devin, Junie, Factory Droid, Qwen. Each
agent's paths, `Risk` classification, and orphan-detection signal are already fully specified in
that agent's own path-detection ticket (02, 05, 06, 07, 15, 23, 21, 20, 22, 25 respectively); this
is a mechanical port to the trait shape, not new research.

Devin's adapter additionally implements the adapter-internal `devin-cli` ownership-verification
check (content-sniffing `~/.config/devin/config.json` to confirm it's Cognition's tool, not the
unrelated third-party PyPI package at the same path) — see
[Scanner: AgentAdapter trait + 3 reference adapters](29-scanner-adapter-trait.md)'s notes on why
this isn't a trait-level hook.

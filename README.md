<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/images/aikill-tagline-dark.svg">
  <img alt="aikill — scan, size, triage, and safely delete leftover AI agent state" src="assets/images/aikill-tagline.svg" width="600">
</picture>

[![CI](https://github.com/tinesoft/aikill/actions/workflows/ci.yml/badge.svg)](https://github.com/tinesoft/aikill/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Crates.io](https://img.shields.io/crates/v/aikill.svg)](https://crates.io/crates/aikill)

</div>

Scan, size, triage, and safely delete leftover state from AI coding agents (Claude Code, Codex, GitHub Copilot, Cursor, Gemini CLI, Aider, Continue, Windsurf, and 12 more) — what [`npkill`](https://github.com/voidcosmos/npkill) does for `node_modules`.

```sh
npx aikill
```

---

<div align="center">

![aikill demo](assets/images/aikill-demo.gif)
<br><em>💡Tip: I recommend installing and using [Jetbrains Mono](https://github.com/jetbrains/jetbrainsmono) font for a nice looking terminal as seen above</em>

</div>

---

## ✨ Features

- 🕵️ **20-agent scanner** — Claude Code, Codex, Copilot, Cursor, Gemini CLI, Aider, Continue, Windsurf, Amp, Cline, Zed, Goose, opencode, Junie, Devin, Factory Droid, RovoDev, Kilo Code, Qwen Code, Trae
- 📊 **Five views** — Scanner (npkill-style flat list), Agent split, Path tree, Overview (dashboard), Triage (found-only agent cards) — switch with `1`–`5`
- 🛡️ **Safe/Review/Keep risk model** — each agent's own adapter decides what's regenerable vs. worth a second look vs. live config that's never deleted without `--force`
- 🧭 **Orphan detection** — flags targets whose owning project no longer exists on disk, where the agent's own state makes that determinable
- 🗑️ **Trash & restore** — deletions move to `~/.aikill/trash` with a 7-day retention window and `aikill restore`, not straight to permanent deletion
- 🤖 **Headless CLI** — `--safe`/`--older-than`/`--agent`/`--json` selection and scripting, no TUI required
- ⚙️ **Config persistence** — `~/.aikill/config.toml` for theme/accent, a keep-list of never-delete path patterns, and extra project scan roots
- 🌓 **Dark & light themes**, cycling accent palette, mouse support
- 🌐 **Cross-platform** — Linux, macOS, and Windows (x86_64 & aarch64)

---

## 📦 Installation

<details>
<summary><strong>Linux / macOS</strong></summary>

```sh
curl -fsSL https://raw.githubusercontent.com/tinesoft/aikill/main/install.sh | sh
```

Pass `--version` to pin a specific release, or `--to <dir>` to choose an install location:

```sh
curl -fsSL https://raw.githubusercontent.com/tinesoft/aikill/main/install.sh | sh -s -- --version 1.0.0
```

</details>

<details>
<summary><strong>Windows</strong></summary>

**Option 1 — MSI installer (recommended):**

Download `aikill-*-x86_64-pc-windows-msvc.msi` from the [Releases page](https://github.com/tinesoft/aikill/releases) and run it. The installer adds `aikill` to your system `PATH` automatically and appears in Add/Remove Programs for easy uninstall.

Silent install (no UI):

```powershell
msiexec /i aikill-*-x86_64-pc-windows-msvc.msi /quiet /norestart
```

**Option 2 — ZIP (manual):**

Download `aikill-*-x86_64-pc-windows-msvc.zip`, then in PowerShell:

```powershell
Expand-Archive aikill-*-x86_64-pc-windows-msvc.zip -DestinationPath aikill
Move-Item aikill\aikill.exe "$env:USERPROFILE\.cargo\bin\"
```

</details>

<details>
<summary><strong>GitHub Releases (all platforms)</strong></summary>

Download the pre-built binary for your platform from the [Releases page](https://github.com/tinesoft/aikill/releases), extract the archive, and place the binary on your `PATH`.

| Platform            | Archive                                     |
| ------------------- | ------------------------------------------- |
| Linux x86_64        | `aikill-*-x86_64-unknown-linux-gnu.tar.gz`  |
| Linux aarch64       | `aikill-*-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Intel         | `aikill-*-x86_64-apple-darwin.tar.gz`       |
| macOS Apple Silicon | `aikill-*-aarch64-apple-darwin.tar.gz`      |
| Windows x86_64      | `aikill-*-x86_64-pc-windows-msvc.zip`       |

</details>

<details>
<summary><strong>Verifying release provenance</strong></summary>

Every release binary carries a [GitHub Artifact Attestation](https://docs.github.com/en/actions/security-guides/using-artifact-attestations-to-establish-provenance-for-builds) proving it was built by this repo's `release.yml` workflow from the corresponding tagged commit. Verify a downloaded archive with the [GitHub CLI](https://cli.github.com/):

```sh
gh attestation verify aikill-v1.0.0-x86_64-unknown-linux-gnu.tar.gz --owner tinesoft
```

</details>

<details>
<summary><strong>Cargo (all platforms)</strong></summary>

```sh
cargo install aikill
```

</details>

<details>
<summary><strong>Build from source</strong></summary>

```sh
git clone https://github.com/tinesoft/aikill.git
cd aikill
cargo build --release -p aikill
# Binary is at: dist/target/aikill/release/aikill
```

</details>

---

## 🚀 Usage

Run with no flags to open the interactive TUI:

```sh
aikill
```

### Headless mode

Any of `--safe`/`--older-than`/`--agent`/`--json`/`--force`/`--purge`/`--yes` switches to headless, script-friendly mode. Omitting `--yes` prints a dry-run plan and exits `0` without deleting anything:

```
Usage: aikill [OPTIONS] [COMMAND]

Commands:
  restore  Restore items from ~/.aikill/trash

Options:
      --root <PATH>            Override the $HOME-equivalent base every adapter's fixed paths
                                hang off, plus where ~/.aikill/config.toml, ~/.aikill/trash and
                                ~/.aikill/index.json live. Global: works before or after `restore`
      --safe                   Restrict candidates to Risk::Safe
      --older-than <Nd|Nw|Ny>  Only include targets last used more than this long ago (e.g.
                                30d, 4w, 1y)
      --agent <AGENT>          Restrict to these agents (repeatable or comma-separated)
      --config <PATH>          Alternate config.toml path
      --yes                    Actually execute the plan (otherwise: dry-run plan, exit 0)
      --force                  Bypass the trash (permanent delete); widens deletion to
                                Risk::Review. Risk::Keep is never deletable
      --purge                  Alias for --force
      --json                   Dump JSON instead of human-formatted output
  -h, --help                   Print help
  -V, --version                Print version
```

```sh
# Dry-run plan of everything Safe and untouched for 30+ days
aikill --safe --older-than 30d

# Actually delete it (into the trash, restorable for 7 days)
aikill --safe --older-than 30d --yes

# Restrict to specific agents, scripting output
aikill --agent claude,codex --json
```

### Restoring

```sh
aikill restore --list              # what's in the trash
aikill restore <id> --yes          # restore one item
aikill restore --all --yes         # restore everything
```

### Key bindings (interactive TUI)

| Key                | Action                                                              |
| ------------------ | ------------------------------------------------------------------- |
| `1`–`5`            | switch view (Scanner / Agent split / Path tree / Overview / Triage) |
| `↑`/`↓` or `k`/`j` | move selection                                                      |
| `←`/`→` or `h`/`l` | previous / next agent (Agent split, Triage)                         |
| `space`            | mark / unmark the selected path                                     |
| `a`                | mark every path tagged safe                                         |
| `n`                | clear all marks                                                     |
| `d`                | open the delete confirmation                                        |
| `s`                | cycle sort field: size → age → agent                                |
| `S`                | flip sort direction                                                 |
| `/`                | inline filter                                                       |
| `r`                | rescan                                                              |
| `t`                | toggle dark / light theme                                           |
| `T`                | cycle accent                                                        |
| `?`                | help · `q` quit · `esc` closes any modal                            |

Mouse: every row, card, agent and stat is clickable. Full behavior and every screen's layout are documented in [`design/README.md`](design/README.md), the UX source of truth this app is built against; [`CONTEXT.md`](CONTEXT.md) documents the domain model (`Target`, `Risk`, `OrphanStatus`, `TrashItem`, …).

---

## ⭐️ Star History

<a href="https://www.star-history.com/?repos=tinesoft%2Faikill&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=tinesoft/aikill&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=tinesoft/aikill&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=tinesoft/aikill&type=date&legend=top-left" />
 </picture>
</a>

---

## 🤝 Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup, git workflow, and commit conventions.

---

## 📄 License

[MIT](LICENSE) © 2026 Tine Kondo

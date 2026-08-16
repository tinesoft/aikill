# Contributing to aikill

Thank you for your interest in contributing!

---

## Development setup

aikill uses a **devcontainer** to ensure a consistent, reproducible environment.

### Prerequisites

- [Docker](https://www.docker.com/)
- [VS Code](https://code.visualstudio.com/) with the [Dev Containers](https://marketplace.visualstudio.com/items?itemName=ms-vscode-remote.remote-containers) extension

### Getting started

1. Clone the repository:
    ```sh
    git clone https://github.com/tinesoft/aikill.git
    cd aikill
    ```
2. Open in VS Code and click **Reopen in Container** when prompted (or run `Dev Containers: Reopen in Container` from the command palette).
3. The container post-create script (`.devcontainer/post-create.sh`) runs automatically and installs pnpm dependencies (`pnpm install`).
4. The container includes **Rust 1.96.0** and all required tooling.

---

## Git workflow

This project follows a **develop-based git flow**:

| Branch        | Purpose                                              |
| ------------- | ---------------------------------------------------- |
| `main`        | Release-ready code only. Never commit directly.      |
| `develop`     | Integration branch. All feature branches merge here. |
| `feat/<name>` | New features, branched from `develop`.               |
| `fix/<name>`  | Bug fixes, branched from `develop`.                  |

### Typical workflow

```sh
git checkout develop
git pull
git checkout -b feat/my-feature

# ... make changes ...

git push -u origin feat/my-feature
# Open a PR targeting develop
```

Releases are cut by merging `develop` → `main` and running `pnpm release`.

---

## Commit conventions

Commits must follow [Conventional Commits](https://www.conventionalcommits.org/) — this is enforced automatically by [commitlint](https://commitlint.js.org/) via a git hook (husky).

### Format

```
<type>(<scope>): <short description>
```

### Allowed types

| Type       | When to use                                               |
| ---------- | --------------------------------------------------------- |
| `feat`     | A new feature                                             |
| `fix`      | A bug fix                                                 |
| `chore`    | Build process, dependencies, tooling                      |
| `docs`     | Documentation only changes                                |
| `refactor` | Code restructuring without behavior change                |
| `test`     | Adding or fixing tests                                    |
| `ci`       | CI/CD configuration changes                               |
| `perf`     | A performance improvement                                 |
| `style`    | Formatting/whitespace changes with no code meaning change |
| `build`    | Changes to the build system or external dependencies      |
| `revert`   | Reverts a previous commit                                 |

### Examples

```
feat(scanner): add opencode adapter
fix(trash): handle restore into a re-occupied path
docs(readme): document headless flag surface
```

---

## Building

```sh
# Via Nx (recommended)
pnpm nx build aikill

# Via cargo directly
cargo build -p aikill

# Release build
cargo build --release -p aikill
```

---

## Testing

```sh
# All crates via Nx
pnpm nx run-many -t test

# Via cargo
cargo test --workspace
```

---

## Linting

```sh
# Via Nx
pnpm nx run-many -t lint

# Via cargo directly
cargo clippy --workspace -- -D warnings

# Format check
cargo fmt --all -- --check
```

---

## Release process

Releases are managed by [Nx Release](https://nx.dev/features/manage-releases) with conventional commits:

```sh
# Preview what would change
pnpm release:dry

# Subsequent releases
pnpm release
git push && git push --tags
```

Pushing the tag triggers the GitHub Actions release workflow (`release.yml`), which cross-compiles
binaries for all platforms, attests them, uploads to the GitHub Release, and publishes to
crates.io **and** npm (via per-platform `@aikill/*` `optionalDependencies` packages, so
`npx aikill` works with no separate install step) — the npm-publish job is aikill's own addition
on top of the [spectatui](https://github.com/tinesoft/spectatui) template this pipeline mirrors.

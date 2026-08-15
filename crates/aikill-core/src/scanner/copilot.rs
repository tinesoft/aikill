//! VS-Code-fork-family adapter for **GitHub Copilot** — three real surfaces, not one: the VS
//! Code / Insiders extension (`github.copilot-chat`, standard `globalStorage`/`workspaceStorage`
//! plus a large versioned binary cache), the standalone **Copilot CLI** (`~/.copilot`, its own
//! session/permissions store), and JetBrains/other LSP-editor integrations sharing
//! `~/.config/github-copilot` (holds a live OAuth token).
//!
//! See `.scratch/aikill/issues/03-agent-path-copilot.md` for the full path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, workspace_orphan_status, AgentAdapter, ScanError};

pub struct CopilotAdapter;

const CLI_KEEP_ITEMS: &[&str] = &[
    "settings.json",
    "mcp-config.json",
    "lsp-config.json",
    "copilot-instructions.md",
    "instructions",
    "agents",
    "skills",
    "hooks",
    "extensions",
    "config.json",
    "mcp-oauth-config",
    "mcp-secrets",
];

const CLI_REVIEW_ITEMS: &[&str] = &["command-history-state", "permissions-config.json"];

const CLI_SAFE_ITEMS: &[&str] = &["session-store.db", "logs", "ide", "installed-plugins"];

/// VS Code extension's `globalStorage/github.copilot-chat/` items that are pure regenerable
/// cache — everything else in that dir is handled explicitly (session DB, embeddings caches are
/// folded into this list too since they carry no per-project signal).
const VSCODE_EXT_SAFE_ITEMS: &[&str] = &[
    "commandEmbeddings.json",
    "settingEmbeddings.json",
    "toolEmbeddingsCache.bin",
    "copilotCli",
    "ask-agent",
    "plan-agent",
    "explore-agent",
    "debugCommand",
    "api.json",
    "logContextRecordings",
    "copilot.cli.oldGlobalSessions.json",
];

impl AgentAdapter for CopilotAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Copilot
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        scan_cli(home, tx)?;
        scan_vscode_extension(home, tx)?;
        scan_jetbrains_lsp_home(home, tx)?;
        Ok(())
    }
}

fn scan_cli(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let root = std::env::var_os("COPILOT_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".copilot"));
    if !root.is_dir() {
        return Ok(());
    }

    for name in CLI_KEEP_ITEMS {
        emit_path(
            tx,
            root.join(name),
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "live Copilot CLI config/credentials",
        );
    }

    for name in CLI_REVIEW_ITEMS {
        emit_path(
            tx,
            root.join(name),
            Kind::Sessions,
            Risk::Review,
            OrphanStatus::NotApplicable,
            "Copilot CLI history/permission grants",
        );
    }

    for name in CLI_SAFE_ITEMS {
        emit_path(
            tx,
            root.join(name),
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable Copilot CLI cache/logs",
        );
    }

    let session_state = root.join("session-state");
    if let Ok(entries) = std::fs::read_dir(&session_state) {
        for entry in entries.filter_map(|e| e.ok()) {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let dir = entry.path();
            let orphaned = session_workspace_yaml_orphan_status(&dir.join("workspace.yaml"));
            emit_dir(
                tx,
                AgentId::Copilot,
                dir,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "Copilot CLI session transcript/checkpoints",
            );
        }
    }

    let cache_root = copilot_cli_cache_root(home);
    if cache_root.is_dir() {
        emit_dir(
            tx,
            AgentId::Copilot,
            cache_root,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "versioned Copilot CLI binary/package cache — biggest reclaim target, old versions accumulate",
        );
    }

    Ok(())
}

fn scan_vscode_extension(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    for app in ["Code", "Code - Insiders"] {
        let base = vscode_app_base(home, app);
        if !base.is_dir() {
            continue;
        }

        let ext_storage = base.join("User/globalStorage/github.copilot-chat");
        if ext_storage.is_dir() {
            for name in VSCODE_EXT_SAFE_ITEMS {
                emit_path(
                    tx,
                    ext_storage.join(name),
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Copilot Chat cache",
                );
            }

            let session_store = ext_storage.join("session-store.db");
            if session_store.is_file() {
                emit_file(
                    tx,
                    AgentId::Copilot,
                    session_store,
                    Kind::Sessions,
                    Risk::Review,
                    // Shared across every workspace in this VS Code profile — a single
                    // non-orphanable blob, same treatment as Cursor's shared state.vscdb.
                    OrphanStatus::NotApplicable,
                    "Copilot Chat session/conversation history (all workspaces)",
                );
            }
        }

        let workspace_storage = base.join("User/workspaceStorage");
        if let Ok(entries) = std::fs::read_dir(&workspace_storage) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let dir = entry.path();
                let chat_sessions = dir.join("chatSessions");
                if chat_sessions.is_dir() {
                    let orphaned = workspace_orphan_status(&dir);
                    emit_dir(
                        tx,
                        AgentId::Copilot,
                        chat_sessions,
                        Kind::Sessions,
                        Risk::Review,
                        orphaned,
                        "per-workspace Copilot Chat sessions",
                    );
                }
            }
        }
    }

    Ok(())
}

fn scan_jetbrains_lsp_home(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let root = jetbrains_lsp_home(home);
    if !root.is_dir() {
        return Ok(());
    }

    let apps_json = root.join("apps.json");
    if apps_json.is_file() {
        emit_file(
            tx,
            AgentId::Copilot,
            apps_json,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "live GitHub OAuth token — never delete without explicit confirmation",
        );
    }

    let versions_json = root.join("versions.json");
    if versions_json.is_file() {
        emit_file(
            tx,
            AgentId::Copilot,
            versions_json,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerated plugin-version pin",
        );
    }

    let intellij = root.join("intellij");
    if intellij.is_dir() {
        for name in [
            "global-copilot-instructions.md",
            "global-git-commit-instructions.md",
            "mcp.json",
        ] {
            emit_path(
                tx,
                intellij.join(name),
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "user-authored Copilot config",
            );
        }
        let sampling = intellij.join("sampling.json");
        if sampling.is_file() {
            emit_file(
                tx,
                AgentId::Copilot,
                sampling,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable telemetry-sampling config",
            );
        }
    }

    // Legacy macOS-observed IntelliJ DB, treated as Review pending confirmation it's unused.
    let legacy_db = root.join("copilot-intellij.db");
    if legacy_db.is_file() {
        emit_file(
            tx,
            AgentId::Copilot,
            legacy_db,
            Kind::Sessions,
            Risk::Review,
            OrphanStatus::NotApplicable,
            "legacy IntelliJ Copilot DB",
        );
    }

    // Per-product-code chat session dirs, e.g. `iu/{chat-sessions,chat-agent-sessions,chat-edit-sessions}`.
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.filter_map(|e| e.ok()) {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let product_dir = entry.path();
            if product_dir == intellij {
                continue;
            }
            for sub in ["chat-sessions", "chat-agent-sessions", "chat-edit-sessions"] {
                let sessions = product_dir.join(sub);
                if sessions.is_dir() {
                    emit_dir(
                        tx,
                        AgentId::Copilot,
                        sessions,
                        Kind::Sessions,
                        Risk::Review,
                        // No documented per-session project field for this store.
                        OrphanStatus::Unknown,
                        "per-IDE Copilot chat/agent/edit session transcripts",
                    );
                }
            }
        }
    }

    let project_context = project_context_cache_root(home);
    if project_context.is_dir() {
        emit_dir(
            tx,
            AgentId::Copilot,
            project_context,
            Kind::Cache,
            Risk::Safe,
            // Directory names are `basename+truncated-hash`, not resolvable back to a path.
            OrphanStatus::Unknown,
            "per-project embeddings/context index cache",
        );
    }

    Ok(())
}

fn emit_path(
    tx: &Sender<Target>,
    path: PathBuf,
    kind: Kind,
    risk: Risk,
    orphaned: OrphanStatus,
    note: &str,
) {
    if path.is_dir() {
        emit_dir(tx, AgentId::Copilot, path, kind, risk, orphaned, note);
    } else if path.is_file() {
        emit_file(tx, AgentId::Copilot, path, kind, risk, orphaned, note);
    }
}

/// `~/.copilot/session-state/<uuid>/workspace.yaml` is plain YAML; rather than pull in a YAML
/// parser for two fields, scan its lines directly for `cwd:`/`git_root:`.
fn session_workspace_yaml_orphan_status(workspace_yaml: &Path) -> OrphanStatus {
    let Ok(contents) = std::fs::read_to_string(workspace_yaml) else {
        return OrphanStatus::Unknown;
    };
    let mut cwd: Option<&str> = None;
    let mut git_root: Option<&str> = None;
    for line in contents.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("cwd:") {
            cwd = Some(value.trim().trim_matches('"'));
        } else if let Some(value) = line.strip_prefix("git_root:") {
            git_root = Some(value.trim().trim_matches('"'));
        }
    }
    let Some(path) = git_root.or(cwd) else {
        return OrphanStatus::Unknown;
    };
    if path.is_empty() {
        return OrphanStatus::Unknown;
    }
    if Path::new(path).exists() {
        OrphanStatus::NotOrphaned
    } else {
        OrphanStatus::Orphaned {
            confidence: Confidence::Confirmed,
        }
    }
}

#[cfg(target_os = "macos")]
fn vscode_app_base(home: &Path, app: &str) -> PathBuf {
    home.join(format!("Library/Application Support/{app}"))
}

#[cfg(target_os = "windows")]
fn vscode_app_base(home: &Path, app: &str) -> PathBuf {
    home.join(format!("AppData/Roaming/{app}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn vscode_app_base(home: &Path, app: &str) -> PathBuf {
    home.join(format!(".config/{app}"))
}

#[cfg(target_os = "macos")]
fn copilot_cli_cache_root(home: &Path) -> PathBuf {
    home.join("Library/Caches/copilot")
}

#[cfg(target_os = "windows")]
fn copilot_cli_cache_root(home: &Path) -> PathBuf {
    home.join("AppData/Local/copilot")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn copilot_cli_cache_root(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cache"))
        .join("copilot")
}

#[cfg(target_os = "windows")]
fn jetbrains_lsp_home(home: &Path) -> PathBuf {
    home.join("AppData/Local/github-copilot")
}

#[cfg(not(target_os = "windows"))]
fn jetbrains_lsp_home(home: &Path) -> PathBuf {
    home.join(".config/github-copilot")
}

#[cfg(target_os = "macos")]
fn project_context_cache_root(home: &Path) -> PathBuf {
    home.join("Library/Caches/github-copilot/project-context")
}

#[cfg(target_os = "windows")]
fn project_context_cache_root(home: &Path) -> PathBuf {
    home.join("AppData/Local/github-copilot/project-context")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn project_context_cache_root(home: &Path) -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cache"))
        .join("github-copilot/project-context")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_workspace_yaml_orphan_status_unknown_when_missing() {
        let path = std::env::temp_dir().join("aikill-copilot-test-missing/workspace.yaml");
        assert_eq!(
            session_workspace_yaml_orphan_status(&path),
            OrphanStatus::Unknown
        );
    }

    #[test]
    fn session_workspace_yaml_orphan_status_prefers_git_root_over_cwd() {
        let dir = std::env::temp_dir().join("aikill-copilot-test-yaml");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("workspace.yaml");
        std::fs::write(
            &path,
            "id: abc\ncwd: /definitely/does/not/exist/cwd\ngit_root: /definitely/does/not/exist/root\nbranch: main\n",
        )
        .unwrap();
        assert_eq!(
            session_workspace_yaml_orphan_status(&path),
            OrphanStatus::Orphaned {
                confidence: Confidence::Confirmed
            }
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

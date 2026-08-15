//! Agent-owned-SQLite-family adapter for **Kilo Code** — with a twist: it underwent a ground-up
//! rebuild in April 2026, so two storage eras coexist on disk for anyone who updated across it.
//! Both get their own scan pass; the migration doesn't appear to delete the legacy tree.
//!
//! See `.scratch/aikill/issues/24-agent-path-kilocode.md` for the full path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use rusqlite::{Connection, OpenFlags};

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct KilocodeAdapter;

const LEGACY_EXTENSION_ID: &str = "kilocode.kilo-code";

impl AgentAdapter for KilocodeAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Kilocode
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        scan_legacy_vscode(home, tx)?;
        scan_legacy_jetbrains(home, tx);
        scan_current_era(home, tx);
        Ok(())
    }
}

fn scan_legacy_vscode(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let vscode_base = vscode_base(home);
    let ext_storage = vscode_base.join(format!("User/globalStorage/{LEGACY_EXTENSION_ID}"));
    if !ext_storage.is_dir() {
        return Ok(());
    }

    let state_db = vscode_base.join("User/globalStorage/state.vscdb");
    let workspace_by_task_id = read_task_history_workspaces(&state_db);

    let tasks = ext_storage.join("tasks");
    if let Ok(entries) = std::fs::read_dir(&tasks) {
        for entry in entries.filter_map(|e| e.ok()) {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let dir = entry.path();
            let task_id = dir.file_name().and_then(|n| n.to_str());
            let orphaned = task_id
                .and_then(|id| workspace_by_task_id.get(id))
                .map(|workspace| {
                    if Path::new(workspace).exists() {
                        OrphanStatus::NotOrphaned
                    } else {
                        OrphanStatus::Orphaned {
                            confidence: Confidence::Confirmed,
                        }
                    }
                })
                .unwrap_or(OrphanStatus::Unknown);
            emit_dir(
                tx,
                AgentId::Kilocode,
                dir,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "legacy Kilo Code task transcript (api_conversation_history/ui_messages)",
            );
        }
    }

    Ok(())
}

/// Reads the shared VS Code `state.vscdb`'s `taskHistory` globalState key — a JSON array of
/// `{id, workspace, ...}` entries (Kilo names the field `workspace`, unlike Cline's
/// `cwdOnTaskInitialization`) — into a `taskId -> workspace` map.
fn read_task_history_workspaces(state_db: &Path) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let Ok(conn) = Connection::open_with_flags(state_db, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return map;
    };
    let Ok(raw) = conn.query_row(
        "SELECT value FROM ItemTable WHERE key = 'taskHistory'",
        [],
        |row| row.get::<_, String>(0),
    ) else {
        return map;
    };
    let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
        return map;
    };
    for entry in entries {
        let (Some(id), Some(workspace)) = (
            entry.get("id").and_then(|v| v.as_str()),
            entry.get("workspace").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        map.insert(id.to_string(), workspace.to_string());
    }
    map
}

fn scan_legacy_jetbrains(home: &Path, tx: &Sender<Target>) {
    let root = home.join(".kilocode");
    if !root.is_dir() {
        return;
    }

    for name in ["globalStorage", "workspaceStorage"] {
        let path = root.join(name);
        if path.is_dir() {
            emit_dir(
                tx,
                AgentId::Kilocode,
                path,
                Kind::Sessions,
                Risk::Review,
                // No documented per-item project field for the legacy JetBrains plugin's own
                // storage layout — unconfirmed, unlike the VS Code extension's taskHistory.
                OrphanStatus::Unknown,
                "legacy Kilo Code JetBrains plugin storage",
            );
        }
    }

    let secrets = root.join("secrets.json");
    if secrets.is_file() {
        emit_file(
            tx,
            AgentId::Kilocode,
            secrets,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "legacy Kilo Code JetBrains plaintext credentials",
        );
    }
}

fn scan_current_era(home: &Path, tx: &Sender<Target>) {
    let data_root = xdg_dir(home, "XDG_DATA_HOME", ".local/share").join("kilo");
    let config_root = xdg_dir(home, "XDG_CONFIG_HOME", ".config").join("kilo");
    let cache_root = xdg_dir(home, "XDG_CACHE_HOME", ".cache").join("kilo");
    let state_root = xdg_dir(home, "XDG_STATE_HOME", ".local/state").join("kilo");

    if data_root.is_dir() {
        for name in ["auth.json", "daemon.json"] {
            let path = data_root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Kilocode,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "Kilo credentials/daemon config, chmod 0600",
                );
            }
        }

        let db_path = data_root.join("kilo.db");
        if db_path.is_file() {
            emit_file(
                tx,
                AgentId::Kilocode,
                db_path,
                Kind::Sessions,
                Risk::Review,
                // Schema undocumented — no confirmed per-session workspace field, unlike the
                // legacy task store. A real gap, not a "not applicable" call.
                OrphanStatus::Unknown,
                "current-era SQLite source of truth for sessions/records (all projects)",
            );
        }

        let snapshot = data_root.join("snapshot");
        if snapshot.is_dir() {
            emit_dir(
                tx,
                AgentId::Kilocode,
                snapshot,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "detached git worktree checkpoints, self-pruning after 7 days",
            );
        }

        let repos = data_root.join("repos");
        if repos.is_dir() {
            emit_dir(
                tx,
                AgentId::Kilocode,
                repos,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "cached remote-repo clones",
            );
        }

        let log = data_root.join("log");
        if log.is_dir() {
            emit_dir(
                tx,
                AgentId::Kilocode,
                log,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "Kilo logs",
            );
        }
    }

    if config_root.is_dir() {
        emit_dir(
            tx,
            AgentId::Kilocode,
            config_root,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "user-authored Kilo config, agents, commands, themes",
        );
    }

    let bin = cache_root.join("bin");
    if bin.is_dir() {
        emit_dir(
            tx,
            AgentId::Kilocode,
            bin,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "downloaded ripgrep + LSP server binaries",
        );
    }

    if state_root.is_dir() {
        emit_dir(
            tx,
            AgentId::Kilocode,
            state_root,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "trivial/regenerable Kilo state (plugin metadata, lock files)",
        );
    }
}

fn xdg_dir(home: &Path, env_var: &str, default_rel: &str) -> PathBuf {
    std::env::var_os(env_var)
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(default_rel))
}

#[cfg(target_os = "macos")]
fn vscode_base(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Code")
}

#[cfg(target_os = "windows")]
fn vscode_base(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Code")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn vscode_base(home: &Path) -> PathBuf {
    home.join(".config/Code")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_task_history_workspaces_empty_when_db_missing() {
        let path = std::env::temp_dir().join("aikill-kilocode-test-missing-state.vscdb");
        assert!(read_task_history_workspaces(&path).is_empty());
    }
}

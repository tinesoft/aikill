//! VS-Code-fork-family adapter for **Cline** — standard VS Code `globalStorage` conventions, no
//! exotic layering, plus a fully independent newer standalone CLI/SDK ("ClineCore") with its own
//! `~/.cline/` tree. A machine can have either, both, or neither surface; both get their own
//! scan pass here.
//!
//! See `.scratch/aikill/issues/16-agent-path-cline.md` for the full path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use rusqlite::{Connection, OpenFlags};

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct ClineAdapter;

const EXTENSION_ID: &str = "saoudrizwan.claude-dev";

impl AgentAdapter for ClineAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Cline
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        scan_vscode_extension(home, tx)?;
        scan_standalone_cli(home, tx)?;
        Ok(())
    }
}

fn scan_vscode_extension(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let vscode_base = vscode_base(home);
    let ext_storage = vscode_base.join(format!("User/globalStorage/{EXTENSION_ID}"));
    if !ext_storage.is_dir() {
        return Ok(());
    }

    let state_db = vscode_base.join("User/globalStorage/state.vscdb");
    let cwd_by_task_id = read_task_history_cwds(&state_db);

    let tasks = ext_storage.join("tasks");
    if let Ok(entries) = std::fs::read_dir(&tasks) {
        for entry in entries.filter_map(|e| e.ok()) {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let dir = entry.path();
            let task_id = dir.file_name().and_then(|n| n.to_str());
            let orphaned = task_id
                .and_then(|id| cwd_by_task_id.get(id))
                .map(|cwd| {
                    if Path::new(cwd).exists() {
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
                AgentId::Cline,
                dir,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "Cline task transcript/context history",
            );
        }
    }

    let checkpoints = ext_storage.join("checkpoints");
    if checkpoints.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            checkpoints,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "shadow-git checkpoint history, regenerates on next task in that workspace",
        );
    }

    let mcp_settings = ext_storage.join("settings/cline_mcp_settings.json");
    if mcp_settings.is_file() {
        emit_file(
            tx,
            AgentId::Cline,
            mcp_settings,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "live Cline MCP config, may embed secrets",
        );
    }

    let cache = ext_storage.join("cache");
    if cache.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            cache,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable org remote-config cache",
        );
    }

    let documents_cline = documents_dir(home).join("Cline");
    for name in ["Rules", "Workflows", "MCP", "Hooks"] {
        let path = documents_cline.join(name);
        if path.is_dir() {
            emit_dir(
                tx,
                AgentId::Cline,
                path,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "user-authored global Cline config",
            );
        }
    }

    Ok(())
}

fn scan_standalone_cli(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let root = std::env::var_os("CLINE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cline"));
    if !root.is_dir() {
        return Ok(());
    }

    let data_root = std::env::var_os("CLINE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("data"));

    for name in [
        "settings/providers.json",
        "settings/global-settings.json",
        "settings/cline_mcp_settings.json",
    ] {
        let path = data_root.join(name);
        if path.is_file() {
            emit_file(
                tx,
                AgentId::Cline,
                path,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Cline CLI config — providers.json holds plaintext API keys",
            );
        }
    }

    let sessions_dir = data_root.join("sessions");
    let db_dir = data_root.join("db");
    if sessions_dir.is_dir() || db_dir.join("sessions.db").is_file() {
        let orphaned = sessions_db_orphan_status(&db_dir.join("sessions.db"));
        if sessions_dir.is_dir() {
            emit_dir(
                tx,
                AgentId::Cline,
                sessions_dir,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "Cline CLI session transcripts (file-backed store)",
            );
        }
        if db_dir.is_dir() {
            emit_dir(
                tx,
                AgentId::Cline,
                db_dir,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "Cline CLI session index (SQLite store)",
            );
        }
    }

    let connectors_settings = data_root.join("connectors/settings.json");
    if connectors_settings.is_file() {
        emit_file(
            tx,
            AgentId::Cline,
            connectors_settings,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "connector (Slack/Linear/etc.) settings, may hold tokens",
        );
    }

    let connector_logs = data_root.join("logs/connectors");
    if connector_logs.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            connector_logs,
            Kind::Logs,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable connector logs",
        );
    }

    let logs = data_root.join("logs");
    if logs.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            logs,
            Kind::Logs,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable Cline CLI logs",
        );
    }

    let cron_reports = root.join("cron/reports");
    if cron_reports.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            cron_reports,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable scheduled-agent run reports",
        );
    }

    let chat_workspace = data_root.join("workspaces/chat");
    if chat_workspace.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            chat_workspace,
            Kind::Sessions,
            Risk::Review,
            OrphanStatus::NotApplicable,
            "scratch working directory for project-less chats — real files, not pure cache",
        );
    }

    let plugins = root.join("plugins/_installed");
    if plugins.is_dir() {
        emit_dir(
            tx,
            AgentId::Cline,
            plugins,
            Kind::Cache,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "installed CLI plugins",
        );
    }

    for name in ["agents", "rules", "skills", "workflows"] {
        let path = root.join(name);
        if path.is_dir() {
            emit_dir(
                tx,
                AgentId::Cline,
                path,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "user-authored global Cline CLI config",
            );
        }
    }

    Ok(())
}

/// Reads the shared VS Code `state.vscdb`'s `taskHistory` globalState key — a JSON array of
/// `{id, cwdOnTaskInitialization, ...}` entries — into a `taskId -> cwd` map.
fn read_task_history_cwds(state_db: &Path) -> std::collections::HashMap<String, String> {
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
        let (Some(id), Some(cwd)) = (
            entry.get("id").and_then(|v| v.as_str()),
            entry
                .get("cwdOnTaskInitialization")
                .and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        map.insert(id.to_string(), cwd.to_string());
    }
    map
}

/// Aggregated across every row, same compromise as opencode's `db_orphan_status` — the
/// reclaimable unit here is the whole session store, not a per-session slice.
fn sessions_db_orphan_status(db_path: &Path) -> OrphanStatus {
    let Ok(conn) = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return OrphanStatus::Unknown;
    };
    let Ok(mut stmt) = conn.prepare("SELECT cwd FROM sessions") else {
        return OrphanStatus::Unknown;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) else {
        return OrphanStatus::Unknown;
    };

    let mut saw_any_row = false;
    for cwd in rows.flatten() {
        saw_any_row = true;
        if Path::new(&cwd).exists() {
            return OrphanStatus::NotOrphaned;
        }
    }

    if saw_any_row {
        OrphanStatus::Orphaned {
            confidence: Confidence::Confirmed,
        }
    } else {
        OrphanStatus::Unknown
    }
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

/// The user's real "Documents" folder. Cline resolves this per-OS via `SpecialFolder.MyDocuments`
/// (Windows) / `xdg-user-dir DOCUMENTS` (Linux) — `home.join("Documents")` is the common-case
/// approximation used here rather than shelling out.
fn documents_dir(home: &Path) -> PathBuf {
    home.join("Documents")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_db_orphan_status_unknown_when_db_missing() {
        let path = std::env::temp_dir().join("aikill-cline-test-missing.db");
        assert_eq!(sessions_db_orphan_status(&path), OrphanStatus::Unknown);
    }

    #[test]
    fn read_task_history_cwds_empty_when_db_missing() {
        let path = std::env::temp_dir().join("aikill-cline-test-missing-state.vscdb");
        assert!(read_task_history_cwds(&path).is_empty());
    }
}

//! Reference adapter for the **VS-Code-fork `state.vscdb`** storage family — Cursor.
//!
//! See `.scratch/aikill/issues/04-agent-path-cursor.md` for the full path research this adapter
//! implements. `Copilot`/`Windsurf`/`Cline`/`Trae` (the remaining VS-Code forks) follow this same
//! shape.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use rusqlite::{Connection, OpenFlags};

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, percent_decode, AgentAdapter, ScanError};

pub struct CursorAdapter;

/// Pure caches under the global root — regenerable, no orphan concept.
const SAFE_SUBDIRS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "CachedData",
    "CachedExtensionVSIXs",
    "CachedConfigurations",
    "CachedProfilesData",
    "Crashpad",
    "process-monitor",
];

impl AgentAdapter for CursorAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Cursor
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let base = cursor_base(home);
        if !base.is_dir() {
            return Ok(());
        }

        for name in SAFE_SUBDIRS {
            let path = base.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Cursor,
                    path,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Cursor cache",
                );
            }
        }

        let storage_json = base.join("storage.json");
        if storage_json.is_file() {
            emit_file(
                tx,
                AgentId::Cursor,
                storage_json,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable Cursor window-state cache",
            );
        }

        let global_storage = base.join("User/globalStorage");
        let state_db = global_storage.join("state.vscdb");
        if state_db.is_file() {
            let note = chat_db_note(&state_db);
            emit_file(
                tx,
                AgentId::Cursor,
                state_db,
                Kind::Sessions,
                Risk::Review,
                // Shared across every project — a single non-orphanable blob, not
                // per-project reclaimable (see ADR-0001 / orphan-detection ticket).
                OrphanStatus::NotApplicable,
                note,
            );
        }

        let history = base.join("User/History");
        if history.is_dir() {
            emit_dir(
                tx,
                AgentId::Cursor,
                history,
                Kind::Sessions,
                Risk::Review,
                OrphanStatus::NotApplicable,
                "local edit timeline",
            );
        }

        let logs = base.join("logs");
        if logs.is_dir() {
            emit_dir(
                tx,
                AgentId::Cursor,
                logs,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable Cursor logs",
            );
        }

        let extensions = home.join(".cursor/extensions");
        if extensions.is_dir() {
            emit_dir(
                tx,
                AgentId::Cursor,
                extensions,
                Kind::Cache,
                Risk::Review,
                OrphanStatus::NotApplicable,
                "installed extensions — regenerable only via reinstall",
            );
        }

        let workspace_storage = base.join("User/workspaceStorage");
        if workspace_storage.is_dir() {
            for entry in std::fs::read_dir(&workspace_storage)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let dir = entry.path();
                let orphaned = workspace_orphan_status(&dir);
                emit_dir(
                    tx,
                    AgentId::Cursor,
                    dir,
                    Kind::Cache,
                    Risk::Safe,
                    orphaned,
                    "per-workspace UI state (doesn't reclaim the shared chat DB)",
                );
            }
        }

        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn cursor_base(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Cursor")
}

#[cfg(target_os = "windows")]
fn cursor_base(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Cursor")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn cursor_base(home: &Path) -> PathBuf {
    home.join(".config/Cursor")
}

/// Opens `state.vscdb` read-only and counts `cursorDiskKV` rows for a human-readable note —
/// proves the trait against a real SQLite read, not just a file-size check.
fn chat_db_note(state_db: &Path) -> String {
    let default_note = "Cursor chat/composer history".to_string();
    let Ok(conn) = Connection::open_with_flags(state_db, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return default_note;
    };
    match conn.query_row("SELECT COUNT(*) FROM cursorDiskKV", [], |row| {
        row.get::<_, i64>(0)
    }) {
        Ok(count) => format!("Cursor chat/composer history ({count} stored entries)"),
        Err(_) => default_note,
    }
}

/// `workspace.json`'s `folder` (or `configuration`) key holds a `file://`/`vscode-remote://` URI
/// to the project this workspace-storage directory belongs to.
fn workspace_orphan_status(workspace_storage_dir: &Path) -> OrphanStatus {
    let workspace_json = workspace_storage_dir.join("workspace.json");
    let Ok(bytes) = std::fs::read(&workspace_json) else {
        return OrphanStatus::Unknown;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return OrphanStatus::Unknown;
    };
    let uri = value
        .get("folder")
        .or_else(|| value.get("configuration"))
        .and_then(|v| v.as_str());
    let Some(uri) = uri else {
        return OrphanStatus::Unknown;
    };
    let Some(raw_path) = uri.strip_prefix("file://") else {
        // vscode-remote:// or another non-local scheme — can't stat() it.
        return OrphanStatus::Unknown;
    };
    let path = percent_decode(raw_path);
    if Path::new(&path).exists() {
        OrphanStatus::NotOrphaned
    } else {
        OrphanStatus::Orphaned {
            confidence: crate::model::Confidence::Confirmed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_orphan_status_unknown_without_workspace_json() {
        let dir = std::env::temp_dir().join("aikill-cursor-test-missing");
        assert_eq!(workspace_orphan_status(&dir), OrphanStatus::Unknown);
    }
}

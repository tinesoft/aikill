//! Reference adapter for the **VS-Code-fork `state.vscdb`** storage family — Cursor.
//!
//! See `.scratch/aikill/issues/04-agent-path-cursor.md` for the full path research this adapter
//! implements. `Copilot`/`Windsurf`/`Cline`/`Trae` (the remaining VS-Code forks) follow this same
//! shape.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use rusqlite::{Connection, OpenFlags};

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, workspace_orphan_status, AgentAdapter, ScanError};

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn fixture_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aikill-core-fixture-cursor-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Exercises `scan()` against a real on-disk fixture tree, including a real SQLite
    /// `state.vscdb` (`chat_db_note`'s `COUNT(*)` query) and a real `workspace.json` — not just
    /// the trait shape — per [Testing strategy](../../../../.scratch/aikill/issues/44-testing-strategy.md)'s
    /// Q4.
    #[test]
    fn scan_real_fixture_tree_emits_expected_targets() {
        let home = fixture_home("scan");
        let base = cursor_base(&home);

        std::fs::create_dir_all(base.join("Cache")).unwrap();
        std::fs::write(base.join("Cache/entry.bin"), b"data").unwrap();

        let global_storage = base.join("User/globalStorage");
        std::fs::create_dir_all(&global_storage).unwrap();
        let db_path = global_storage.join("state.vscdb");
        let conn = Connection::open(&db_path).unwrap();
        conn.execute("CREATE TABLE cursorDiskKV (key TEXT, value BLOB)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO cursorDiskKV (key, value) VALUES ('a', 'x')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO cursorDiskKV (key, value) VALUES ('b', 'y')",
            [],
        )
        .unwrap();
        drop(conn);

        let project_dir = home.join("code/my-project");
        std::fs::create_dir_all(&project_dir).unwrap();
        let workspace_storage = base.join("User/workspaceStorage/abc123");
        std::fs::create_dir_all(&workspace_storage).unwrap();
        std::fs::write(
            workspace_storage.join("workspace.json"),
            format!(r#"{{"folder":"file://{}"}}"#, project_dir.to_string_lossy()),
        )
        .unwrap();

        let (tx, rx) = mpsc::channel();
        CursorAdapter.scan(&home, &tx).unwrap();
        drop(tx);
        let targets: Vec<Target> = rx.into_iter().collect();

        let cache = targets
            .iter()
            .find(|t| t.path == base.join("Cache"))
            .expect("cache target");
        assert_eq!(cache.risk, Risk::Safe);
        assert_eq!(cache.kind, Kind::Cache);

        let chat = targets
            .iter()
            .find(|t| t.path == db_path)
            .expect("chat db target");
        assert_eq!(chat.risk, Risk::Review);
        assert_eq!(chat.orphaned, OrphanStatus::NotApplicable);
        assert!(
            chat.note.contains("2 stored entries"),
            "note: {}",
            chat.note
        );

        let workspace = targets
            .iter()
            .find(|t| t.path == workspace_storage)
            .expect("workspace target");
        assert_eq!(workspace.orphaned, OrphanStatus::NotOrphaned);
        assert_eq!(workspace.risk, Risk::Safe);

        let _ = std::fs::remove_dir_all(&home);
    }
}

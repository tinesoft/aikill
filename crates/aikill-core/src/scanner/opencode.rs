//! Reference adapter for the **agent-owned SQLite store** family — opencode.
//!
//! See `.scratch/aikill/issues/19-agent-path-opencode.md` for the full path research this adapter
//! implements. `Kilo Code`/`Goose`/`Zed` (the remaining agent-owned-SQLite agents) follow this
//! same shape.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use rusqlite::{Connection, OpenFlags};

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct OpencodeAdapter;

impl AgentAdapter for OpencodeAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Opencode
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let data_root = xdg_dir(home, "XDG_DATA_HOME", ".local/share").join("opencode");
        let config_root = xdg_dir(home, "XDG_CONFIG_HOME", ".config").join("opencode");
        let cache_root = xdg_dir(home, "XDG_CACHE_HOME", ".cache").join("opencode");
        let state_root = xdg_dir(home, "XDG_STATE_HOME", ".local/state").join("opencode");

        if data_root.is_dir() {
            for name in ["auth.json", "mcp-auth.json"] {
                let path = data_root.join(name);
                if path.is_file() {
                    emit_file(
                        tx,
                        AgentId::Opencode,
                        path,
                        Kind::Config,
                        Risk::Keep,
                        OrphanStatus::NotApplicable,
                        "opencode credentials",
                    );
                }
            }

            let db_path = data_root.join("opencode.db");
            if db_path.is_file() {
                let orphaned = db_orphan_status(&db_path);
                emit_file(
                    tx,
                    AgentId::Opencode,
                    db_path,
                    Kind::Sessions,
                    Risk::Review,
                    orphaned,
                    "SQLite source of truth for project/session/workspace metadata (all projects)",
                );
            }

            let storage = data_root.join("storage");
            if storage.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Opencode,
                    storage,
                    Kind::Sessions,
                    Risk::Review,
                    // Per-project storage layout unconfirmed against a live install.
                    OrphanStatus::Unknown,
                    "per-session diff snapshots and legacy pre-DB session JSON",
                );
            }

            let log = data_root.join("log");
            if log.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Opencode,
                    log,
                    Kind::Logs,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "auto-rotated opencode logs (keeps most recent 10)",
                );
            }

            let repos = data_root.join("repos");
            if repos.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Opencode,
                    repos,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "cached remote-repo clones",
                );
            }
        }

        if config_root.is_dir() {
            emit_dir(
                tx,
                AgentId::Opencode,
                config_root,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "user-authored opencode config, agents, commands, themes",
            );
        }

        let bin = cache_root.join("bin");
        if bin.is_dir() {
            emit_dir(
                tx,
                AgentId::Opencode,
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
                AgentId::Opencode,
                state_root,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "trivial/regenerable opencode state (plugin metadata, lock files)",
            );
        }

        Ok(())
    }
}

fn xdg_dir(home: &Path, env_var: &str, default_rel: &str) -> PathBuf {
    std::env::var_os(env_var)
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(default_rel))
}

/// Opens `opencode.db` read-only and checks each project's `worktree` column against the
/// filesystem — opencode's project identifier is the repo's root commit SHA, not a path, but
/// `worktree` records the last-seen absolute path directly. Aggregated across every project row
/// in the DB, since the reclaimable unit here is the whole file, not a per-project slice.
fn db_orphan_status(db_path: &Path) -> OrphanStatus {
    let Ok(conn) = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return OrphanStatus::Unknown;
    };
    let Ok(mut stmt) = conn.prepare("SELECT worktree FROM project") else {
        return OrphanStatus::Unknown;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) else {
        return OrphanStatus::Unknown;
    };

    let mut saw_any_row = false;
    for worktree in rows.flatten() {
        saw_any_row = true;
        if Path::new(&worktree).exists() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn db_orphan_status_unknown_when_db_missing() {
        let path = std::env::temp_dir().join("aikill-opencode-test-missing.db");
        assert_eq!(db_orphan_status(&path), OrphanStatus::Unknown);
    }

    fn fixture_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aikill-core-fixture-opencode-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Exercises `scan()` against a real on-disk fixture tree under the default XDG fallback
    /// paths, including a real SQLite `opencode.db` with a `project` table (`db_orphan_status`'s
    /// real query) — not just the trait shape — per [Testing
    /// strategy](../../../../.scratch/aikill/issues/44-testing-strategy.md)'s Q4. Assumes
    /// `XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME`/`XDG_STATE_HOME` are unset in the test
    /// environment (true of this dev machine and default GitHub Actions runners) — the same
    /// assumption `scan()`'s own fallback path already makes in production.
    #[test]
    fn scan_real_fixture_tree_emits_expected_targets() {
        let home = fixture_home("scan");

        let data_root = home.join(".local/share/opencode");
        std::fs::create_dir_all(&data_root).unwrap();
        std::fs::write(data_root.join("auth.json"), b"{}").unwrap();

        let project_dir = home.join("code/my-project");
        std::fs::create_dir_all(&project_dir).unwrap();
        let db_path = data_root.join("opencode.db");
        let conn = Connection::open(&db_path).unwrap();
        conn.execute("CREATE TABLE project (worktree TEXT)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO project (worktree) VALUES (?1)",
            [project_dir.to_string_lossy().to_string()],
        )
        .unwrap();
        drop(conn);

        std::fs::create_dir_all(data_root.join("storage")).unwrap();
        std::fs::create_dir_all(data_root.join("log")).unwrap();
        std::fs::create_dir_all(data_root.join("repos")).unwrap();

        let config_root = home.join(".config/opencode");
        std::fs::create_dir_all(&config_root).unwrap();

        let bin_dir = home.join(".cache/opencode/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();

        let state_root = home.join(".local/state/opencode");
        std::fs::create_dir_all(&state_root).unwrap();

        let (tx, rx) = mpsc::channel();
        OpencodeAdapter.scan(&home, &tx).unwrap();
        drop(tx);
        let targets: Vec<Target> = rx.into_iter().collect();

        let auth = targets
            .iter()
            .find(|t| t.path == data_root.join("auth.json"))
            .expect("auth target");
        assert_eq!(auth.risk, Risk::Keep);
        assert_eq!(auth.kind, Kind::Config);

        let db = targets
            .iter()
            .find(|t| t.path == db_path)
            .expect("db target");
        assert_eq!(db.risk, Risk::Review);
        assert_eq!(db.kind, Kind::Sessions);
        assert_eq!(db.orphaned, OrphanStatus::NotOrphaned);

        let storage = targets
            .iter()
            .find(|t| t.path == data_root.join("storage"))
            .expect("storage target");
        assert_eq!(storage.orphaned, OrphanStatus::Unknown);

        let config = targets
            .iter()
            .find(|t| t.path == config_root)
            .expect("config target");
        assert_eq!(config.risk, Risk::Keep);

        let bin = targets
            .iter()
            .find(|t| t.path == bin_dir)
            .expect("bin target");
        assert_eq!(bin.risk, Risk::Safe);
        assert_eq!(bin.kind, Kind::Cache);

        let state = targets
            .iter()
            .find(|t| t.path == state_root)
            .expect("state target");
        assert_eq!(state.risk, Risk::Safe);

        let _ = std::fs::remove_dir_all(&home);
    }
}

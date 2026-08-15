//! Agent-owned-SQLite-family adapter for **Goose** — resolves paths via the same XDG shape as
//! opencode on macOS *and* Linux (not Apple-style `~/Library/...`), with a Windows branch that
//! mirrors everything under `%APPDATA%\Block\goose\{config,data,logs}`.
//!
//! See `.scratch/aikill/issues/18-agent-path-goose.md` for the full path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use rusqlite::{Connection, OpenFlags};

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct GooseAdapter;

impl AgentAdapter for GooseAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Goose
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let config_root = config_dir(home);
        let data_root = data_dir(home);
        let logs_root = logs_dir(home);

        if config_root.is_dir() {
            for name in [
                "config.yaml",
                "permission.yaml",
                "secrets.yaml",
                "settings.json",
                ".goosehints",
            ] {
                let path = config_root.join(name);
                if path.is_file() {
                    emit_file(
                        tx,
                        AgentId::Goose,
                        path,
                        Kind::Config,
                        Risk::Keep,
                        OrphanStatus::NotApplicable,
                        "user-authored Goose config (secrets.yaml holds plaintext API keys when \
                         no OS keyring is available)",
                    );
                }
            }

            let permissions = config_root.join("permissions");
            if permissions.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Goose,
                    permissions,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored tool permission grants",
                );
            }

            let prompts = config_root.join("prompts");
            if prompts.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Goose,
                    prompts,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored global prompts",
                );
            }

            let recipes = config_root.join("recipes");
            if recipes.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Goose,
                    recipes,
                    Kind::Rules,
                    Risk::Review,
                    OrphanStatus::NotApplicable,
                    "global Goose recipe library (all projects and sessions)",
                );
            }

            let history = config_root.join("history.txt");
            if history.is_file() {
                emit_file(
                    tx,
                    AgentId::Goose,
                    history,
                    Kind::Logs,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Goose command history",
                );
            }
        }

        let sessions = data_root.join("sessions");
        if sessions.is_dir() {
            let orphaned = sessions_db_orphan_status(&sessions.join("sessions.db"));
            emit_dir(
                tx,
                AgentId::Goose,
                sessions,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "unified session store (sessions.db, plus any pre-v1.10 legacy per-session \
                 .jsonl files no longer managed by Goose)",
            );
        }

        if logs_root.is_dir() {
            emit_dir(
                tx,
                AgentId::Goose,
                logs_root,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "Goose CLI/server logs, self-purged after 2 weeks",
            );
        }

        Ok(())
    }
}

/// `sessions.db` has a documented `working_dir` column per session — checking whether that
/// directory still exists is a clean, doc-confirmed per-session orphan signal. Aggregated across
/// every row, same compromise as opencode's/Cline's equivalents: the reclaimable unit here is the
/// whole session store, not a per-session slice.
fn sessions_db_orphan_status(db_path: &Path) -> OrphanStatus {
    let Ok(conn) = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return OrphanStatus::Unknown;
    };
    let Ok(mut stmt) = conn.prepare("SELECT working_dir FROM sessions") else {
        return OrphanStatus::Unknown;
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) else {
        return OrphanStatus::Unknown;
    };

    let mut saw_any_row = false;
    for working_dir in rows.flatten() {
        saw_any_row = true;
        if Path::new(&working_dir).exists() {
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

fn xdg_dir(home: &Path, env_var: &str, default_rel: &str) -> PathBuf {
    std::env::var_os(env_var)
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(default_rel))
}

#[cfg(not(target_os = "windows"))]
fn config_dir(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_CONFIG_HOME", ".config").join("goose")
}

#[cfg(target_os = "windows")]
fn config_dir(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Block/goose/config")
}

#[cfg(not(target_os = "windows"))]
fn data_dir(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_DATA_HOME", ".local/share").join("goose")
}

#[cfg(target_os = "windows")]
fn data_dir(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Block/goose/data")
}

#[cfg(not(target_os = "windows"))]
fn logs_dir(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_STATE_HOME", ".local/state")
        .join("goose")
        .join("logs")
}

#[cfg(target_os = "windows")]
fn logs_dir(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Block/goose/logs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_db_orphan_status_unknown_when_db_missing() {
        let path = std::env::temp_dir().join("aikill-goose-test-missing.db");
        assert_eq!(sessions_db_orphan_status(&path), OrphanStatus::Unknown);
    }
}

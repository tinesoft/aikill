//! Agent-owned-SQLite-family adapter for **Zed** — native Rust/GPUI, not a VS Code fork, so it
//! splits config (`~/.config/zed`, macOS included) from data (`~/Library/Application Support/Zed`
//! etc., holding the Agent panel's `threads.db`).
//!
//! `threads.db` has no project/workspace column at all — per the orphan-detection consolidation
//! (`.scratch/aikill/issues/14-orphan-detection-logic.md`), it's classified alongside Cursor/
//! Windsurf's shared chat DB as a purely global, non-project-scoped item: `OrphanStatus::NotApplicable`,
//! not `Unknown` — there is no per-thread slice to reclaim, so "orphan" doesn't apply to the whole
//! blob, the same call already made for the VS-Code-fork family's shared chat store.
//!
//! See `.scratch/aikill/issues/17-agent-path-zed.md` for the full path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct ZedAdapter;

impl AgentAdapter for ZedAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Zed
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let config_root = config_dir(home);
        let data_root = data_dir(home);

        if config_root.is_dir() {
            let settings = config_root.join("settings.json");
            if settings.is_file() {
                emit_file(
                    tx,
                    AgentId::Zed,
                    settings,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "Zed settings, including agent_servers wiring for external/ACP agents",
                );
            }

            let agents_md = config_root.join("AGENTS.md");
            if agents_md.is_file() {
                emit_file(
                    tx,
                    AgentId::Zed,
                    agents_md,
                    Kind::Rules,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "global Zed agent-instructions file",
                );
            }

            let prompts = config_root.join("prompts");
            if prompts.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Zed,
                    prompts,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored Prompt Library (LMDB)",
                );
            }

            let conversations = config_root.join("conversations");
            if conversations.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Zed,
                    conversations,
                    Kind::Sessions,
                    Risk::Review,
                    OrphanStatus::NotApplicable,
                    "legacy pre-migration chat-JSON location, empty on current installs",
                );
            }
        }

        if data_root.is_dir() {
            let threads_db = data_root.join("threads/threads.db");
            if threads_db.is_file() {
                emit_file(
                    tx,
                    AgentId::Zed,
                    threads_db,
                    Kind::Sessions,
                    Risk::Review,
                    // No project/workspace column exists in the schema — not a per-thread gap to
                    // close later, a structural absence. Treat as one non-orphanable blob.
                    OrphanStatus::NotApplicable,
                    "Agent panel thread history (SQLite, all projects, no per-thread project \
                     signal)",
                );
            }

            for (name, note) in [
                ("node", "bundled Node.js runtime"),
                ("languages", "downloaded language-server binaries"),
                ("prettier", "downloaded Prettier + plugins"),
                ("extensions", "installed extension packages"),
            ] {
                let path = data_root.join(name);
                if path.is_dir() {
                    emit_dir(
                        tx,
                        AgentId::Zed,
                        path,
                        Kind::Cache,
                        Risk::Safe,
                        OrphanStatus::NotApplicable,
                        note,
                    );
                }
            }
        }

        let log = log_path(home);
        if log.is_file() {
            emit_file(
                tx,
                AgentId::Zed,
                log,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "Zed log",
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

#[cfg(not(target_os = "windows"))]
fn config_dir(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_CONFIG_HOME", ".config").join("zed")
}

#[cfg(target_os = "windows")]
fn config_dir(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Zed")
}

#[cfg(target_os = "macos")]
fn data_dir(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Zed")
}

#[cfg(target_os = "windows")]
fn data_dir(home: &Path) -> PathBuf {
    home.join("AppData/Local/Zed")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn data_dir(home: &Path) -> PathBuf {
    xdg_dir(home, "XDG_DATA_HOME", ".local/share").join("zed")
}

#[cfg(target_os = "macos")]
fn log_path(home: &Path) -> PathBuf {
    home.join("Library/Logs/Zed/Zed.log")
}

#[cfg(not(target_os = "macos"))]
fn log_path(home: &Path) -> PathBuf {
    data_dir(home).join("logs/Zed.log")
}

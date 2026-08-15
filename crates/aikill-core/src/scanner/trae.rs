//! VS-Code-fork-family adapter for **Trae** (ByteDance). Two independent, cross-referenced-
//! nowhere chat-storage layers exist: the standard VS-Code-fork `state.vscdb` layer (orphan-
//! detectable the usual way) and a Trae-specific `ModularData/` AI-agent store with no evidence
//! of per-project partitioning — per its path-detection ticket, **do not attempt orphan
//! detection on `ModularData`**, only on the `state.vscdb` layer.
//!
//! Lower confidence than most other adapters: Trae was not installed on the research machine, so
//! several paths (Linux `ModularData` in particular) are inferred, not verified.
//!
//! See `.scratch/aikill/issues/26-agent-path-trae.md` for the full path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, workspace_orphan_status, AgentAdapter, ScanError};

pub struct TraeAdapter;

impl AgentAdapter for TraeAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Trae
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        scan_skills(home, tx);

        let base = trae_base(home);
        if !base.is_dir() {
            return Ok(());
        }

        let mcp_json = base.join("User/mcp.json");
        if mcp_json.is_file() {
            emit_file(
                tx,
                AgentId::Trae,
                mcp_json,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "the only configuration Trae's AI agent can access, per docs",
            );
        }

        let workspace_storage = base.join("User/workspaceStorage");
        if let Ok(entries) = std::fs::read_dir(&workspace_storage) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let dir = entry.path();
                let state_db = dir.join("state.vscdb");
                if !state_db.is_file() {
                    continue;
                }
                let orphaned = workspace_orphan_status(&dir);
                emit_file(
                    tx,
                    AgentId::Trae,
                    state_db,
                    Kind::Sessions,
                    Risk::Review,
                    orphaned,
                    "Trae chat data stored under a versioned key in the workspace's state.vscdb",
                );
            }
        }

        let modular_data = base.join("ModularData");
        if modular_data.is_dir() {
            emit_dir(
                tx,
                AgentId::Trae,
                modular_data,
                Kind::Sessions,
                Risk::Review,
                // Docs give no evidence of per-project partitioning — the official fix for a
                // broken chat box wipes this wholesale. Treat as one global, non-orphanable blob.
                OrphanStatus::NotApplicable,
                "TraeCode AI-agent database: chat history, unaccepted code changes, revert \
                 snapshots (ai-agent/snapshot/) — deleting loses all of it, not per-project",
            );
        }

        Ok(())
    }
}

const SKILLS_DIR_NOTE: &str = "user/team-authored Trae skill packages";

#[cfg(target_os = "macos")]
fn trae_base(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Trae")
}

#[cfg(target_os = "windows")]
fn trae_base(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Trae")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn trae_base(home: &Path) -> PathBuf {
    home.join(".config/Trae")
}

/// `~/.trae/skills/` (macOS/Linux) or `%APPDATA%\Trae\skills` (Windows) — kept as a standalone
/// helper since it hangs off a different base than `trae_base`'s `User/`/`ModularData` subtree.
#[cfg(not(target_os = "windows"))]
fn skills_dir(home: &Path) -> PathBuf {
    home.join(".trae/skills")
}

#[cfg(target_os = "windows")]
fn skills_dir(home: &Path) -> PathBuf {
    trae_base(home).join("skills")
}

fn scan_skills(home: &Path, tx: &Sender<Target>) {
    let skills = skills_dir(home);
    if skills.is_dir() {
        emit_dir(
            tx,
            AgentId::Trae,
            skills,
            Kind::Rules,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            SKILLS_DIR_NOTE,
        );
    }
}

//! Filesystem-walk adapter for **Continue** — one global `~/.continue/` root shared across VS
//! Code, JetBrains and the CLI. Sessions are stored globally (not nested per project); each
//! entry in `sessions/sessions.json` carries its own `workspaceDirectory`, which is the
//! orphan-detection signal.
//!
//! See `.scratch/aikill/issues/07-agent-path-continue.md` for the path research this adapter
//! implements. (Module named `continue_agent` — `continue` is a reserved word.)

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct ContinueAdapter;

const KEEP_FILES: &[&str] = &[
    "config.yaml",
    "config.json",
    "config.ts",
    ".env",
    ".continuerc.json",
    ".continueignore",
    "sharedConfig.json",
];
const KEEP_DIRS: &[&str] = &["agents", "rules", "prompts"];
const SAFE_DIRS: &[&str] = &[
    "index",
    "logs",
    "dev_data",
    ".utils",
    ".configs",
    ".diffs",
    ".migrations",
    ".local",
    ".staging",
];

impl AgentAdapter for ContinueAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Continue
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = std::env::var_os("CONTINUE_GLOBAL_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".continue"));
        if !root.is_dir() {
            return Ok(());
        }

        for name in KEEP_FILES {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Continue,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live Continue config",
                );
            }
        }

        for name in KEEP_DIRS {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Continue,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored Continue customization",
                );
            }
        }

        for name in SAFE_DIRS {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Continue,
                    path,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Continue cache/index/scratch state",
                );
            }
        }

        let out_config = root.join("out/config.js");
        if out_config.is_file() {
            emit_file(
                tx,
                AgentId::Continue,
                out_config,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable compiled config",
            );
        }

        let sessions_dir = root.join("sessions");
        let index = read_sessions_index(&sessions_dir.join("sessions.json"));
        for (id, workspace_directory) in &index {
            let session_file = sessions_dir.join(format!("{id}.json"));
            if !session_file.is_file() {
                continue;
            }
            let orphaned = match workspace_directory {
                Some(dir) if Path::new(dir).exists() => OrphanStatus::NotOrphaned,
                Some(_) => OrphanStatus::Orphaned {
                    confidence: Confidence::Confirmed,
                },
                None => OrphanStatus::Unknown,
            };
            emit_file(
                tx,
                AgentId::Continue,
                session_file,
                Kind::Sessions,
                Risk::Review,
                orphaned,
                "Continue chat/agent session transcript",
            );
        }

        Ok(())
    }
}

/// `sessions/sessions.json` is an array of `SessionMetadata` entries, each carrying `sessionId`
/// and `workspaceDirectory`.
fn read_sessions_index(sessions_json: &Path) -> Vec<(String, Option<String>)> {
    let Ok(bytes) = std::fs::read(sessions_json) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Vec::new();
    };
    let Some(entries) = value.as_array() else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let id = entry.get("sessionId")?.as_str()?.to_string();
            let workspace_directory = entry
                .get("workspaceDirectory")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            Some((id, workspace_directory))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_sessions_index_empty_when_missing() {
        let index = read_sessions_index(Path::new("/nonexistent/sessions.json"));
        assert!(index.is_empty());
    }
}

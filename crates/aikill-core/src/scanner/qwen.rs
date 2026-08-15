//! Filesystem-walk adapter for **Qwen Code** — a Gemini CLI fork sharing its single-root
//! (`~/.qwen/`) shape but diverging on per-project keying: no registry or marker file exists, so
//! orphan detection means opening a project's own chat transcript and reading its `cwd` field.
//!
//! See `.scratch/aikill/issues/25-agent-path-qwen.md` for the path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct QwenAdapter;

impl AgentAdapter for QwenAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Qwen
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = std::env::var_os("QWEN_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".qwen"));
        if !root.is_dir() {
            return Ok(());
        }

        let oauth_tokens = root.join("mcp-oauth-tokens.json");
        if oauth_tokens.is_file() {
            emit_file(
                tx,
                AgentId::Qwen,
                oauth_tokens,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "MCP OAuth tokens (only used when the OS keychain is unavailable)",
            );
        }

        let file_history = root.join("file-history");
        if file_history.is_dir() {
            emit_dir(
                tx,
                AgentId::Qwen,
                file_history,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "`/rewind` backing store, self-pruned via `general.cleanupPeriodDays`",
            );
        }

        let projects_dir = root.join("projects");
        if let Ok(entries) = std::fs::read_dir(&projects_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let project_dir = entry.path();
                let orphaned = project_orphan_status(&project_dir);
                emit_dir(
                    tx,
                    AgentId::Qwen,
                    project_dir,
                    Kind::Sessions,
                    Risk::Review,
                    orphaned,
                    "Qwen Code chats/workflows/subagents for this project",
                );
            }
        }

        let tmp_dir = root.join("tmp");
        if let Ok(entries) = std::fs::read_dir(&tmp_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                emit_dir(
                    tx,
                    AgentId::Qwen,
                    entry.path(),
                    Kind::Cache,
                    Risk::Safe,
                    // sha256-keyed, no project-path field of its own — only checkable by
                    // re-deriving the hash from a path already confirmed orphaned via
                    // `projects/`, not implemented here.
                    OrphanStatus::Unknown,
                    "ephemeral per-project shell history/checkpoints/tool-results",
                );
            }
        }

        Ok(())
    }
}

/// Opens the first chat transcript found in a `projects/<slug>/chats/` dir and reads its
/// embedded `cwd` field — the only viable orphan signal since Qwen Code ships no project
/// registry or marker file.
fn project_orphan_status(project_dir: &Path) -> OrphanStatus {
    let chats = project_dir.join("chats");
    let Ok(entries) = std::fs::read_dir(&chats) else {
        return OrphanStatus::Unknown;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(contents) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some(first_line) = contents.lines().next() else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(first_line) else {
            continue;
        };
        let Some(cwd) = value.get("cwd").and_then(|v| v.as_str()) else {
            continue;
        };
        return if Path::new(cwd).exists() {
            OrphanStatus::NotOrphaned
        } else {
            OrphanStatus::Orphaned {
                confidence: Confidence::Inferred,
            }
        };
    }
    OrphanStatus::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_orphan_status_unknown_without_chats() {
        let dir = std::env::temp_dir().join("aikill-qwen-test-missing");
        assert_eq!(project_orphan_status(&dir), OrphanStatus::Unknown);
    }
}

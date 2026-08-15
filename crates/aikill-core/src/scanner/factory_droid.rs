//! Filesystem-walk adapter for **Factory Droid** — one global `~/.factory/` root. The
//! `projects/<project-id>/` naming scheme behind session transcripts is undocumented (Factory's
//! own docs elide it), so sessions are aggregated into one target rather than split per project.
//!
//! See `.scratch/aikill/issues/22-agent-path-factory-droid.md` for the path research this
//! adapter implements.

use std::path::Path;
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct FactoryDroidAdapter;

const KEEP_FILES: &[&str] = &[
    "settings.json",
    "settings.local.json",
    "hooks.json",
    "mcp.json",
];
const KEEP_DIRS: &[&str] = &["skills", "droids", "commands"];

impl AgentAdapter for FactoryDroidAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Droid
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = home.join(".factory");
        if !root.is_dir() {
            return Ok(());
        }

        for name in KEEP_FILES {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Droid,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live Factory Droid config",
                );
            }
        }

        for name in KEEP_DIRS {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Droid,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored Factory Droid customization",
                );
            }
        }

        for name in ["specs", "docs"] {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Droid,
                    path,
                    Kind::Config,
                    Risk::Review,
                    OrphanStatus::NotApplicable,
                    "spec-mode/Missions plan output",
                );
            }
        }

        let worktrees = root.join("worktrees");
        if worktrees.is_dir() {
            emit_dir(
                tx,
                AgentId::Droid,
                worktrees,
                Kind::Cache,
                Risk::Review,
                OrphanStatus::NotApplicable,
                "real git worktrees — remove via `git worktree remove`, not `rm -rf`",
            );
        }

        let logs = root.join("logs");
        if logs.is_dir() {
            emit_dir(
                tx,
                AgentId::Droid,
                logs,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "self-rotating Factory Droid logs",
            );
        }

        let projects = root.join("projects");
        if projects.is_dir() {
            emit_dir(
                tx,
                AgentId::Droid,
                projects,
                Kind::Sessions,
                Risk::Review,
                // `<project-id>` directory-naming scheme is undocumented — no live install
                // available to reverse-engineer it, so this can't be split per project.
                OrphanStatus::Unknown,
                "Factory Droid session transcripts",
            );
        }

        Ok(())
    }
}

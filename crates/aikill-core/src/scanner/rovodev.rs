//! Filesystem-walk adapter for **RovoDev** — everything under one `~/.rovodev/` root, no
//! separate OS-conventional cache/log directory. Windows path is inferred by analogy with other
//! cross-platform CLI agents in this codebase, not literally confirmed in Atlassian's docs.
//!
//! See `.scratch/aikill/issues/23-agent-path-rovodev.md` for the path research this adapter
//! implements.

use std::path::Path;
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct RovodevAdapter;

const KEEP_FILES: &[&str] = &[
    "config.yml",
    "mcp.json",
    "atlassian_local_overrides",
    "prompts.yml",
    "instructions.yml",
];
const KEEP_DIRS: &[&str] = &["skills", "subagents"];

impl AgentAdapter for RovodevAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Rovodev
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = home.join(".rovodev");
        if !root.is_dir() {
            return Ok(());
        }

        for name in KEEP_FILES {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Rovodev,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live RovoDev config",
                );
            }
        }

        let agents_md = root.join("AGENTS.md");
        if agents_md.is_file() {
            emit_file(
                tx,
                AgentId::Rovodev,
                agents_md,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "global RovoDev user memory",
            );
        }

        for name in KEEP_DIRS {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Rovodev,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored RovoDev customization",
                );
            }
        }

        let log = root.join("logs/rovodev.log");
        if log.is_file() {
            emit_file(
                tx,
                AgentId::Rovodev,
                log,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable RovoDev log",
            );
        }

        let sessions = root.join("sessions");
        if sessions.is_dir() {
            emit_dir(
                tx,
                AgentId::Rovodev,
                sessions,
                Kind::Sessions,
                Risk::Review,
                // Docs never publish `metadata.json`'s `workspace` field schema or the
                // directory's on-disk keying scheme — no orphan check possible from docs alone.
                OrphanStatus::Unknown,
                "RovoDev session transcripts",
            );
        }

        Ok(())
    }
}

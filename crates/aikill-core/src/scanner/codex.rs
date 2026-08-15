//! Filesystem-walk adapter for **Codex CLI** — everything hangs off one `CODEX_HOME` root
//! (default `~/.codex`), no OS-specific cache/log split.
//!
//! See `.scratch/aikill/issues/02-agent-path-codex.md` for the path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct CodexAdapter;

const KEEP_FILES: &[&str] = &[
    "config.toml",
    "auth.json",
    "hooks.json",
    "AGENTS.override.md",
];

impl AgentAdapter for CodexAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Codex
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"));
        if !root.is_dir() {
            return Ok(());
        }

        for name in KEEP_FILES {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Codex,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live Codex config/credentials",
                );
            }
        }

        let agents_md = root.join("AGENTS.md");
        if agents_md.is_file() {
            emit_file(
                tx,
                AgentId::Codex,
                agents_md,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "global Codex agent instructions",
            );
        }

        // Per-profile config files, e.g. `work.config.toml` — profile names are user-chosen, so
        // enumerate rather than hardcode.
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.ends_with(".config.toml") && name != "config.toml" {
                    emit_file(
                        tx,
                        AgentId::Codex,
                        entry.path(),
                        Kind::Config,
                        Risk::Keep,
                        OrphanStatus::NotApplicable,
                        "Codex profile config",
                    );
                }
            }
        }

        let history = root.join("history.jsonl");
        if history.is_file() {
            emit_file(
                tx,
                AgentId::Codex,
                history,
                Kind::Logs,
                Risk::Review,
                OrphanStatus::NotApplicable,
                "command-only Codex history log",
            );
        }

        let sessions = root.join("sessions");
        if sessions.is_dir() {
            emit_dir(
                tx,
                AgentId::Codex,
                sessions,
                Kind::Sessions,
                Risk::Review,
                // Grouped by date (`YYYY/MM/DD/rollout-*.jsonl[.zst]`), not by project — no
                // per-transcript orphan signal without parsing each rollout's first JSONL line,
                // which the research flagged as needing a spot-check against a real file first.
                OrphanStatus::Unknown,
                "Codex session transcripts (resumable via `codex resume`)",
            );
        }

        let rules = root.join("rules");
        if rules.is_dir() {
            emit_dir(
                tx,
                AgentId::Codex,
                rules,
                Kind::Config,
                Risk::Review,
                OrphanStatus::NotApplicable,
                "learned command-approval rules",
            );
        }

        for name in ["log", "logs"] {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Codex,
                    path,
                    Kind::Logs,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Codex TUI logs",
                );
            }
        }

        for name in ["state_5.sqlite", "logs_2.sqlite"] {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Codex,
                    path,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "search index re-derived from session rollouts",
                );
            }
        }

        Ok(())
    }
}

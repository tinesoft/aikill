//! Filesystem-walk adapter for **Aider** — global `~/.aider/` plus a handful of home-directory
//! dotfiles. Aider's per-project `.aider*` family lives inside the repo it belongs to (Project
//! Scan Root's job, still fog — not this adapter's global-root scan), and there is no project
//! registry under `~/.aider/` either, so orphan detection doesn't apply to this adapter at all.
//!
//! See `.scratch/aikill/issues/06-agent-path-aider.md` for the path research this adapter
//! implements.

use std::path::Path;
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct AiderAdapter;

const HOME_KEEP_FILES: &[&str] = &[
    ".aider.conf.yml",
    ".env",
    ".aider.model.settings.yml",
    ".aider.model.metadata.json",
];

impl AgentAdapter for AiderAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Aider
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        for name in HOME_KEEP_FILES {
            let path = home.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Aider,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live Aider config",
                );
            }
        }

        let root = home.join(".aider");
        if !root.is_dir() {
            return Ok(());
        }

        let analytics = root.join("analytics.json");
        if analytics.is_file() {
            emit_file(
                tx,
                AgentId::Aider,
                analytics,
                Kind::Cache,
                Risk::Review,
                OrphanStatus::NotApplicable,
                "regenerable, but resets the opt-in analytics UUID if deleted",
            );
        }

        let oauth_keys = root.join("oauth-keys.env");
        if oauth_keys.is_file() {
            emit_file(
                tx,
                AgentId::Aider,
                oauth_keys,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live API key",
            );
        }

        let installs = root.join("installs.json");
        if installs.is_file() {
            emit_file(
                tx,
                AgentId::Aider,
                installs,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable install-tracking cache",
            );
        }

        let caches = root.join("caches");
        if caches.is_dir() {
            emit_dir(
                tx,
                AgentId::Aider,
                caches,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable model-pricing/help-index caches",
            );
        }

        Ok(())
    }
}

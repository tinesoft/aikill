//! Filesystem-walk adapter for **Amp** — a `~/.config/amp` config root and a
//! `~/.local/share/amp` data root, using the same dotfile layout on all three OSes (Windows just
//! prefixes `%USERPROFILE%`). Each thread JSON embeds its workspace path directly — the
//! strongest per-target orphan signal of any filesystem-walk agent.
//!
//! See `.scratch/aikill/issues/15-agent-path-amp.md` for the path research this adapter
//! implements.

use std::path::Path;
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, percent_decode, AgentAdapter, ScanError};

pub struct AmpAdapter;

impl AgentAdapter for AmpAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Amp
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let config_dir = home.join(".config/amp");
        for name in ["settings.json", "settings.jsonc"] {
            let path = config_dir.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Amp,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live Amp settings",
                );
            }
        }

        let oauth = home.join(".amp/oauth");
        if oauth.is_dir() {
            emit_dir(
                tx,
                AgentId::Amp,
                oauth,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "MCP OAuth tokens",
            );
        }

        let data_dir = home.join(".local/share/amp");
        let secrets = data_dir.join("secrets.json");
        if secrets.is_file() {
            emit_file(
                tx,
                AgentId::Amp,
                secrets,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Amp API keys",
            );
        }

        let threads_dir = data_dir.join("threads");
        if threads_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&threads_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    let orphaned = thread_orphan_status(&path);
                    emit_file(
                        tx,
                        AgentId::Amp,
                        path,
                        Kind::Sessions,
                        Risk::Review,
                        orphaned,
                        "Amp thread — primarily server-side; this is a local cache/mirror",
                    );
                }
            }
        }

        Ok(())
    }
}

/// A thread JSON embeds its workspace as a `file://` URI at `env.initial.trees[0].uri`.
fn thread_orphan_status(thread_json: &Path) -> OrphanStatus {
    let Ok(bytes) = std::fs::read(thread_json) else {
        return OrphanStatus::Unknown;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return OrphanStatus::Unknown;
    };
    let uri = value
        .pointer("/env/initial/trees/0/uri")
        .and_then(|v| v.as_str());
    let Some(uri) = uri else {
        return OrphanStatus::Unknown;
    };
    let Some(raw_path) = uri.strip_prefix("file://") else {
        return OrphanStatus::Unknown;
    };
    let path = percent_decode(raw_path);
    if Path::new(&path).exists() {
        OrphanStatus::NotOrphaned
    } else {
        OrphanStatus::Orphaned {
            confidence: Confidence::Confirmed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_orphan_status_unknown_for_missing_file() {
        let status = thread_orphan_status(Path::new("/nonexistent/T-abc.json"));
        assert_eq!(status, OrphanStatus::Unknown);
    }
}

//! Filesystem-walk adapter for **Gemini CLI** — one global `~/.gemini/` root shared across
//! macOS/Linux/Windows, project state keyed by a slug rather than nested per-project
//! directories.
//!
//! See `.scratch/aikill/issues/05-agent-path-gemini.md` for the path research this adapter
//! implements.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct GeminiAdapter;

const KEEP_FILES: &[&str] = &[
    "settings.json",
    "google_accounts.json",
    "projects.json",
    "trustedFolders.json",
];
const KEEP_DIRS: &[&str] = &["commands", "skills", "agents", "policies", "keybindings"];
const TMP_SAFE_SUBDIRS: &[&str] = &["shell_history", "logs", "plans", "tracker", "checkpoints"];

impl AgentAdapter for GeminiAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Gemini
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = std::env::var_os("GEMINI_CLI_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".gemini"));
        if !root.is_dir() {
            return Ok(());
        }

        for name in KEEP_FILES {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Gemini,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "live Gemini CLI config/registry",
                );
            }
        }

        // `oauth_creds.json` and the `*-oauth-tokens.json` family — credential files.
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name == "oauth_creds.json" || name.ends_with("-oauth-tokens.json") {
                    emit_file(
                        tx,
                        AgentId::Gemini,
                        entry.path(),
                        Kind::Config,
                        Risk::Keep,
                        OrphanStatus::NotApplicable,
                        "Gemini CLI credentials",
                    );
                }
            }
        }

        for name in KEEP_DIRS {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Gemini,
                    path,
                    Kind::Config,
                    Risk::Keep,
                    OrphanStatus::NotApplicable,
                    "user-authored Gemini CLI customization",
                );
            }
        }

        let registry = read_project_registry(&root.join("projects.json"));

        let tmp = root.join("tmp");
        if tmp.is_dir() {
            let bin = tmp.join("bin");
            if bin.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Gemini,
                    bin,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Gemini CLI shell wrapper cache",
                );
            }
            if let Ok(entries) = std::fs::read_dir(&tmp) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        continue;
                    }
                    let slug = entry.file_name().to_string_lossy().into_owned();
                    if slug == "bin" {
                        continue;
                    }
                    let slug_dir = entry.path();
                    let orphaned = orphan_status_for_slug(&slug_dir, &slug, &registry);

                    for name in TMP_SAFE_SUBDIRS {
                        let path = slug_dir.join(name);
                        if path.is_dir() {
                            emit_dir(
                                tx,
                                AgentId::Gemini,
                                path,
                                Kind::Cache,
                                Risk::Safe,
                                orphaned,
                                "regenerable per-project Gemini CLI scratch state",
                            );
                        }
                    }

                    let chats = slug_dir.join("chats");
                    if chats.is_dir() {
                        emit_dir(
                            tx,
                            AgentId::Gemini,
                            chats,
                            Kind::Sessions,
                            Risk::Review,
                            orphaned,
                            "Gemini CLI chat transcripts for this project",
                        );
                    }
                }
            }
        }

        let history = root.join("history");
        if history.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&history) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        continue;
                    }
                    let slug = entry.file_name().to_string_lossy().into_owned();
                    let slug_dir = entry.path();
                    let orphaned = orphan_status_for_slug(&slug_dir, &slug, &registry);
                    emit_dir(
                        tx,
                        AgentId::Gemini,
                        slug_dir,
                        Kind::Sessions,
                        Risk::Review,
                        orphaned,
                        "Gemini CLI checkpointing shadow-git history for this project",
                    );
                }
            }
        }

        Ok(())
    }
}

/// `projects.json`'s shape is `{ "<absolute-path>": "<slug>" }` — reversed here to slug → path
/// since every per-project directory is keyed by slug, not path.
fn read_project_registry(projects_json: &Path) -> HashMap<String, String> {
    let Ok(bytes) = std::fs::read(projects_json) else {
        return HashMap::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return HashMap::new();
    };
    let Some(obj) = value.as_object() else {
        return HashMap::new();
    };
    obj.iter()
        .filter_map(|(path, slug)| Some((slug.as_str()?.to_string(), path.clone())))
        .collect()
}

/// Prefers the registry; falls back to each slug dir's own `.project_root` marker file (same
/// path, written independently) if the slug isn't found there.
fn orphan_status_for_slug(
    slug_dir: &Path,
    slug: &str,
    registry: &HashMap<String, String>,
) -> OrphanStatus {
    let path = registry.get(slug).cloned().or_else(|| {
        std::fs::read_to_string(slug_dir.join(".project_root"))
            .ok()
            .map(|s| s.trim().to_string())
    });
    let Some(path) = path else {
        return OrphanStatus::Unknown;
    };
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
    fn orphan_status_unknown_without_registry_or_marker() {
        let dir = std::env::temp_dir().join("aikill-gemini-test-missing");
        let status = orphan_status_for_slug(&dir, "some-slug", &HashMap::new());
        assert_eq!(status, OrphanStatus::Unknown);
    }

    #[test]
    fn orphan_status_confirmed_when_registered_path_is_gone() {
        let dir = std::env::temp_dir().join("aikill-gemini-test-missing");
        let mut registry = HashMap::new();
        registry.insert(
            "some-slug".to_string(),
            "/tmp/aikill-test-project-does-not-exist".to_string(),
        );
        let status = orphan_status_for_slug(&dir, "some-slug", &registry);
        assert_eq!(
            status,
            OrphanStatus::Orphaned {
                confidence: Confidence::Confirmed
            }
        );
    }
}

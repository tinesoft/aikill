//! Filesystem-walk adapter for **Junie** — ships inside JetBrains' `ml-llm` plugin, so most of
//! its footprint lives inside each installed product's standard per-product Config/Cache
//! directories, plus a separate product-independent `~/.junie/` home shared by every JetBrains
//! IDE and the standalone CLI.
//!
//! See `.scratch/aikill/issues/20-agent-path-junie.md` for the path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct JunieAdapter;

const HOME_KEEP_FILES: &[&str] = &["config.json", "settings.json", "allowlist.json"];

impl AgentAdapter for JunieAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Junie
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        scan_junie_home(home, tx)?;
        scan_jetbrains_products(home, tx)?;
        Ok(())
    }
}

fn scan_junie_home(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let root = home.join(".junie");
    if !root.is_dir() {
        return Ok(());
    }

    for name in HOME_KEEP_FILES {
        let path = root.join(name);
        if path.is_file() {
            emit_file(
                tx,
                AgentId::Junie,
                path,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Junie config",
            );
        }
    }

    let agents_md = root.join("AGENTS.md");
    if agents_md.is_file() {
        emit_file(
            tx,
            AgentId::Junie,
            agents_md,
            Kind::Rules,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "global Junie guidelines",
        );
    }

    let trust = root.join("trust");
    if trust.is_dir() {
        emit_dir(
            tx,
            AgentId::Junie,
            trust,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "auth/trust markers, incl. a credential fallback file",
        );
    }

    let mcp = root.join("mcp/mcp.json");
    if mcp.is_file() {
        emit_file(
            tx,
            AgentId::Junie,
            mcp,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "live Junie MCP config",
        );
    }

    let sessions = root.join("sessions");
    if sessions.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&sessions) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                emit_dir(
                    tx,
                    AgentId::Junie,
                    entry.path(),
                    Kind::Sessions,
                    Risk::Review,
                    // CLI sessions carry no discoverable project-path field at all.
                    OrphanStatus::Unknown,
                    "Junie CLI session transcript (auto-pruned to the last 10 by the CLI itself)",
                );
            }
        }
    }

    Ok(())
}

/// Enumerates every installed JetBrains product's per-product directory under the Config and
/// Cache roots and pulls out just the Junie (`ml-llm`/`matterhorn`)-specific subpaths within
/// each.
fn scan_jetbrains_products(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let (config_root, cache_root) = jetbrains_roots(home);

    if config_root.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&config_root) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let product_dir = entry.path();

                let modules = product_dir.join("plugins/ml-llm/lib/modules");
                if modules.is_dir() {
                    emit_dir(
                        tx,
                        AgentId::Junie,
                        modules,
                        Kind::Cache,
                        Risk::Safe,
                        OrphanStatus::NotApplicable,
                        "reinstallable Junie plugin JARs",
                    );
                }

                let badge = product_dir.join("options/InstallJunieHubActionManager.xml");
                if badge.is_file() {
                    emit_file(
                        tx,
                        AgentId::Junie,
                        badge,
                        Kind::Cache,
                        Risk::Safe,
                        OrphanStatus::NotApplicable,
                        "regenerable Junie Hub badge-read flag",
                    );
                }
            }
        }
    }

    if cache_root.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&cache_root) {
            for entry in entries.filter_map(|e| e.ok()) {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let projects_dir = entry.path().join("projects");
                let Ok(project_entries) = std::fs::read_dir(&projects_dir) else {
                    continue;
                };
                for project_entry in project_entries.filter_map(|e| e.ok()) {
                    if !project_entry
                        .file_type()
                        .map(|t| t.is_dir())
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    let matterhorn = project_entry.path().join("matterhorn/.matterhorn");
                    if matterhorn.is_dir() {
                        emit_dir(
                            tx,
                            AgentId::Junie,
                            matterhorn,
                            Kind::Sessions,
                            Risk::Review,
                            // Keyed by project *name*, not an absolute path/hash — a renamed or
                            // deleted repo isn't reliably detectable.
                            OrphanStatus::Unknown,
                            "Junie prompts/agent actions/trajectories for this project",
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(target_os = "macos")]
fn jetbrains_roots(home: &Path) -> (PathBuf, PathBuf) {
    (
        home.join("Library/Application Support/JetBrains"),
        home.join("Library/Caches/JetBrains"),
    )
}

#[cfg(target_os = "windows")]
fn jetbrains_roots(home: &Path) -> (PathBuf, PathBuf) {
    (
        home.join("AppData/Roaming/JetBrains"),
        home.join("AppData/Local/JetBrains"),
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
fn jetbrains_roots(home: &Path) -> (PathBuf, PathBuf) {
    (
        home.join(".config/JetBrains"),
        home.join(".cache/JetBrains"),
    )
}

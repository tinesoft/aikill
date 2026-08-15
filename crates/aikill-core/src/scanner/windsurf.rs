//! VS-Code-fork-family adapter for **Windsurf** (Cognition/Devin's editor, formerly Codeium).
//! Splits into the standard VS-Code-fork editor tree and the separate Cascade/Codeium AI-engine
//! root `~/.codeium/windsurf/`, which holds the two biggest reclaimable items: a bundled
//! Chromium+ffmpeg runtime for the in-app browser, and a local semantic code-embedding index.
//!
//! See `.scratch/aikill/issues/08-agent-path-windsurf.md` for the full path research this
//! adapter implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, workspace_orphan_status, AgentAdapter, ScanError};

pub struct WindsurfAdapter;

/// Pure Electron/Chromium runtime caches under the editor root — regenerable, no orphan concept.
const EDITOR_SAFE_SUBDIRS: &[&str] = &[
    "Cache",
    "Code Cache",
    "CachedData",
    "GPUCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Service Worker",
    "Session Storage",
    "Local Storage",
    "WebStorage",
    "Shared Dictionary",
    "blob_storage",
    "Crashpad",
    "Network Persistent State",
    "CachedExtensionVSIXs",
    "CachedProfilesData",
    "CachedConfigurations",
    "User/History",
];

impl AgentAdapter for WindsurfAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Windsurf
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        scan_editor_tree(home, tx)?;
        scan_cascade_root(home, tx)?;
        Ok(())
    }
}

fn scan_editor_tree(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let base = windsurf_editor_base(home);
    if !base.is_dir() {
        return Ok(());
    }

    for name in EDITOR_SAFE_SUBDIRS {
        let path = base.join(name);
        if path.is_dir() {
            emit_dir(
                tx,
                AgentId::Windsurf,
                path,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable Windsurf editor cache",
            );
        }
    }

    let state_db = base.join("User/globalStorage/state.vscdb");
    if state_db.is_file() {
        emit_file(
            tx,
            AgentId::Windsurf,
            state_db,
            Kind::Config,
            // Holds auth session references (real token lives in the OS keychain) plus
            // onboarding/plan state — live config, not disposable history.
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "Windsurf auth session references + onboarding state",
        );
    }

    let backups = base.join("Backups");
    if backups.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            backups,
            Kind::Cache,
            Risk::Review,
            OrphanStatus::NotApplicable,
            "unsaved editor buffer backups",
        );
    }

    let logs = base.join("logs");
    if logs.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            logs,
            Kind::Logs,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable Windsurf session/window logs",
        );
    }

    let workspace_storage = base.join("User/workspaceStorage");
    if let Ok(entries) = std::fs::read_dir(&workspace_storage) {
        for entry in entries.filter_map(|e| e.ok()) {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let dir = entry.path();
            let orphaned = workspace_orphan_status(&dir);
            emit_dir(
                tx,
                AgentId::Windsurf,
                dir,
                Kind::Cache,
                Risk::Safe,
                orphaned,
                "per-workspace UI/session state",
            );
        }
    }

    let extensions = home.join(".windsurf/extensions");
    if extensions.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            extensions,
            Kind::Cache,
            Risk::Review,
            OrphanStatus::NotApplicable,
            "installed extensions — regenerable only via reinstall",
        );
    }

    Ok(())
}

fn scan_cascade_root(home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
    let root = home.join(".codeium/windsurf");
    if !root.is_dir() {
        return Ok(());
    }

    let bin = root.join("bin");
    if bin.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            bin,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "redownloaded Cascade language-server binaries",
        );
    }

    let database = root.join("database");
    if database.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            database,
            Kind::Cache,
            Risk::Safe,
            // Uses an undocumented hash that doesn't match workspaceStorage's — no
            // cross-reference possible.
            OrphanStatus::Unknown,
            "local semantic code-embedding index, rebuilds on next indexing pass",
        );
    }

    let cascade = root.join("cascade");
    if cascade.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            cascade,
            Kind::Sessions,
            Risk::Review,
            // UUID filenames, opaque protobuf contents — no project association on disk.
            OrphanStatus::Unknown,
            "Cascade conversation transcripts (binary protobuf, undocumented schema)",
        );
    }

    let implicit = root.join("implicit");
    if implicit.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            implicit,
            Kind::Sessions,
            Risk::Review,
            OrphanStatus::Unknown,
            "Cascade 'implicit' context store, same shape as cascade/, undocumented purpose",
        );
    }

    let global_rules = root.join("memories/global_rules.md");
    if global_rules.is_file() {
        emit_file(
            tx,
            AgentId::Windsurf,
            global_rules,
            Kind::Rules,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "global Cascade rules file",
        );
    }

    let memories = root.join("memories");
    if let Ok(entries) = std::fs::read_dir(&memories) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.file_name().and_then(|n| n.to_str()) == Some("global_rules.md") {
                continue;
            }
            emit_path(
                tx,
                path,
                Kind::Sessions,
                Risk::Review,
                OrphanStatus::Unknown,
                "workspace-specific Cascade memory",
            );
        }
    }

    let workflows = root.join("windsurf/workflows");
    if workflows.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            workflows,
            Kind::Rules,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "user-authored global workflow templates",
        );
    }

    for name in ["recipes", "brain", "context_state"] {
        let path = root.join(name);
        if path.is_dir() {
            emit_dir(
                tx,
                AgentId::Windsurf,
                path,
                Kind::Cache,
                Risk::Review,
                OrphanStatus::Unknown,
                "reserved/undocumented Cascade directory",
            );
        }
    }

    let code_tracker = root.join("code_tracker");
    if code_tracker.is_dir() {
        emit_dir(
            tx,
            AgentId::Windsurf,
            code_tracker,
            Kind::Cache,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "Cascade's own working cache of recent edits",
        );
    }

    let mcp_config = root.join("mcp_config.json");
    if mcp_config.is_file() {
        emit_file(
            tx,
            AgentId::Windsurf,
            mcp_config,
            Kind::Config,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "Cascade MCP server config, may hold secrets",
        );
    }

    for name in ["user_settings.pb", "installation_id"] {
        let path = root.join(name);
        if path.is_file() {
            emit_file(
                tx,
                AgentId::Windsurf,
                path,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Cascade engine identity/settings",
            );
        }
    }

    for name in ["ws-browser", "ws-browser-extension", "ws-browser-profile"] {
        let path = root.join(name);
        if path.is_dir() {
            emit_dir(
                tx,
                AgentId::Windsurf,
                path,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "bundled Windsurf Browser runtime (Chromium+ffmpeg), redownloads on next use",
            );
        }
    }

    Ok(())
}

fn emit_path(
    tx: &Sender<Target>,
    path: PathBuf,
    kind: Kind,
    risk: Risk,
    orphaned: OrphanStatus,
    note: &str,
) {
    if path.is_dir() {
        emit_dir(tx, AgentId::Windsurf, path, kind, risk, orphaned, note);
    } else if path.is_file() {
        emit_file(tx, AgentId::Windsurf, path, kind, risk, orphaned, note);
    }
}

#[cfg(target_os = "macos")]
fn windsurf_editor_base(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Windsurf")
}

#[cfg(target_os = "windows")]
fn windsurf_editor_base(home: &Path) -> PathBuf {
    home.join("AppData/Roaming/Windsurf")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn windsurf_editor_base(home: &Path) -> PathBuf {
    home.join(".config/Windsurf")
}

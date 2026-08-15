//! Filesystem-walk adapter for **Devin for Terminal** — fully independent global storage from
//! Devin Desktop/Windsurf, XDG-style on macOS *and* Linux. `~/.config/devin/config.json` is
//! content-sniffed before being trusted: an unrelated third-party `devin-cli` PyPI package
//! defaults to writing to that exact same path.
//!
//! Session storage format/location is undocumented (only its `logs/` subpath is confirmed), so
//! this adapter can't scan sessions at all yet.
//!
//! See `.scratch/aikill/issues/21-agent-path-devin.md` for the path research this adapter
//! implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct DevinAdapter;

/// Keys present in an official Devin `config.json` — distinguishes it from the unrelated
/// third-party `devin-cli` PyPI package that writes to the same path.
const OWNERSHIP_KEYS: &[&str] = &["agent", "permissions", "mcpServers", "sandbox"];

impl AgentAdapter for DevinAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Devin
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let bases = devin_bases(home);

        let config_json = bases.config.join("config.json");
        if config_json.is_file() && looks_like_devin_config(&config_json) {
            emit_file(
                tx,
                AgentId::Devin,
                config_json,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Devin config (content-verified, not just path-matched)",
            );
        }

        let mcp_config = bases.config.join("mcp_config.json");
        if mcp_config.is_file() {
            emit_file(
                tx,
                AgentId::Devin,
                mcp_config,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Devin MCP config",
            );
        }

        let config_agents_md = bases.config.join("AGENTS.md");
        if config_agents_md.is_file() {
            emit_file(
                tx,
                AgentId::Devin,
                config_agents_md,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "global Devin agent instructions",
            );
        }

        let skills = bases.config.join("skills");
        if skills.is_dir() {
            emit_dir(
                tx,
                AgentId::Devin,
                skills,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "user-authored global Devin skills",
            );
        }

        let rules = bases.rules_root.join("rules");
        if rules.is_dir() {
            emit_dir(
                tx,
                AgentId::Devin,
                rules,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "global Devin rules",
            );
        }

        let global_rules = bases.rules_root.join("global_rules.md");
        if global_rules.is_file() {
            emit_file(
                tx,
                AgentId::Devin,
                global_rules,
                Kind::Rules,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "global Devin rules",
            );
        }

        let logs = bases.data.join("logs");
        if logs.is_dir() {
            emit_dir(
                tx,
                AgentId::Devin,
                logs,
                Kind::Logs,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "regenerable Devin CLI logs",
            );
        }

        if bases.cache.is_dir() {
            emit_dir(
                tx,
                AgentId::Devin,
                bases.cache,
                Kind::Cache,
                Risk::Safe,
                OrphanStatus::NotApplicable,
                "Devin cache (contents undocumented)",
            );
        }

        Ok(())
    }
}

struct DevinBases {
    config: PathBuf,
    rules_root: PathBuf,
    data: PathBuf,
    cache: PathBuf,
}

#[cfg(windows)]
fn devin_bases(home: &Path) -> DevinBases {
    // Docs only say Windows "mirrors this under `%APPDATA%\devin\...`" without detailing the
    // sub-structure — collapsed into one base here pending a real install to verify.
    let base = home.join("AppData/Roaming/devin");
    DevinBases {
        config: base.clone(),
        rules_root: base.clone(),
        data: base.clone(),
        cache: base.join("cache"),
    }
}

#[cfg(not(windows))]
fn devin_bases(home: &Path) -> DevinBases {
    DevinBases {
        config: home.join(".config/devin"),
        rules_root: home.join(".devin"),
        data: home.join(".local/share/devin/cli"),
        cache: home.join(".cache/devin"),
    }
}

fn looks_like_devin_config(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return false;
    };
    let Some(obj) = value.as_object() else {
        return false;
    };
    OWNERSHIP_KEYS.iter().any(|key| obj.contains_key(*key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_like_devin_config_false_for_missing_file() {
        assert!(!looks_like_devin_config(Path::new(
            "/nonexistent/config.json"
        )));
    }
}

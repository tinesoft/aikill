//! Reference adapter for the **pure filesystem walk** storage family — Claude Code.
//!
//! Everything hangs off one global root (`~/.claude/`, relocatable via `CLAUDE_CONFIG_DIR`) plus
//! a sibling `~/.claude.json`. See `.scratch/aikill/issues/01-agent-path-claude.md` for the full
//! path research this adapter implements.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use crate::model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
use crate::scanner::{emit_dir, emit_file, AgentAdapter, ScanError};

pub struct ClaudeAdapter;

/// Regenerable subdirectories under the `~/.claude/` root — Claude Code's own `cleanupPeriodDays`
/// sweep already deletes most of these on startup.
const SAFE_SUBDIRS: &[&str] = &[
    "file-history",
    "plans",
    "debug",
    "paste-cache",
    "image-cache",
    "session-env",
    "tasks",
    "shell-snapshots",
    "feedback-bundles",
    "todos",
    "statsig",
    "logs",
    "cache",
    "backups",
];

const SAFE_FILES: &[&str] = &[
    "stats-cache.json",
    "remote-settings.json",
    "policy-limits.json",
];

impl AgentAdapter for ClaudeAdapter {
    fn agent_id(&self) -> AgentId {
        AgentId::Claude
    }

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError> {
        let root = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".claude"));
        if !root.is_dir() {
            return Ok(());
        }

        let claude_json = home.join(".claude.json");
        let known_projects = read_known_projects(&claude_json);

        for name in SAFE_SUBDIRS {
            let path = root.join(name);
            if path.is_dir() {
                emit_dir(
                    tx,
                    AgentId::Claude,
                    path,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Claude Code cache/state",
                );
            }
        }

        for name in SAFE_FILES {
            let path = root.join(name);
            if path.is_file() {
                emit_file(
                    tx,
                    AgentId::Claude,
                    path,
                    Kind::Cache,
                    Risk::Safe,
                    OrphanStatus::NotApplicable,
                    "regenerable Claude Code cache file",
                );
            }
        }

        let projects_dir = root.join("projects");
        if projects_dir.is_dir() {
            for entry in std::fs::read_dir(&projects_dir)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let path = entry.path();
                let sanitized = entry.file_name().to_string_lossy().into_owned();
                let orphaned = orphan_status_for_sanitized(&sanitized, &known_projects);
                emit_dir(
                    tx,
                    AgentId::Claude,
                    path,
                    Kind::Sessions,
                    Risk::Review,
                    orphaned,
                    "Claude Code conversation transcripts for this project",
                );
            }
        }

        let settings = root.join("settings.json");
        if settings.is_file() {
            emit_file(
                tx,
                AgentId::Claude,
                settings,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "live Claude Code settings",
            );
        }

        if claude_json.is_file() {
            emit_file(
                tx,
                AgentId::Claude,
                claude_json,
                Kind::Config,
                Risk::Keep,
                OrphanStatus::NotApplicable,
                "Claude Code app state, OAuth pointer, per-project trust/MCP config",
            );
        }

        Ok(())
    }
}

/// `~/.claude.json`'s `projects` object keys are literal absolute paths of every project ever
/// opened on this machine.
fn read_known_projects(claude_json: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(claude_json) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Vec::new();
    };
    value
        .get("projects")
        .and_then(|p| p.as_object())
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default()
}

/// Reverse-sanitizing the `~/.claude/projects/<name>/` directory name is ambiguous (literal
/// hyphens in real paths), so instead sanitize each known project path forward and match.
fn sanitize(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn orphan_status_for_sanitized(sanitized: &str, known_projects: &[String]) -> OrphanStatus {
    for project_path in known_projects {
        if sanitize(project_path) == sanitized {
            return if Path::new(project_path).exists() {
                OrphanStatus::NotOrphaned
            } else {
                OrphanStatus::Orphaned {
                    confidence: Confidence::Confirmed,
                }
            };
        }
    }
    OrphanStatus::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn fixture_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aikill-core-fixture-claude-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Exercises `scan()` against a real on-disk fixture tree — not just the pure helper
    /// functions below — proving the filesystem-walk parsing itself, per [Testing
    /// strategy](../../../../.scratch/aikill/issues/44-testing-strategy.md)'s Q4.
    #[test]
    fn scan_real_fixture_tree_emits_expected_targets() {
        let home = fixture_home("scan");
        let root = home.join(".claude");

        // A regenerable cache subdir -> Kind::Cache, Risk::Safe.
        std::fs::create_dir_all(root.join("shell-snapshots")).unwrap();
        std::fs::write(root.join("shell-snapshots/entry.log"), b"snapshot").unwrap();

        // A project whose recorded path still exists on disk -> Risk::Review, NotOrphaned.
        let project_path = home.join("code/my-app");
        std::fs::create_dir_all(&project_path).unwrap();
        let sanitized = sanitize(&project_path.to_string_lossy());
        let project_sessions = root.join("projects").join(&sanitized);
        std::fs::create_dir_all(&project_sessions).unwrap();
        std::fs::write(project_sessions.join("session.jsonl"), b"{}").unwrap();

        // Live config -> Kind::Config, Risk::Keep.
        std::fs::write(root.join("settings.json"), b"{}").unwrap();

        std::fs::write(
            home.join(".claude.json"),
            format!(
                r#"{{"projects":{{"{}":{{}}}}}}"#,
                project_path.to_string_lossy().replace('\\', "\\\\")
            ),
        )
        .unwrap();

        let (tx, rx) = mpsc::channel();
        ClaudeAdapter.scan(&home, &tx).unwrap();
        drop(tx);
        let targets: Vec<Target> = rx.into_iter().collect();

        let cache = targets
            .iter()
            .find(|t| t.path == root.join("shell-snapshots"))
            .expect("cache target");
        assert_eq!(cache.risk, Risk::Safe);
        assert_eq!(cache.kind, Kind::Cache);
        assert_eq!(cache.orphaned, OrphanStatus::NotApplicable);

        let sessions = targets
            .iter()
            .find(|t| t.path == project_sessions)
            .expect("session target");
        assert_eq!(sessions.risk, Risk::Review);
        assert_eq!(sessions.kind, Kind::Sessions);
        assert_eq!(sessions.orphaned, OrphanStatus::NotOrphaned);

        let settings = targets
            .iter()
            .find(|t| t.path == root.join("settings.json"))
            .expect("settings target");
        assert_eq!(settings.risk, Risk::Keep);
        assert_eq!(settings.kind, Kind::Config);

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn sanitize_replaces_non_alphanumerics() {
        assert_eq!(sanitize("/Users/tine/my-repo"), "-Users-tine-my-repo");
    }

    #[test]
    fn orphan_status_unknown_when_project_not_in_claude_json() {
        let status = orphan_status_for_sanitized("-Users-tine-ghost", &[]);
        assert_eq!(status, OrphanStatus::Unknown);
    }

    #[test]
    fn orphan_status_confirmed_when_recorded_path_is_gone() {
        let known = vec!["/tmp/aikill-test-project-does-not-exist".to_string()];
        let sanitized = sanitize(&known[0]);
        let status = orphan_status_for_sanitized(&sanitized, &known);
        assert_eq!(
            status,
            OrphanStatus::Orphaned {
                confidence: Confidence::Confirmed
            }
        );
    }
}

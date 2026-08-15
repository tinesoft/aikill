//! The `Target` model: what a scan finds, and the post-scan dedup pass over it.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The AI coding agent a `Target` belongs to.
///
/// The original 8 (from `design/README.md`'s `AgentId` enum) plus the 12 added when the map's
/// agent scope expanded to spec-kit's curated list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentId {
    Claude,
    Codex,
    Copilot,
    Cursor,
    Gemini,
    Aider,
    Continue,
    Windsurf,
    Amp,
    Cline,
    Zed,
    Goose,
    Opencode,
    Junie,
    Devin,
    Droid,
    Rovodev,
    Kilocode,
    Qwen,
    Trae,
}

impl AgentId {
    pub fn as_str(self) -> &'static str {
        match self {
            AgentId::Claude => "claude",
            AgentId::Codex => "codex",
            AgentId::Copilot => "copilot",
            AgentId::Cursor => "cursor",
            AgentId::Gemini => "gemini",
            AgentId::Aider => "aider",
            AgentId::Continue => "continue",
            AgentId::Windsurf => "windsurf",
            AgentId::Amp => "amp",
            AgentId::Cline => "cline",
            AgentId::Zed => "zed",
            AgentId::Goose => "goose",
            AgentId::Opencode => "opencode",
            AgentId::Junie => "junie",
            AgentId::Devin => "devin",
            AgentId::Droid => "droid",
            AgentId::Rovodev => "rovodev",
            AgentId::Kilocode => "kilocode",
            AgentId::Qwen => "qwen",
            AgentId::Trae => "trae",
        }
    }
}

impl std::fmt::Display for AgentId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What kind of state a `Target` represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Sessions,
    Cache,
    Logs,
    Config,
    Rules,
}

/// An adapter-assigned verdict on how safe a `Target` is to delete.
///
/// Decided per-target by the owning agent's adapter, never inferred from the path alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Safe,
    Review,
    Keep,
}

/// How certain an `Orphaned` verdict is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// The agent's own state directly names the path or an equivalent strong identifier.
    Confirmed,
    /// A project-identifying field exists but is undocumented, loosely keyed, or unverified.
    Inferred,
}

/// Whether a `Target`'s owning project still exists on disk — independent of `Risk`.
///
/// Additive to `Risk`, never a demotion: see ADR-0001.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum OrphanStatus {
    /// The concept can't apply: a self-orphaning, project-local target, or a purely global one.
    NotApplicable,
    /// Project-scoped in principle, but no detection mechanism found yet.
    Unknown,
    /// Checked: the project still exists.
    NotOrphaned,
    /// Checked: the project's recorded path is gone.
    Orphaned { confidence: Confidence },
}

/// One scannable, individually-actionable item on disk.
#[derive(Debug, Clone, Serialize)]
pub struct Target {
    pub id: String,
    pub agent: AgentId,
    pub path: PathBuf,
    pub kind: Kind,
    pub size_bytes: u64,
    pub file_count: u64,
    #[serde(serialize_with = "serialize_system_time")]
    pub last_used: SystemTime,
    pub risk: Risk,
    pub orphaned: OrphanStatus,
    /// One-line human explanation shown in detail strips.
    pub note: String,
}

impl Target {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        agent: AgentId,
        path: PathBuf,
        kind: Kind,
        size_bytes: u64,
        file_count: u64,
        last_used: SystemTime,
        risk: Risk,
        orphaned: OrphanStatus,
        note: impl Into<String>,
    ) -> Self {
        let id = make_id(agent, &path);
        Self {
            id,
            agent,
            path,
            kind,
            size_bytes,
            file_count,
            last_used,
            risk,
            orphaned,
            note: note.into(),
        }
    }
}

fn make_id(agent: AgentId, path: &Path) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    agent.hash(&mut hasher);
    path.hash(&mut hasher);
    format!("{}-{:016x}", agent.as_str(), hasher.finish())
}

fn serialize_system_time<S>(time: &SystemTime, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    serializer.serialize_u64(secs)
}

/// The priority order a shared rules file is deduped by when the same canonical path is reported
/// by more than one adapter (several agents read the same on-disk file — see Zed's path-detection
/// ticket). Lower index wins.
const RULES_FILE_PRIORITY: &[&str] = &[
    ".rules",
    ".cursorrules",
    ".windsurfrules",
    ".clinerules",
    ".github/copilot-instructions.md",
    "AGENTS.md",
    "CLAUDE.md",
    "GEMINI.md",
];

fn rules_priority_rank(path: &Path) -> usize {
    let path_str = path.to_string_lossy();
    RULES_FILE_PRIORITY
        .iter()
        .position(|suffix| path_str.ends_with(suffix))
        .unwrap_or(usize::MAX)
}

/// Post-scan pass over the aggregated `Target`s: several agent adapters can independently
/// discover the *same physical file* (e.g. a shared `AGENTS.md`/`CLAUDE.md` rules file), each
/// pushing its own `Kind::Rules` `Target` for it. Collapse those down to one `Target` per
/// canonicalized path, keeping the entry whose filename ranks highest in `RULES_FILE_PRIORITY`
/// (ties broken by input order — first-write-wins). Adapters stay unaware of each other; this is
/// the one place the priority table lives.
pub fn dedup_rules_files(targets: Vec<Target>) -> Vec<Target> {
    let mut by_path: HashMap<PathBuf, Target> = HashMap::new();
    let mut others = Vec::new();

    for target in targets {
        if target.kind != Kind::Rules {
            others.push(target);
            continue;
        }
        let canonical = target
            .path
            .canonicalize()
            .unwrap_or_else(|_| target.path.clone());
        match by_path.get(&canonical) {
            Some(existing)
                if rules_priority_rank(&existing.path) <= rules_priority_rank(&target.path) =>
            {
                // existing entry already wins or ties (first-write-wins) — drop this one.
            }
            _ => {
                by_path.insert(canonical, target);
            }
        }
    }

    others.extend(by_path.into_values());
    others
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(agent: AgentId, path: &str) -> Target {
        Target::new(
            agent,
            PathBuf::from(path),
            Kind::Rules,
            10,
            1,
            SystemTime::now(),
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "test",
        )
    }

    #[test]
    fn dedup_keeps_one_target_per_shared_path() {
        let targets = vec![
            target(AgentId::Claude, "/tmp/does-not-exist/CLAUDE.md"),
            target(AgentId::Windsurf, "/tmp/does-not-exist/CLAUDE.md"),
        ];
        let deduped = dedup_rules_files(targets);
        assert_eq!(deduped.len(), 1);
    }

    #[test]
    fn dedup_leaves_non_rules_targets_untouched() {
        let mut cache = target(AgentId::Cursor, "/tmp/whatever/cache");
        cache.kind = Kind::Cache;
        let targets = vec![cache.clone(), cache];
        let deduped = dedup_rules_files(targets);
        assert_eq!(deduped.len(), 2);
    }

    #[test]
    fn dedup_leaves_distinct_paths_alone() {
        let targets = vec![
            target(AgentId::Claude, "/tmp/does-not-exist/one/CLAUDE.md"),
            target(AgentId::Codex, "/tmp/does-not-exist/two/CLAUDE.md"),
        ];
        let deduped = dedup_rules_files(targets);
        assert_eq!(deduped.len(), 2);
    }
}

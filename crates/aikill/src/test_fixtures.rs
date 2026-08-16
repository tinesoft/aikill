//! Shared synthetic fixtures reused by ratatui `TestBackend` snapshot tests (`ui/snapshot_tests.rs`)
//! and, in spirit, the CLI's own fixture-building (`tests/cli.rs` builds its own on-disk trees,
//! since integration tests can't import binary-crate modules — see
//! [Testing strategy](../../../.scratch/aikill/issues/44-testing-strategy.md)'s Q3).
//!
//! One canonical spread of `Target`s — several agents, risks, kinds, and orphan statuses — so
//! every snapshot renders against the same realistic data instead of N slightly different ad hoc
//! sets.

#![cfg(test)]

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use aikill_core::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};

use crate::app::AppState;
use crate::config::Config;
use crate::trash::TrashIndex;

/// A fixed, non-existent "home" for rendering-only fixtures. `AppState::new` only stores this
/// path — nothing reads it from disk during a render pass — so a real temp directory (whose
/// embedded process id would make the header's `scanning <path>…` text a different string on
/// every run, breaking snapshot reproducibility) isn't needed. Matches `sample_targets`'s
/// `/home/dev/...` paths.
pub fn fixture_home() -> PathBuf {
    PathBuf::from("/home/dev")
}

/// A `SystemTime` `days` (plus a bit) in the past, for deterministic `format_age` bucketing —
/// stable across a single test run without pinning an exact instant.
fn days_ago(days: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(days * 86_400 + 3_600)
}

#[allow(clippy::too_many_arguments)]
fn target(
    agent: AgentId,
    path: &str,
    kind: Kind,
    size_bytes: u64,
    file_count: u64,
    age_days: u64,
    risk: Risk,
    orphaned: OrphanStatus,
    note: &str,
) -> Target {
    Target::new(
        agent,
        PathBuf::from(path),
        kind,
        size_bytes,
        file_count,
        days_ago(age_days),
        risk,
        orphaned,
        note,
    )
}

/// A realistic spread across 7 agents, all 5 `Risk`/`Kind` combinations that matter, and every
/// `OrphanStatus` variant — one canonical dataset, per Testing strategy's Q3.
pub fn sample_targets() -> Vec<Target> {
    vec![
        target(
            AgentId::Claude,
            "/home/dev/.claude/projects/-home-dev-code-app/sessions.jsonl",
            Kind::Sessions,
            812_000_000,
            342,
            2,
            Risk::Review,
            OrphanStatus::NotOrphaned,
            "Claude Code conversation transcripts for this project",
        ),
        target(
            AgentId::Claude,
            "/home/dev/.claude/shell-snapshots",
            Kind::Cache,
            45_000_000,
            12,
            30,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable Claude Code cache/state",
        ),
        target(
            AgentId::Cursor,
            "/home/dev/Library/Application Support/Cursor/CachedExtensionVSIXs",
            Kind::Cache,
            1_240_000_000,
            58,
            10,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "regenerable Cursor cache",
        ),
        target(
            AgentId::Cursor,
            "/home/dev/Library/Application Support/Cursor/User/globalStorage/state.vscdb",
            Kind::Sessions,
            302_000_000,
            1,
            5,
            Risk::Review,
            OrphanStatus::Orphaned {
                confidence: Confidence::Inferred,
            },
            "Cursor chat/composer history (48213 stored entries)",
        ),
        target(
            AgentId::Copilot,
            "/home/dev/.copilot/bin",
            Kind::Cache,
            300_000_000,
            4,
            60,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "versioned CLI binary cache",
        ),
        target(
            AgentId::Windsurf,
            "/home/dev/.codeium/windsurf/ws-browser",
            Kind::Cache,
            296_000_000,
            210,
            120,
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "bundled Chromium browser",
        ),
        target(
            AgentId::Zed,
            "/home/dev/.local/share/zed/threads.db",
            Kind::Sessions,
            88_000_000,
            1,
            15,
            Risk::Review,
            OrphanStatus::NotApplicable,
            "agent panel threads (no per-thread project column)",
        ),
        target(
            AgentId::Gemini,
            "/home/dev/.gemini/tmp/proj-slug/logs.json",
            Kind::Logs,
            4_000_000,
            3,
            400,
            Risk::Safe,
            OrphanStatus::Orphaned {
                confidence: Confidence::Confirmed,
            },
            "project no longer on disk",
        ),
        target(
            AgentId::Aider,
            "/home/dev/code/app/.aider.chat.history.md",
            Kind::Sessions,
            620_000,
            1,
            7,
            Risk::Keep,
            OrphanStatus::NotApplicable,
            "append-only chat transcript",
        ),
    ]
}

pub fn fixture_state(dir: &Path) -> AppState {
    AppState::new(
        dir.to_path_buf(),
        Config::default(),
        dir.join("config.toml"),
        TrashIndex::default(),
        dir.join("trash"),
        dir.join("index.json"),
    )
}

/// A state pre-loaded with [`sample_targets`], ready to render any of the five main views.
pub fn populated_state(dir: &Path) -> AppState {
    let mut state = fixture_state(dir);
    state.targets = sample_targets();
    state
}

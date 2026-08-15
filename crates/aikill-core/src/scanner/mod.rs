//! Per-agent scanning: the `AgentAdapter` trait, its reference implementations, and the
//! multi-threaded orchestration that streams their combined results back to the caller.

mod aider;
mod amp;
mod claude;
mod cline;
mod codex;
mod continue_agent;
mod copilot;
mod cursor;
mod devin;
mod factory_droid;
mod gemini;
mod goose;
mod junie;
mod kilocode;
mod opencode;
mod qwen;
mod rovodev;
mod trae;
mod windsurf;
mod zed;

pub use aider::AiderAdapter;
pub use amp::AmpAdapter;
pub use claude::ClaudeAdapter;
pub use cline::ClineAdapter;
pub use codex::CodexAdapter;
pub use continue_agent::ContinueAdapter;
pub use copilot::CopilotAdapter;
pub use cursor::CursorAdapter;
pub use devin::DevinAdapter;
pub use factory_droid::FactoryDroidAdapter;
pub use gemini::GeminiAdapter;
pub use goose::GooseAdapter;
pub use junie::JunieAdapter;
pub use kilocode::KilocodeAdapter;
pub use opencode::OpencodeAdapter;
pub use qwen::QwenAdapter;
pub use rovodev::RovodevAdapter;
pub use trae::TraeAdapter;
pub use windsurf::WindsurfAdapter;
pub use zed::ZedAdapter;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::SystemTime;

use crate::model::{AgentId, Kind, OrphanStatus, Risk, Target};

/// An error raised while a single adapter scans its agent's state.
#[derive(Debug, Clone)]
pub struct ScanError {
    pub message: String,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ScanError {}

impl From<std::io::Error> for ScanError {
    fn from(err: std::io::Error) -> Self {
        Self {
            message: err.to_string(),
        }
    }
}

impl From<rusqlite::Error> for ScanError {
    fn from(err: rusqlite::Error) -> Self {
        Self {
            message: err.to_string(),
        }
    }
}

/// The trait every per-agent adapter implements to discover its `Target`s.
///
/// Reports them by pushing onto `tx` as it walks the filesystem or queries its store, rather than
/// returning a batch `Vec<Target>` — this is what lets the scan stream results to the UI as they
/// are found instead of waiting for the full scan to finish. `home` is the `$HOME`-equivalent base
/// every adapter's fixed global paths hang off (overridable via the CLI's `--root`, or a fixture
/// directory in tests) — not a free-form scan root.
///
/// Any agent-specific quirk (e.g. Devin's content-sniffing check to distinguish its own config
/// from an unrelated third-party tool's file at the same path) lives inside that agent's adapter,
/// not as a trait method — the trait itself stays uniform across every agent.
pub trait AgentAdapter: Send + Sync {
    fn agent_id(&self) -> AgentId;

    fn scan(&self, home: &Path, tx: &Sender<Target>) -> Result<(), ScanError>;
}

/// The outcome of [`scan`]: the streamed targets, plus any per-adapter scan errors collected
/// along the way. [`ScanOutcome::errors`] is only complete once `targets` has been drained to
/// `None` — each adapter records its error, if any, right before its thread exits, which is
/// guaranteed to happen before the last sender clone (and so `targets`) closes.
pub struct ScanOutcome {
    pub targets: Receiver<Target>,
    errors: Arc<Mutex<Vec<(AgentId, ScanError)>>>,
}

impl ScanOutcome {
    /// Errors collected from adapters whose scan failed, agent-tagged. Call only after `targets`
    /// has yielded `None` — see the struct docs.
    pub fn errors(&self) -> Vec<(AgentId, ScanError)> {
        self.errors.lock().unwrap().clone()
    }
}

/// Scans every adapter concurrently — one `std::thread::scope`d thread per adapter, no async
/// runtime or thread pool, matching the ~20 I/O-bound-adapters shape decided for this trait.
///
/// Returns immediately with a [`ScanOutcome`] whose `targets` the caller can iterate as results
/// stream in; the receiver yields `None` once every adapter has finished. An adapter whose scan
/// fails logs to stderr, records the error (see [`ScanOutcome::errors`]), and simply contributes
/// no further targets — one bad adapter never aborts the others.
pub fn scan(adapters: Vec<Box<dyn AgentAdapter>>, home: PathBuf) -> ScanOutcome {
    let (tx, rx) = mpsc::channel();
    let errors: Arc<Mutex<Vec<(AgentId, ScanError)>>> = Arc::new(Mutex::new(Vec::new()));
    let errors_for_scan = Arc::clone(&errors);
    thread::spawn(move || {
        thread::scope(|scope| {
            for adapter in &adapters {
                let tx = tx.clone();
                let home = &home;
                let errors = Arc::clone(&errors_for_scan);
                scope.spawn(move || {
                    if let Err(err) = adapter.scan(home, &tx) {
                        eprintln!("aikill: {} scan failed: {err}", adapter.agent_id());
                        errors.lock().unwrap().push((adapter.agent_id(), err));
                    }
                });
            }
        });
    });
    ScanOutcome {
        targets: rx,
        errors,
    }
}

/// The three reference adapters proving the trait against each storage-mechanism family found
/// across the 20-agent path-detection research: a pure filesystem walk (Claude Code), a
/// VS-Code-fork `state.vscdb` read (Cursor), and an agent-owned SQLite store (opencode). The
/// remaining 17 agents are mechanical repeats of one of these three patterns (scanner-adapters
/// batch tickets). Kept around as a smaller/faster set for tests or docs; `all_adapters()` is
/// what the CLI actually scans with.
pub fn reference_adapters() -> Vec<Box<dyn AgentAdapter>> {
    vec![
        Box::new(ClaudeAdapter),
        Box::new(CursorAdapter),
        Box::new(OpencodeAdapter),
    ]
}

/// Every `AgentAdapter` for the v1 20-agent scope (see the map's Notes), in the same order as
/// `AgentId`'s variants. This is what the CLI's scan path uses.
pub fn all_adapters() -> Vec<Box<dyn AgentAdapter>> {
    vec![
        Box::new(ClaudeAdapter),
        Box::new(CodexAdapter),
        Box::new(CopilotAdapter),
        Box::new(CursorAdapter),
        Box::new(GeminiAdapter),
        Box::new(AiderAdapter),
        Box::new(ContinueAdapter),
        Box::new(WindsurfAdapter),
        Box::new(AmpAdapter),
        Box::new(ClineAdapter),
        Box::new(ZedAdapter),
        Box::new(GooseAdapter),
        Box::new(OpencodeAdapter),
        Box::new(JunieAdapter),
        Box::new(DevinAdapter),
        Box::new(FactoryDroidAdapter),
        Box::new(RovodevAdapter),
        Box::new(KilocodeAdapter),
        Box::new(QwenAdapter),
        Box::new(TraeAdapter),
    ]
}

/// Aggregate size, file count, and newest mtime of every file under `path` (recursively).
fn dir_stats(path: &Path) -> (u64, u64, SystemTime) {
    let mut size = 0u64;
    let mut count = 0u64;
    let mut newest = SystemTime::UNIX_EPOCH;
    for entry in walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            size += meta.len();
            count += 1;
            if let Ok(modified) = meta.modified() {
                if modified > newest {
                    newest = modified;
                }
            }
        }
    }
    (size, count, newest)
}

/// Size, file count (always 1), and mtime of a single file.
fn file_stats(path: &Path) -> std::io::Result<(u64, u64, SystemTime)> {
    let meta = std::fs::metadata(path)?;
    let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    Ok((meta.len(), 1, modified))
}

/// Aggregates `dir_stats(path)` into a `Target` and pushes it. Silently drops the target if the
/// receiver has already been dropped (the consumer stopped listening — not an error).
#[allow(clippy::too_many_arguments)]
fn emit_dir(
    tx: &Sender<Target>,
    agent: AgentId,
    path: PathBuf,
    kind: Kind,
    risk: Risk,
    orphaned: OrphanStatus,
    note: impl Into<String>,
) {
    let (size_bytes, file_count, last_used) = dir_stats(&path);
    let target = Target::new(
        agent, path, kind, size_bytes, file_count, last_used, risk, orphaned, note,
    );
    let _ = tx.send(target);
}

/// `emit_dir`'s single-file counterpart. No-ops if `path`'s metadata can't be read.
#[allow(clippy::too_many_arguments)]
fn emit_file(
    tx: &Sender<Target>,
    agent: AgentId,
    path: PathBuf,
    kind: Kind,
    risk: Risk,
    orphaned: OrphanStatus,
    note: impl Into<String>,
) {
    let Ok((size_bytes, file_count, last_used)) = file_stats(&path) else {
        return;
    };
    let target = Target::new(
        agent, path, kind, size_bytes, file_count, last_used, risk, orphaned, note,
    );
    let _ = tx.send(target);
}

/// `workspace.json`'s `folder` (or `configuration`) key holds a `file://`/`vscode-remote://` URI
/// to the project a VS-Code-fork's `workspaceStorage/<hash>/` directory belongs to. Shared by
/// every VS-Code-fork adapter (Cursor, Copilot, Windsurf, Trae) — the mechanism is identical
/// across forks, only the base directory differs.
fn workspace_orphan_status(workspace_storage_dir: &Path) -> OrphanStatus {
    let workspace_json = workspace_storage_dir.join("workspace.json");
    let Ok(bytes) = std::fs::read(&workspace_json) else {
        return OrphanStatus::Unknown;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return OrphanStatus::Unknown;
    };
    let uri = value
        .get("folder")
        .or_else(|| value.get("configuration"))
        .and_then(|v| v.as_str());
    let Some(uri) = uri else {
        return OrphanStatus::Unknown;
    };
    let Some(raw_path) = uri.strip_prefix("file://") else {
        // vscode-remote:// or another non-local scheme — can't stat() it.
        return OrphanStatus::Unknown;
    };
    let path = percent_decode(raw_path);
    if Path::new(&path).exists() {
        OrphanStatus::NotOrphaned
    } else {
        OrphanStatus::Orphaned {
            confidence: crate::model::Confidence::Confirmed,
        }
    }
}

/// Minimal `%XX` percent-decoder for `file://` URIs found in VS-Code-fork `workspace.json` files
/// — avoids pulling in a whole URL-parsing crate for one field.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_orphan_status_unknown_without_workspace_json() {
        let dir = std::env::temp_dir().join("aikill-workspace-test-missing");
        assert_eq!(workspace_orphan_status(&dir), OrphanStatus::Unknown);
    }

    #[test]
    fn percent_decode_handles_spaces_and_plain_text() {
        assert_eq!(
            percent_decode("/Users/tine/My%20Project"),
            "/Users/tine/My Project"
        );
        assert_eq!(percent_decode("/plain/path"), "/plain/path");
    }
}

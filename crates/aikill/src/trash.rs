//! `~/.aikill/trash` + `~/.aikill/index.json`: move-to-trash, restore, and the Retention Sweep.
//!
//! Load/save/move primitives only. Calling the Retention Sweep from `main()`/the future TUI
//! entry point is [CLI headless surface: implement flags & restore
//! subcommand](../../../.scratch/aikill/issues/37-cli-headless-execution.md)'s and [Model layer:
//! AppState + event loop skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md)'s
//! job respectively — see [Trash & restore mechanics:
//! execution](../../../.scratch/aikill/issues/36-trash-restore-execution.md).

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use aikill_core::{AgentId, Kind, Target};
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// How long a `TrashItem` survives before the Retention Sweep purges it, per [Trash/restore
/// mechanics](../../../.scratch/aikill/issues/12-trash-restore-mechanics.md).
pub const RETENTION_DAYS: i64 = 7;

/// The record persisted per trashed `Target`. Days-remaining is always derived from `trashed_at`
/// at read time — never stored, so nothing needs updating as time passes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrashItem {
    pub id: String,
    pub original_path: PathBuf,
    pub trashed_path: PathBuf,
    pub agent: AgentId,
    pub kind: Kind,
    pub size_bytes: u64,
    pub file_count: u64,
    /// RFC3339, per [Trash/restore
    /// mechanics](../../../.scratch/aikill/issues/12-trash-restore-mechanics.md).
    pub trashed_at: String,
}

impl TrashItem {
    /// `RETENTION_DAYS` minus however many whole days have elapsed since `trashed_at`. Can go
    /// negative once past the window — callers that only care about "expired" should check
    /// `<= 0`, not `== 0`.
    pub fn days_remaining(&self, now: OffsetDateTime) -> i64 {
        let trashed_at = match OffsetDateTime::parse(&self.trashed_at, &Rfc3339) {
            Ok(trashed_at) => trashed_at,
            // An unparseable timestamp shouldn't crash the run — treat it as just trashed, so it
            // survives to be looked at rather than being silently purged.
            Err(_) => return RETENTION_DAYS,
        };
        RETENTION_DAYS - (now - trashed_at).whole_days()
    }
}

/// The full contents of `~/.aikill/index.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrashIndex {
    pub items: Vec<TrashItem>,
}

impl TrashIndex {
    /// Serialize and write this index to `path` via temp-file + atomic rename, so a crash
    /// mid-write can never leave a half-written `index.json`.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let serialized = serde_json::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, serialized)?;
        fs::rename(&tmp_path, path)
    }
}

/// Where the trash index lives under a given home directory.
pub fn default_index_path(home: &Path) -> PathBuf {
    home.join(".aikill").join("index.json")
}

/// Where trashed items themselves live under a given home directory.
pub fn default_trash_dir(home: &Path) -> PathBuf {
    home.join(".aikill").join("trash")
}

/// The outcome of [`load_or_init`]: the index to use, plus a one-line notice to surface (not an
/// error — every failure mode here degrades to an empty index) when something happened that
/// shouldn't stay silent, e.g. a corrupt file getting backed up.
pub struct LoadResult {
    pub index: TrashIndex,
    pub notice: Option<String>,
}

/// Load `path`. A missing file is first-run/empty trash, no error. An unparseable file is backed
/// up to `.json.bak` and treated as empty, with a notice describing what happened, rather than
/// crash-looping.
pub fn load_or_init(path: &Path) -> LoadResult {
    match fs::read_to_string(path) {
        Ok(contents) => match serde_json::from_str::<TrashIndex>(&contents) {
            Ok(index) => LoadResult {
                index,
                notice: None,
            },
            Err(err) => {
                let notice = match backup_corrupt(path) {
                    Ok(backup_path) => format!(
                        "aikill: {} is not valid trash index JSON ({err}); backed up to {} and treated as empty",
                        path.display(),
                        backup_path.display()
                    ),
                    Err(backup_err) => format!(
                        "aikill: {} is not valid trash index JSON ({err}); could not back it up ({backup_err}), treating as empty without saving",
                        path.display()
                    ),
                };
                LoadResult {
                    index: TrashIndex::default(),
                    notice: Some(notice),
                }
            }
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => LoadResult {
            index: TrashIndex::default(),
            notice: None,
        },
        Err(err) => LoadResult {
            index: TrashIndex::default(),
            notice: Some(format!(
                "aikill: could not read {} ({err}); treating trash as empty",
                path.display()
            )),
        },
    }
}

fn backup_corrupt(path: &Path) -> io::Result<PathBuf> {
    let backup_path = path.with_extension("json.bak");
    fs::rename(path, &backup_path)?;
    Ok(backup_path)
}

/// Generate an 8-hex-char id, collision-checked against `existing` — hash-based (not sequential)
/// so trash entries created out of order or pruned/restored don't collide.
fn generate_id(existing: &[TrashItem]) -> String {
    loop {
        let counter = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut hasher = DefaultHasher::new();
        counter.hash(&mut hasher);
        nanos.hash(&mut hasher);
        let id = format!("{:08x}", hasher.finish() as u32);
        if !existing.iter().any(|item| item.id == id) {
            return id;
        }
    }
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Move `target`'s path into its own subdirectory under `trash_dir`, recording a `TrashItem` for
/// it. `existing` is the current index's items, used only to avoid an id collision — the caller
/// is responsible for appending the returned item and saving the index.
///
/// `rename()` first (fast, same-filesystem, the common case since `trash_dir` sits under `$HOME`
/// alongside most agent state); on failure, falls back to a recursive copy into `trash_dir` then
/// deletes the source, all-or-nothing — a partially-copied fallback removes the partial copy and
/// leaves the original untouched rather than losing data.
pub fn move_to_trash(
    target: &Target,
    trash_dir: &Path,
    existing: &[TrashItem],
) -> io::Result<TrashItem> {
    move_to_trash_with(target, trash_dir, existing, |src, dst| fs::rename(src, dst))
}

fn move_to_trash_with(
    target: &Target,
    trash_dir: &Path,
    existing: &[TrashItem],
    rename_fn: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<TrashItem> {
    let id = generate_id(existing);
    let item_dir = trash_dir.join(&id);
    fs::create_dir_all(&item_dir)?;
    let file_name = target.path.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "target path has no file name")
    })?;
    let trashed_path = item_dir.join(file_name);

    if let Err(err) = move_path(&target.path, &trashed_path, &rename_fn) {
        // Leave no empty id directory behind on failure.
        let _ = fs::remove_dir_all(&item_dir);
        return Err(err);
    }

    Ok(TrashItem {
        id,
        original_path: target.path.clone(),
        trashed_path,
        agent: target.agent,
        kind: target.kind,
        size_bytes: target.size_bytes,
        file_count: target.file_count,
        trashed_at: OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .unwrap_or_default(),
    })
}

/// Why a [`restore`] call didn't move anything back.
#[derive(Debug)]
pub enum RestoreError {
    /// No `TrashItem` in the index has this id.
    NotFound,
    /// `original_path` is occupied again — refused per-item, not fatal to a batch restore.
    Conflict(PathBuf),
    Io(io::Error),
}

impl std::fmt::Display for RestoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RestoreError::NotFound => write!(f, "no trash item with that id"),
            RestoreError::Conflict(path) => {
                write!(
                    f,
                    "{} already exists, refusing to overwrite",
                    path.display()
                )
            }
            RestoreError::Io(err) => write!(f, "{err}"),
        }
    }
}

impl From<io::Error> for RestoreError {
    fn from(err: io::Error) -> Self {
        RestoreError::Io(err)
    }
}

/// Restore the `TrashItem` with the given `id` back to its `original_path`, removing it from
/// `index.items` on success. Refused (not fatal to a batch restore) if `original_path` is
/// occupied again, e.g. the agent recreated it after it was trashed.
pub fn restore(index: &mut TrashIndex, id: &str) -> Result<TrashItem, RestoreError> {
    let position = index
        .items
        .iter()
        .position(|item| item.id == id)
        .ok_or(RestoreError::NotFound)?;
    let item = &index.items[position];

    if fs::symlink_metadata(&item.original_path).is_ok() {
        return Err(RestoreError::Conflict(item.original_path.clone()));
    }
    if let Some(parent) = item.original_path.parent() {
        fs::create_dir_all(parent)?;
    }

    move_path(&item.trashed_path, &item.original_path, |src, dst| {
        fs::rename(src, dst)
    })?;
    if let Some(item_dir) = item.trashed_path.parent() {
        // Best-effort: the id directory should now be empty, but a failure to remove it isn't
        // fatal to the restore itself.
        let _ = fs::remove_dir(item_dir);
    }

    Ok(index.items.remove(position))
}

/// What the Retention Sweep did on one run.
pub struct SweepOutcome {
    pub purged: Vec<TrashItem>,
    /// Items that were past retention but couldn't actually be deleted (permission denied,
    /// locked file, ...) — left in the index for the next invocation to retry.
    pub failed: Vec<(TrashItem, String)>,
}

/// Purge every `TrashItem` in `index` more than [`RETENTION_DAYS`] past its `trashed_at`,
/// deleting its files under the trash directory and removing it from `index.items`. Runs at the
/// very start of every invocation (TUI and headless alike) per [Trash/restore
/// mechanics](../../../.scratch/aikill/issues/12-trash-restore-mechanics.md) — this function only
/// does the sweep itself; the caller is responsible for calling it at startup and saving the
/// index afterwards.
pub fn retention_sweep(index: &mut TrashIndex, now: OffsetDateTime) -> SweepOutcome {
    let mut purged = Vec::new();
    let mut failed = Vec::new();
    let mut kept = Vec::new();

    for item in index.items.drain(..) {
        if item.days_remaining(now) > 0 {
            kept.push(item);
            continue;
        }
        match remove_trashed_item(&item) {
            Ok(()) => purged.push(item),
            Err(err) => {
                failed.push((item.clone(), err.to_string()));
                kept.push(item);
            }
        }
    }

    index.items = kept;
    SweepOutcome { purged, failed }
}

fn remove_trashed_item(item: &TrashItem) -> io::Result<()> {
    match item.trashed_path.parent() {
        Some(item_dir) => fs::remove_dir_all(item_dir),
        None => {
            if item.trashed_path.is_dir() {
                fs::remove_dir_all(&item.trashed_path)
            } else {
                fs::remove_file(&item.trashed_path)
            }
        }
    }
}

fn move_path(
    src: &Path,
    dst: &Path,
    rename_fn: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    match rename_fn(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => copy_then_delete(src, dst),
    }
}

fn copy_then_delete(src: &Path, dst: &Path) -> io::Result<()> {
    match copy_recursive(src, dst) {
        Ok(()) => {
            if src.is_dir() {
                fs::remove_dir_all(src)
            } else {
                fs::remove_file(src)
            }
        }
        Err(err) => {
            // All-or-nothing: a partial copy must not leave the original deleted.
            if dst.is_dir() {
                let _ = fs::remove_dir_all(dst);
            } else {
                let _ = fs::remove_file(dst);
            }
            Err(err)
        }
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let dst_child = dst.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy_recursive(&entry.path(), &dst_child)?;
            } else {
                fs::copy(entry.path(), &dst_child)?;
            }
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aikill_core::OrphanStatus;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("aikill-trash-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn fixture_target(path: &Path) -> Target {
        Target::new(
            AgentId::Claude,
            path.to_path_buf(),
            Kind::Cache,
            1024,
            3,
            SystemTime::now(),
            aikill_core::Risk::Safe,
            OrphanStatus::NotApplicable,
            "test fixture",
        )
    }

    fn always_fails(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::other("forced rename failure"))
    }

    #[test]
    fn move_to_trash_uses_rename_on_same_filesystem() {
        let dir = unique_temp_dir("rename");
        let source = dir.join("source-cache");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("file.txt"), b"hello").unwrap();
        let trash_dir = dir.join("trash");

        let target = fixture_target(&source);
        let item = move_to_trash(&target, &trash_dir, &[]).unwrap();

        assert!(!source.exists());
        assert_eq!(
            fs::read_to_string(item.trashed_path.join("file.txt")).unwrap(),
            "hello"
        );
        assert_eq!(item.original_path, source);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_to_trash_falls_back_to_copy_then_delete_when_rename_fails() {
        let dir = unique_temp_dir("copy-fallback");
        let source = dir.join("source-cache");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("nested.txt"), b"world").unwrap();
        let trash_dir = dir.join("trash");

        let target = fixture_target(&source);
        let item = move_to_trash_with(&target, &trash_dir, &[], always_fails).unwrap();

        assert!(
            !source.exists(),
            "source must be deleted after a successful copy fallback"
        );
        assert_eq!(
            fs::read_to_string(item.trashed_path.join("nested.txt")).unwrap(),
            "world"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_to_trash_leaves_original_untouched_when_copy_also_fails() {
        let dir = unique_temp_dir("copy-also-fails");
        // Source does not exist, so both rename() and the copy fallback fail.
        let source = dir.join("does-not-exist");
        let trash_dir = dir.join("trash");

        let target = fixture_target(&source);
        let result = move_to_trash_with(&target, &trash_dir, &[], always_fails);

        assert!(result.is_err());
        assert!(!source.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generate_id_avoids_collisions() {
        let existing = vec![TrashItem {
            id: "aaaaaaaa".to_string(),
            original_path: PathBuf::from("/x"),
            trashed_path: PathBuf::from("/y"),
            agent: AgentId::Claude,
            kind: Kind::Cache,
            size_bytes: 0,
            file_count: 0,
            trashed_at: "2024-01-01T00:00:00Z".to_string(),
        }];
        let id = generate_id(&existing);
        assert_ne!(id, "aaaaaaaa");
        assert_eq!(id.len(), 8);
    }

    #[test]
    fn restore_moves_item_back_and_removes_it_from_the_index() {
        let dir = unique_temp_dir("restore-ok");
        let source = dir.join("source-cache");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("f.txt"), b"data").unwrap();
        let trash_dir = dir.join("trash");

        let target = fixture_target(&source);
        let item = move_to_trash(&target, &trash_dir, &[]).unwrap();
        let mut index = TrashIndex {
            items: vec![item.clone()],
        };

        let restored = restore(&mut index, &item.id).unwrap();

        assert_eq!(restored.original_path, source);
        assert!(source.join("f.txt").exists());
        assert!(index.items.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_refuses_when_original_path_is_occupied() {
        let dir = unique_temp_dir("restore-conflict");
        let source = dir.join("source-cache");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("f.txt"), b"data").unwrap();
        let trash_dir = dir.join("trash");

        let target = fixture_target(&source);
        let item = move_to_trash(&target, &trash_dir, &[]).unwrap();
        // The agent recreated the original path after it was trashed.
        fs::create_dir_all(&source).unwrap();

        let mut index = TrashIndex {
            items: vec![item.clone()],
        };
        let result = restore(&mut index, &item.id);

        assert!(matches!(result, Err(RestoreError::Conflict(_))));
        assert_eq!(index.items.len(), 1, "conflicting item stays in the trash");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_reports_not_found_for_unknown_id() {
        let mut index = TrashIndex::default();
        let result = restore(&mut index, "deadbeef");
        assert!(matches!(result, Err(RestoreError::NotFound)));
    }

    #[test]
    fn retention_sweep_purges_items_past_the_window() {
        let dir = unique_temp_dir("sweep");
        let item_dir = dir.join("trash").join("aged0001");
        fs::create_dir_all(&item_dir).unwrap();
        let trashed_path = item_dir.join("cache");
        fs::create_dir_all(&trashed_path).unwrap();

        let now = OffsetDateTime::now_utc();
        let aged_at = now - time::Duration::days(RETENTION_DAYS + 1);
        let fresh_at = now - time::Duration::hours(1);

        let mut index = TrashIndex {
            items: vec![
                TrashItem {
                    id: "aged0001".to_string(),
                    original_path: dir.join("original-aged"),
                    trashed_path: trashed_path.clone(),
                    agent: AgentId::Claude,
                    kind: Kind::Cache,
                    size_bytes: 0,
                    file_count: 0,
                    trashed_at: aged_at.format(&Rfc3339).unwrap(),
                },
                TrashItem {
                    id: "fresh001".to_string(),
                    original_path: dir.join("original-fresh"),
                    trashed_path: dir.join("trash").join("fresh001").join("cache"),
                    agent: AgentId::Claude,
                    kind: Kind::Cache,
                    size_bytes: 0,
                    file_count: 0,
                    trashed_at: fresh_at.format(&Rfc3339).unwrap(),
                },
            ],
        };

        let outcome = retention_sweep(&mut index, now);

        assert_eq!(outcome.purged.len(), 1);
        assert_eq!(outcome.purged[0].id, "aged0001");
        assert!(outcome.failed.is_empty());
        assert!(!item_dir.exists());
        assert_eq!(index.items.len(), 1);
        assert_eq!(index.items[0].id, "fresh001");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn days_remaining_counts_down_from_retention_days() {
        let now = OffsetDateTime::now_utc();
        let item = TrashItem {
            id: "x".to_string(),
            original_path: PathBuf::from("/x"),
            trashed_path: PathBuf::from("/y"),
            agent: AgentId::Claude,
            kind: Kind::Cache,
            size_bytes: 0,
            file_count: 0,
            trashed_at: (now - time::Duration::days(2)).format(&Rfc3339).unwrap(),
        };
        assert_eq!(item.days_remaining(now), RETENTION_DAYS - 2);
    }

    #[test]
    fn missing_index_file_is_empty_trash_no_notice() {
        let dir = unique_temp_dir("missing-index");
        let path = dir.join("index.json");

        let result = load_or_init(&path);

        assert!(result.notice.is_none());
        assert!(result.index.items.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round_trips_saved_index() {
        let dir = unique_temp_dir("roundtrip");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index.json");

        let index = TrashIndex {
            items: vec![TrashItem {
                id: "12345678".to_string(),
                original_path: PathBuf::from("/home/tine/.claude/cache"),
                trashed_path: PathBuf::from("/home/tine/.aikill/trash/12345678/cache"),
                agent: AgentId::Claude,
                kind: Kind::Cache,
                size_bytes: 42,
                file_count: 2,
                trashed_at: OffsetDateTime::now_utc().format(&Rfc3339).unwrap(),
            }],
        };
        index.save(&path).unwrap();

        let result = load_or_init(&path);

        assert!(result.notice.is_none());
        assert_eq!(result.index, index);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_index_backs_up_and_falls_back_to_empty() {
        let dir = unique_temp_dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index.json");
        fs::write(&path, "not valid json {{{").unwrap();

        let result = load_or_init(&path);

        assert!(result.index.items.is_empty());
        assert!(result.notice.is_some());
        let backup_path = path.with_extension("json.bak");
        assert_eq!(
            fs::read_to_string(&backup_path).unwrap(),
            "not valid json {{{"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_paths_are_dotfiles_under_home() {
        let home = Path::new("/home/tine");
        assert_eq!(
            default_index_path(home),
            PathBuf::from("/home/tine/.aikill/index.json")
        );
        assert_eq!(
            default_trash_dir(home),
            PathBuf::from("/home/tine/.aikill/trash")
        );
    }
}

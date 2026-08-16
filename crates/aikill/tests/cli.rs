//! Binary-level integration tests: spawn the built `aikill` binary via `std::process::Command`
//! (hand-rolled rather than pulling in `assert_cmd` — the workspace has stayed dependency-lean
//! throughout, and `Command` + `assert!` is only marginally more verbose here) against a fixture
//! `--root`, covering the class of wiring bug library-level unit tests can't see — see [CLI
//! headless surface: implement flags & restore subcommand](../../../.scratch/aikill/issues/37-cli-headless-execution.md)'s
//! own `--root`-binding bug, and [Testing strategy](../../../.scratch/aikill/issues/44-testing-strategy.md)'s
//! Q5.
//!
//! Integration tests can't import the binary crate's internal modules (no `lib.rs`), so this
//! builds its own tiny on-disk fixture tree directly, matching the Claude adapter's real paths —
//! independent from `src/test_fixtures.rs`, which is for in-memory `Target`/`AppState` fixtures
//! only.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn aikill_bin() -> &'static str {
    env!("CARGO_BIN_EXE_aikill")
}

fn fixture_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aikill-cli-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One regenerable Claude Code cache dir (`Kind::Cache`, `Risk::Safe`) under `--root`, per the
/// Claude adapter's real `~/.claude/shell-snapshots` path.
fn write_safe_target(root: &Path) -> PathBuf {
    let dir = root.join(".claude/shell-snapshots");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("entry.log"), b"snapshot data").unwrap();
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(aikill_bin())
        .args(args)
        .output()
        .expect("failed to run aikill binary")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn dry_run_plan_lists_the_safe_target_as_json() {
    let root = fixture_root("dry-run");
    let target_dir = write_safe_target(&root);

    let output = run(&["--root", root.to_str().unwrap(), "--safe", "--json"]);
    assert!(output.status.success(), "stderr: {}", stdout(&output));

    let targets: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let targets = targets.as_array().expect("plan is a JSON array");
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0]["risk"], "safe");
    assert_eq!(
        targets[0]["path"],
        target_dir.to_str().unwrap(),
        "plan target path should match the fixture's Safe target"
    );

    // A dry run (no --yes) must not touch anything.
    assert!(target_dir.is_dir());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn restore_list_is_empty_json_array_for_a_fresh_root() {
    let root = fixture_root("restore-list-empty");
    std::fs::create_dir_all(&root).unwrap();

    let output = run(&[
        "--root",
        root.to_str().unwrap(),
        "restore",
        "--list",
        "--json",
    ]);
    assert!(output.status.success(), "stderr: {}", stdout(&output));
    assert_eq!(stdout(&output).trim(), "[]");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn full_round_trip_delete_trash_then_restore() {
    let root = fixture_root("round-trip");
    let target_dir = write_safe_target(&root);

    // --yes executes: the Safe target moves to trash, not a permanent delete.
    let delete_output = run(&[
        "--root",
        root.to_str().unwrap(),
        "--safe",
        "--yes",
        "--json",
    ]);
    assert!(
        delete_output.status.success(),
        "stderr: {}",
        stdout(&delete_output)
    );
    assert!(
        !target_dir.exists(),
        "the Safe target should have moved out of its original path"
    );

    let executed: serde_json::Value = serde_json::from_str(&stdout(&delete_output)).unwrap();
    assert_eq!(executed["summary"]["count"], 1);
    assert_eq!(executed["summary"]["errors"], 0);
    assert_eq!(executed["targets"][0]["deleted"], true);

    // The trash now has exactly one item.
    let list_output = run(&[
        "--root",
        root.to_str().unwrap(),
        "restore",
        "--list",
        "--json",
    ]);
    assert!(list_output.status.success());
    let items: serde_json::Value = serde_json::from_str(&stdout(&list_output)).unwrap();
    let items = items.as_array().expect("trash list is a JSON array");
    assert_eq!(items.len(), 1);
    let id = items[0]["id"].as_str().expect("trash item id").to_string();

    // Restore it back to its original path.
    let restore_output = run(&[
        "--root",
        root.to_str().unwrap(),
        "restore",
        &id,
        "--yes",
        "--json",
    ]);
    assert!(
        restore_output.status.success(),
        "stderr: {}",
        stdout(&restore_output)
    );
    assert!(
        target_dir.is_dir(),
        "restore should have recreated the original directory"
    );
    assert!(target_dir.join("entry.log").is_file());

    // The trash is empty again.
    let final_list = run(&[
        "--root",
        root.to_str().unwrap(),
        "restore",
        "--list",
        "--json",
    ]);
    assert_eq!(stdout(&final_list).trim(), "[]");

    let _ = std::fs::remove_dir_all(&root);
}

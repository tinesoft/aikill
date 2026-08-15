use std::path::PathBuf;

use clap::Parser;

// Not wired into `main()` yet — the `--config` flag and `t`/`T` toggle wiring land in
// [CLI headless surface: implement flags & restore subcommand](../../../.scratch/aikill/issues/37-cli-headless-execution.md)
// and [Model layer: AppState + event loop skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md).
#[allow(dead_code)]
mod config;

// Not wired into `main()` yet — calling the Retention Sweep and the `restore` subcommand land in
// [CLI headless surface: implement flags & restore subcommand](../../../.scratch/aikill/issues/37-cli-headless-execution.md)
// and [Model layer: AppState + event loop skeleton](../../../.scratch/aikill/issues/38-model-layer-appstate.md).
#[allow(dead_code)]
mod trash;

/// Scan, size, triage, and safely delete leftover state from AI coding agents.
#[derive(Parser)]
#[command(name = "aikill", version, about)]
struct Cli {
    /// Dump every discovered target as JSON instead of launching the TUI.
    #[arg(long)]
    json: bool,
}

fn main() {
    let cli = Cli::parse();

    if cli.json {
        run_json_scan();
    }

    // No headless flag present — TUI launch isn't implemented yet (waits on the model layer
    // being built out per the map's "Not yet specified").
}

fn run_json_scan() {
    let home = home_dir();
    let rx = aikill_core::scan(aikill_core::all_adapters(), home);
    let targets: Vec<aikill_core::Target> = rx.into_iter().collect();
    let targets = aikill_core::model::dedup_rules_files(targets);
    match serde_json::to_string_pretty(&targets) {
        Ok(json) => println!("{json}"),
        Err(err) => {
            eprintln!("aikill: failed to serialize scan results: {err}");
            std::process::exit(2);
        }
    }
}

#[cfg(windows)]
fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

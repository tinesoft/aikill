use clap::Parser;

/// Scan, size, triage, and safely delete leftover state from AI coding agents.
#[derive(Parser)]
#[command(name = "aikill", version, about)]
struct Cli;

fn main() {
    Cli::parse();
}

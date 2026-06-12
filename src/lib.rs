//! Verdikt — a game-agnostic mod conflict analysis engine.
//!
//! Ingests mods, builds a conflict graph from file structure, and reports it.
//! This library crate exposes the engine; the `verdikt` binary is a thin CLI
//! wrapper over [`run`].

pub mod cli;
pub mod diffing;
pub mod error;
pub mod graph;
pub mod ingestion;
pub mod manifest;
pub mod output;
pub mod scoring;

use clap::Parser;
use cli::{CheckArgs, Cli, Command};
use error::VerdiktError;
use graph::types::ConflictReport;
use manifest::ModManifest;
use std::collections::HashMap;

/// Parse arguments and run the requested command, returning the process exit code.
pub fn run() -> Result<i32, VerdiktError> {
    let cli = Cli::parse();
    match cli.command {
        Command::Check(args) => run_check(args),
    }
}

/// Execute the `check` subcommand.
pub fn run_check(args: CheckArgs) -> Result<i32, VerdiktError> {
    let paths = ingestion::resolve_mod_paths(&args.paths)?;

    // Partial-failure handling: warn and continue past unreadable mods (§5).
    let mut mods: Vec<ModManifest> = Vec::new();
    for path in &paths {
        match ingestion::ingest(path) {
            Ok(m) => mods.push(m),
            Err(e) => eprintln!("warning: skipping {}: {}", path.display(), e),
        }
    }
    if mods.len() < 2 {
        return Err(VerdiktError::Usage(
            "need at least two mods to compare".to_string(),
        ));
    }

    ingestion::dedupe_names(&mut mods);

    let mut report = graph::build_graph(&mods);

    // Load order uses the unfiltered conflict set (§6.5).
    if args.suggest_order {
        report.suggested_order = Some(graph::suggest_order(&report));
    }

    // Severity filter applies after building (§6.4).
    report.conflicts.retain(|e| e.max_severity >= args.severity);

    if args.deep {
        populate_diffs(&mut report);
    }

    output::emit(&report, args.format, args.output)?;

    Ok(if report.conflicts.is_empty() { 0 } else { 1 })
}

/// Populate unified diffs for text/config conflict files in surviving edges.
fn populate_diffs(report: &mut ConflictReport) {
    let by_name: HashMap<&str, &ModManifest> =
        report.mods.iter().map(|m| (m.name.as_str(), m)).collect();
    for edge in report.conflicts.iter_mut() {
        let (Some(a), Some(b)) = (
            by_name.get(edge.mod_a.as_str()).copied(),
            by_name.get(edge.mod_b.as_str()).copied(),
        ) else {
            continue;
        };
        for f in edge.files.iter_mut() {
            if diffing::is_text_path(&f.path) {
                f.diff = diffing::deep_diff(a, b, &f.path);
            }
        }
    }
}

//! Command-line argument parsing (clap derive).

use crate::graph::types::Severity;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

/// Verdikt — a game-agnostic mod conflict analysis engine.
#[derive(Debug, Parser)]
#[command(name = "verdikt", version, about = "Know before you load.")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check two or more mods for file conflicts.
    Check(CheckArgs),
}

#[derive(Debug, Parser)]
pub struct CheckArgs {
    /// Mod archives and/or directories to compare. A single directory is
    /// treated as a folder of mods.
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,

    /// Report format written to stdout.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,

    /// Emit a graph export to stdout instead of a report.
    #[arg(long, value_enum, conflicts_with = "format")]
    pub output: Option<OutputKind>,

    /// Only report conflicts at or above this severity.
    #[arg(long, value_enum, default_value_t = Severity::Low)]
    pub severity: Severity,

    /// Embed line-level diffs for conflicting text/config files.
    #[arg(long)]
    pub deep: bool,

    /// Include a suggested load order in the report.
    #[arg(long = "suggest-order")]
    pub suggest_order: bool,
}

/// Report output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum Format {
    Text,
    Json,
}

/// Graph export format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum OutputKind {
    Dot,
    Mermaid,
}

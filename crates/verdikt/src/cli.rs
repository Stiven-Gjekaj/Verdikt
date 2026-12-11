//! The command line arguments.

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use verdikt_core::Severity;

/// Find file conflicts between game mods before you load them.
#[derive(Debug, Parser)]
#[command(name = "verdikt", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Compare two or more mods and report the conflicts.
    ///
    /// The order of the mods is the load order: a mod later in the list wins
    /// a conflict. One folder argument is a folder of mods. Its mods load in
    /// name order.
    Check(CheckArgs),
}

/// The arguments that select and read the mods.
#[derive(Debug, Args)]
pub struct InputArgs {
    /// Mod archives (zip, 7z, BSA, BA2) and mod folders, in load order.
    #[arg(required = true, value_name = "MOD")]
    pub paths: Vec<PathBuf>,

    /// The game profile: generic or bethesda.
    #[arg(long, short = 'g', default_value = "generic", value_name = "NAME")]
    pub game: String,

    /// A game profile in TOML. It replaces --game.
    #[arg(long, value_name = "FILE")]
    pub profile: Option<PathBuf>,

    /// Skip the files that match this glob. Use it more than one time for
    /// more globs.
    #[arg(long, value_name = "GLOB")]
    pub ignore: Vec<String>,

    /// Do not use the default ignore list (readme files, fomod, and others).
    #[arg(long)]
    pub no_default_ignores: bool,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    #[command(flatten)]
    pub input: InputArgs,

    /// Show only the conflicts at or above this severity.
    #[arg(long, short = 's', value_enum, default_value_t = SeverityArg::Low)]
    pub severity: SeverityArg,

    /// Show the difference between the copies of text files. INI and JSON
    /// files get a key by key difference.
    #[arg(long, short = 'd')]
    pub deep: bool,

    /// Suggest a load order from plugin masters and file overlap.
    #[arg(long)]
    pub suggest_order: bool,

    /// Merge the copies of each INI file in conflict and write the merged
    /// files to this folder, for example `verdikt-patches`. Install the
    /// folder as a mod that loads last.
    #[arg(long, value_name = "DIR")]
    pub patch: Option<PathBuf>,

    /// The form of the report.
    #[arg(long, short = 'f', value_enum, default_value_t = FormatArg::Text)]
    pub format: FormatArg,

    /// When to use color in the text report.
    #[arg(long, value_enum, default_value_t = ColorArg::Auto)]
    pub color: ColorArg,
}

/// A severity on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SeverityArg {
    Low,
    Medium,
    High,
    Critical,
}

impl From<SeverityArg> for Severity {
    fn from(value: SeverityArg) -> Self {
        match value {
            SeverityArg::Low => Severity::Low,
            SeverityArg::Medium => Severity::Medium,
            SeverityArg::High => Severity::High,
            SeverityArg::Critical => Severity::Critical,
        }
    }
}

/// The form of the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    /// A report for people.
    Text,
    /// The full report as JSON, for other programs.
    Json,
    /// The conflict graph for Graphviz.
    Dot,
    /// The conflict graph for Mermaid.
    Mermaid,
}

/// When to use color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorArg {
    /// Use color when the output is a terminal and NO_COLOR is not set.
    Auto,
    Always,
    Never,
}

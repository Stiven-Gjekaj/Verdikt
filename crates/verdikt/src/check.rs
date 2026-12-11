//! The `check` command.

use crate::cli::{CheckArgs, FormatArg};
use crate::color::Paint;
use crate::input;
use std::io::Write;
use verdikt_core::{RunOptions, run};

/// Run the check. Return the exit code: 0 for no conflicts, 1 for conflicts.
pub fn check(args: CheckArgs) -> Result<i32, Box<dyn std::error::Error>> {
    let sources = input::sources(&args.input.paths)?;
    let profile = input::profile(&args.input)?;
    let options = RunOptions {
        profile: profile.clone(),
        extra_ignore: args.input.ignore.clone(),
        default_ignores: !args.input.no_default_ignores,
        min_severity: args.severity.into(),
        deep: args.deep,
        suggest_order: args.suggest_order,
        ..RunOptions::default()
    };
    let output = run(&sources, &options)?;
    let report = output.report;

    let text = match args.format {
        FormatArg::Text => {
            crate::render::text::render(&report, Paint::new(args.color), &profile.name)
        }
        FormatArg::Json => crate::render::json::render(&report),
        FormatArg::Dot => crate::render::dot::render(&report),
        FormatArg::Mermaid => crate::render::mermaid::render(&report),
    };
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(if report.conflicts.is_empty() { 0 } else { 1 })
}

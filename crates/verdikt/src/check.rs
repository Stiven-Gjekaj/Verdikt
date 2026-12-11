//! The `check` command.

use crate::cli::{CheckArgs, FormatArg};
use crate::color::Paint;
use crate::input;
use std::io::Write;
use std::path::Path;
use verdikt_core::{RunOptions, run};

/// Write the merged INI files under `dir` and note where each one went.
fn write_patches(
    dir: &Path,
    merged: &[(String, String)],
    report: &mut verdikt_core::Report,
) -> std::io::Result<()> {
    for (path, text) in merged {
        let target = dir.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, text)?;
        if let Some(note) = report.patches.iter_mut().find(|n| &n.path == path) {
            note.written_to = Some(target.display().to_string());
        }
    }
    Ok(())
}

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
        merge_ini: args.patch.is_some(),
        registry: (!args.no_registry).then(|| crate::registry::load().0),
    };
    let output = run(&sources, &options)?;
    let mut report = output.report;
    if let Some(dir) = &args.patch {
        write_patches(dir, &output.merged, &mut report)?;
    }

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

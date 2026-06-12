//! Colored terminal report renderer (§8.1).

use crate::error::VerdiktError;
use crate::graph::types::{ConflictReport, Severity};
use owo_colors::OwoColorize;
use std::io::Write;
use std::path::PathBuf;

fn io_err<E: Into<std::io::Error>>(e: E) -> VerdiktError {
    VerdiktError::Io {
        path: PathBuf::from("<stdout>"),
        source: e.into(),
    }
}

/// Color a severity label, or return it plain when color is disabled.
fn color_label(sev: Severity, color: bool) -> String {
    let label = sev.label();
    if !color {
        return label.to_string();
    }
    match sev {
        Severity::Critical => label.red().to_string(),
        Severity::High => label.yellow().to_string(),
        Severity::Medium => label.cyan().to_string(),
        Severity::Low => label.green().to_string(),
    }
}

/// Render the full terminal report to `writer`.
pub fn render<W: Write>(
    report: &ConflictReport,
    color: bool,
    writer: &mut W,
) -> Result<(), VerdiktError> {
    writeln!(writer, "Verdikt — {} mods analyzed", report.mods.len()).map_err(io_err)?;
    writeln!(writer).map_err(io_err)?;

    writeln!(writer, "CONFLICTS ({} pairs)", report.conflicts.len()).map_err(io_err)?;
    for edge in &report.conflicts {
        writeln!(writer).map_err(io_err)?;
        let unit = if edge.count == 1 { "file" } else { "files" };
        writeln!(
            writer,
            "  {} ↔ {}   {} {}   max severity: {}",
            edge.mod_a,
            edge.mod_b,
            edge.count,
            unit,
            color_label(edge.max_severity, color),
        )
        .map_err(io_err)?;
        for f in &edge.files {
            writeln!(
                writer,
                "    {:<40} {}",
                f.path,
                color_label(f.severity, color),
            )
            .map_err(io_err)?;
            if let Some(diff) = &f.diff {
                for line in diff.lines() {
                    writeln!(writer, "      {line}").map_err(io_err)?;
                }
            }
        }
    }

    if !report.redundancies.is_empty() {
        writeln!(writer).map_err(io_err)?;
        writeln!(writer, "REDUNDANT (identical copies, not conflicts)").map_err(io_err)?;
        for r in &report.redundancies {
            writeln!(writer, "  {} ↔ {}   {}", r.mod_a, r.mod_b, r.path).map_err(io_err)?;
        }
    }

    if let Some(order) = &report.suggested_order {
        writeln!(writer).map_err(io_err)?;
        writeln!(writer, "Suggested load order: {}", order.join(" → ")).map_err(io_err)?;
    }

    writeln!(writer).map_err(io_err)?;
    let total_files: usize = report.conflicts.iter().map(|e| e.count).sum();
    writeln!(
        writer,
        "{} conflicting pairs, {} conflicting files.",
        report.conflicts.len(),
        total_files,
    )
    .map_err(io_err)?;

    Ok(())
}

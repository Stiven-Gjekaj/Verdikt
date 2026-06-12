//! Output dispatch: terminal report, JSON, or graph export.

pub mod cli_report;
pub mod dot;
pub mod json;
pub mod mermaid;

use crate::cli::{Format, OutputKind};
use crate::error::VerdiktError;
use crate::graph::types::ConflictReport;
use std::io::{IsTerminal, Write};

/// Write the report to stdout in the format selected by the CLI flags.
pub fn emit(
    report: &ConflictReport,
    format: Format,
    output: Option<OutputKind>,
) -> Result<(), VerdiktError> {
    let stdout = std::io::stdout();
    let mut handle = stdout.lock();

    // A graph export replaces the report entirely.
    if let Some(kind) = output {
        let text = match kind {
            OutputKind::Dot => dot::render(report),
            OutputKind::Mermaid => mermaid::render(report),
        };
        return handle
            .write_all(text.as_bytes())
            .map_err(|e| VerdiktError::Io {
                path: std::path::PathBuf::from("<stdout>"),
                source: e,
            });
    }

    match format {
        Format::Json => json::render(report, &mut handle),
        Format::Text => {
            let color = std::io::stdout().is_terminal();
            cli_report::render(report, color, &mut handle)
        }
    }
}

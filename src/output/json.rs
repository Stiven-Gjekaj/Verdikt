//! JSON serialization of the conflict report (§8.2).

use crate::error::VerdiktError;
use crate::graph::types::ConflictReport;
use std::io::Write;
use std::path::PathBuf;

/// Write the report as pretty-printed JSON to `writer`.
pub fn render<W: Write>(report: &ConflictReport, writer: &mut W) -> Result<(), VerdiktError> {
    serde_json::to_writer_pretty(&mut *writer, report).map_err(|e| VerdiktError::Io {
        path: PathBuf::from("<stdout>"),
        source: e.into(),
    })?;
    writeln!(writer).map_err(|e| VerdiktError::Io {
        path: PathBuf::from("<stdout>"),
        source: e,
    })
}

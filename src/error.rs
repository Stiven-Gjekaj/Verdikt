//! Unified error type for Verdikt.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum VerdiktError {
    #[error("unknown or unsupported archive format: {0}")]
    UnknownFormat(PathBuf),
    #[error("failed to read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("corrupt archive {path}: {reason}")]
    CorruptArchive { path: PathBuf, reason: String },
    #[error("{0}")]
    Usage(String),
}

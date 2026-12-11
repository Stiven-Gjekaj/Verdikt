//! The error type of the engine.

use std::path::PathBuf;

/// An error that stops the work on one mod or on the full run.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The engine cannot read a file on disk.
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// The data of an archive is not correct.
    #[error("{name} is not a valid archive: {reason}")]
    Corrupt { name: String, reason: String },

    /// The engine does not know the format of the file.
    #[error("{0} is not a zip, 7z, BSA, or BA2 archive, and it is not a folder")]
    UnknownFormat(String),

    /// Fewer than two mods could be read, so there is nothing to compare.
    #[error("need at least two mods to compare, but only {0} could be read")]
    NotEnoughMods(usize),

    /// A game profile or a registry file is not correct.
    #[error("{name}: {reason}")]
    Config { name: String, reason: String },
}

impl Error {
    pub(crate) fn corrupt(name: &str, reason: impl std::fmt::Display) -> Self {
        Error::Corrupt {
            name: name.to_string(),
            reason: reason.to_string(),
        }
    }
}

/// The result type of the engine.
pub type Result<T> = std::result::Result<T, Error>;

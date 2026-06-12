//! Manifest data structures: a `ModManifest` is the file-level fingerprint of one mod.

use serde::{Serialize, Serializer};
use std::path::PathBuf;

/// The on-disk shape a mod was ingested from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArchiveFormat {
    Zip,
    #[serde(rename = "sevenz")]
    SevenZ,
    Directory,
}

/// Serialize a 32-byte hash as a 64-character lowercase hex string.
fn hex_hash<S>(hash: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let mut s = String::with_capacity(64);
    for byte in hash {
        use std::fmt::Write;
        let _ = write!(s, "{byte:02x}");
    }
    serializer.serialize_str(&s)
}

/// One file inside a mod, identified by its normalized path and content hash.
#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    /// Normalized path (see `crate::ingestion::normalize_path`).
    pub path: String,
    pub size: u64,
    /// SHA-256 of the uncompressed content.
    #[serde(serialize_with = "hex_hash")]
    pub hash: [u8; 32],
}

/// The complete file manifest for one mod.
#[derive(Debug, Clone, Serialize)]
pub struct ModManifest {
    pub name: String,
    pub source_path: PathBuf,
    pub format: ArchiveFormat,
    /// Files sorted by path, ascending.
    pub files: Vec<FileEntry>,
}

//! Unpacked-directory reader (paths are relative to the mod root, §6.1).

use super::{finalize, hash_reader, normalize_path};
use crate::error::VerdiktError;
use crate::manifest::FileEntry;
use std::collections::BTreeMap;
use std::path::Path;
use walkdir::WalkDir;

/// Build the sorted file manifest for an unpacked mod directory.
pub fn read_manifest(root: &Path) -> Result<Vec<FileEntry>, VerdiktError> {
    let mut entries: BTreeMap<String, FileEntry> = BTreeMap::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(|e| VerdiktError::CorruptArchive {
            path: root.to_path_buf(),
            reason: e.to_string(),
        })?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        let Some(norm) = normalize_path(&rel.to_string_lossy()) else {
            continue;
        };
        let mut file = std::fs::File::open(entry.path()).map_err(|e| VerdiktError::Io {
            path: entry.path().to_path_buf(),
            source: e,
        })?;
        let (size, hash) = hash_reader(&mut file).map_err(|e| VerdiktError::Io {
            path: entry.path().to_path_buf(),
            source: e,
        })?;
        entries.insert(
            norm.clone(),
            FileEntry {
                path: norm,
                size,
                hash,
            },
        );
    }
    Ok(finalize(entries))
}

/// Read one entry's bytes by normalized relative path. `None` if absent.
pub fn read_entry(root: &Path, inner_path: &str) -> Result<Option<Vec<u8>>, VerdiktError> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(|e| VerdiktError::CorruptArchive {
            path: root.to_path_buf(),
            reason: e.to_string(),
        })?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        if normalize_path(&rel.to_string_lossy()).as_deref() == Some(inner_path) {
            let bytes = std::fs::read(entry.path()).map_err(|e| VerdiktError::Io {
                path: entry.path().to_path_buf(),
                source: e,
            })?;
            return Ok(Some(bytes));
        }
    }
    Ok(None)
}

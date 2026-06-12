//! `.zip` / `.pak` (zip-based) reader.

use super::{finalize, hash_reader, normalize_path};
use crate::error::VerdiktError;
use crate::manifest::FileEntry;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

fn open(path: &Path) -> Result<ZipArchive<std::fs::File>, VerdiktError> {
    let file = std::fs::File::open(path).map_err(|e| VerdiktError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    ZipArchive::new(file).map_err(|e| VerdiktError::CorruptArchive {
        path: path.to_path_buf(),
        reason: e.to_string(),
    })
}

/// Build the sorted file manifest for a zip archive.
pub fn read_manifest(path: &Path) -> Result<Vec<FileEntry>, VerdiktError> {
    let mut archive = open(path)?;
    let mut entries: BTreeMap<String, FileEntry> = BTreeMap::new();
    for i in 0..archive.len() {
        let mut zf = archive
            .by_index(i)
            .map_err(|e| VerdiktError::CorruptArchive {
                path: path.to_path_buf(),
                reason: e.to_string(),
            })?;
        if zf.is_dir() {
            continue;
        }
        let Some(norm) = normalize_path(zf.name()) else {
            continue;
        };
        let (size, hash) = hash_reader(&mut zf).map_err(|e| VerdiktError::Io {
            path: path.to_path_buf(),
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

/// Extract one entry's bytes, matching by normalized path. `None` if absent.
pub fn read_entry(path: &Path, inner_path: &str) -> Result<Option<Vec<u8>>, VerdiktError> {
    let mut archive = open(path)?;
    for i in 0..archive.len() {
        let mut zf = archive
            .by_index(i)
            .map_err(|e| VerdiktError::CorruptArchive {
                path: path.to_path_buf(),
                reason: e.to_string(),
            })?;
        if zf.is_dir() {
            continue;
        }
        if normalize_path(zf.name()).as_deref() == Some(inner_path) {
            let mut buf = Vec::with_capacity(zf.size() as usize);
            zf.read_to_end(&mut buf).map_err(|e| VerdiktError::Io {
                path: path.to_path_buf(),
                source: e,
            })?;
            return Ok(Some(buf));
        }
    }
    Ok(None)
}

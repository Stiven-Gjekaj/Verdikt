//! `.7z` reader (via `sevenz-rust2`).

use super::{finalize, normalize_path};
use crate::error::VerdiktError;
use crate::manifest::FileEntry;
use sevenz_rust2::{ArchiveReader, Password};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

fn open(path: &Path) -> Result<ArchiveReader<std::fs::File>, VerdiktError> {
    ArchiveReader::open(path, Password::empty()).map_err(|e| VerdiktError::CorruptArchive {
        path: path.to_path_buf(),
        reason: e.to_string(),
    })
}

/// Build the sorted file manifest for a 7z archive.
pub fn read_manifest(path: &Path) -> Result<Vec<FileEntry>, VerdiktError> {
    let mut reader = open(path)?;
    let mut entries: BTreeMap<String, FileEntry> = BTreeMap::new();
    reader
        .for_each_entries(|entry, rdr| {
            if entry.is_directory {
                return Ok(true);
            }
            if let Some(norm) = normalize_path(&entry.name) {
                let mut hasher = Sha256::new();
                let mut size: u64 = 0;
                let mut buf = [0u8; 16 * 1024];
                loop {
                    let n = rdr.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    size += n as u64;
                    hasher.update(&buf[..n]);
                }
                let hash: [u8; 32] = hasher.finalize().into();
                entries.insert(
                    norm.clone(),
                    FileEntry {
                        path: norm,
                        size,
                        hash,
                    },
                );
            }
            Ok(true)
        })
        .map_err(|e| VerdiktError::CorruptArchive {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })?;
    Ok(finalize(entries))
}

/// Extract one entry's bytes, matching by normalized path. `None` if absent.
pub fn read_entry(path: &Path, inner_path: &str) -> Result<Option<Vec<u8>>, VerdiktError> {
    let mut reader = open(path)?;
    let mut found: Option<Vec<u8>> = None;
    reader
        .for_each_entries(|entry, rdr| {
            if entry.is_directory || found.is_some() {
                return Ok(true);
            }
            if normalize_path(&entry.name).as_deref() == Some(inner_path) {
                let mut buf = Vec::new();
                rdr.read_to_end(&mut buf)?;
                found = Some(buf);
            }
            Ok(true)
        })
        .map_err(|e| VerdiktError::CorruptArchive {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })?;
    Ok(found)
}

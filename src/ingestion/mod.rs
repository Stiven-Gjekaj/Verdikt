//! Format detection, mod-set resolution, and manifest construction.

pub mod directory;
pub mod sevenz;
pub mod zip;

use crate::error::VerdiktError;
use crate::manifest::{ArchiveFormat, FileEntry, ModManifest};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Archive extensions recognized when resolving a single mods-folder argument.
const ARCHIVE_EXTS: [&str; 3] = ["zip", "pak", "7z"];

/// Normalize a raw archive/directory path for cross-platform comparison.
///
/// Returns `None` for entries that are empty or represent a directory.
/// See spec §6.1: backslashes become slashes, a leading `./` and any leading
/// `/` are stripped, and the whole string is lowercased.
pub fn normalize_path(raw: &str) -> Option<String> {
    let mut s = raw.replace('\\', "/");
    loop {
        if let Some(rest) = s.strip_prefix("./") {
            s = rest.to_string();
        } else if let Some(rest) = s.strip_prefix('/') {
            s = rest.to_string();
        } else {
            break;
        }
    }
    if s.is_empty() || s.ends_with('/') {
        return None;
    }
    Some(s.to_lowercase())
}

/// Stream a reader to completion, returning its byte length and SHA-256 digest.
pub(crate) fn hash_reader<R: Read>(reader: &mut R) -> std::io::Result<(u64, [u8; 32])> {
    let mut hasher = Sha256::new();
    let mut size: u64 = 0;
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hasher.update(&buf[..n]);
    }
    Ok((size, hasher.finalize().into()))
}

/// Collapse a path→entry map into a sorted `Vec<FileEntry>`.
pub(crate) fn finalize(entries: BTreeMap<String, FileEntry>) -> Vec<FileEntry> {
    entries.into_values().collect()
}

/// Resolve CLI path arguments into the concrete set of mods to compare (§6.0).
pub fn resolve_mod_paths(args: &[PathBuf]) -> Result<Vec<PathBuf>, VerdiktError> {
    let mods = if args.len() == 1 && args[0].is_dir() {
        // Single directory → treat as a mods folder.
        let root = &args[0];
        let mut entries: Vec<PathBuf> = std::fs::read_dir(root)
            .map_err(|e| VerdiktError::Io {
                path: root.clone(),
                source: e,
            })?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                if p.is_dir() {
                    return true;
                }
                match p.extension().and_then(|e| e.to_str()) {
                    Some(ext) => ARCHIVE_EXTS.contains(&ext.to_lowercase().as_str()),
                    None => false,
                }
            })
            .collect();
        // Ascending filename order.
        entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        entries
    } else {
        args.to_vec()
    };

    if mods.len() < 2 {
        return Err(VerdiktError::Usage(
            "need at least two mods to compare".to_string(),
        ));
    }
    Ok(mods)
}

/// Detect a path's archive format by magic bytes (directories short-circuit).
pub fn detect_format(path: &Path) -> Result<ArchiveFormat, VerdiktError> {
    if path.is_dir() {
        return Ok(ArchiveFormat::Directory);
    }
    let mut file = std::fs::File::open(path).map_err(|e| VerdiktError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let mut magic = [0u8; 6];
    let n = read_up_to(&mut file, &mut magic).map_err(|e| VerdiktError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let magic = &magic[..n];
    if magic.starts_with(&[0x50, 0x4B, 0x03, 0x04]) || magic.starts_with(&[0x50, 0x4B, 0x05, 0x06])
    {
        Ok(ArchiveFormat::Zip)
    } else if magic.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Ok(ArchiveFormat::SevenZ)
    } else {
        Err(VerdiktError::UnknownFormat(path.to_path_buf()))
    }
}

/// Read up to `buf.len()` bytes, tolerating short files.
fn read_up_to<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let n = reader.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    Ok(filled)
}

/// Derive a mod's display name from its path (file stem or directory name, §6.2).
fn mod_name(path: &Path) -> String {
    if path.is_dir() {
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned())
    } else {
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned())
    }
}

/// Ingest a single mod into a `ModManifest`.
pub fn ingest(path: &Path) -> Result<ModManifest, VerdiktError> {
    let format = detect_format(path)?;
    let files = match format {
        ArchiveFormat::Zip => zip::read_manifest(path)?,
        ArchiveFormat::SevenZ => sevenz::read_manifest(path)?,
        ArchiveFormat::Directory => directory::read_manifest(path)?,
    };
    Ok(ModManifest {
        name: mod_name(path),
        source_path: path.to_path_buf(),
        format,
        files,
    })
}

/// Ensure mod names are unique, appending ` (2)`, ` (3)`, … in order (§6.2).
pub fn dedupe_names(mods: &mut [ModManifest]) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for m in mods.iter_mut() {
        let count = seen.entry(m.name.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            m.name = format!("{} ({})", m.name, *count);
        }
    }
}

/// Read one file's bytes from a mod by its normalized inner path (§6.6).
pub fn read_file(manifest: &ModManifest, inner_path: &str) -> Result<Vec<u8>, VerdiktError> {
    let found = match manifest.format {
        ArchiveFormat::Zip => zip::read_entry(&manifest.source_path, inner_path)?,
        ArchiveFormat::SevenZ => sevenz::read_entry(&manifest.source_path, inner_path)?,
        ArchiveFormat::Directory => directory::read_entry(&manifest.source_path, inner_path)?,
    };
    found.ok_or_else(|| VerdiktError::CorruptArchive {
        path: manifest.source_path.clone(),
        reason: format!("entry not found: {inner_path}"),
    })
}

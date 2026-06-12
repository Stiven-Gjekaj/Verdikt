//! Programmatic archive builders shared across integration tests.
//!
//! No binary fixtures are committed — every test input is generated at runtime.
//! Not every test binary uses every helper, so dead code is expected here.
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};

/// Create a zip at `dir/name` containing the given `(path, bytes)` entries.
pub fn make_zip(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    use zip::write::{SimpleFileOptions, ZipWriter};
    let path = dir.join(name);
    let file = std::fs::File::create(&path).unwrap();
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    for (entry, data) in files {
        writer.start_file(*entry, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
    path
}

/// Create a `.7z` archive at `dir/name` containing the given entries.
pub fn make_7z(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
    let path = dir.join(name);
    let mut writer = ArchiveWriter::create(&path).unwrap();
    for (entry, data) in files {
        writer
            .push_archive_entry(
                ArchiveEntry::new_file(entry),
                Some(std::io::Cursor::new(data.to_vec())),
            )
            .unwrap();
    }
    writer.finish().unwrap();
    path
}

/// Create an unpacked mod directory at `dir/name` with the given entries.
pub fn make_dir(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let root = dir.join(name);
    std::fs::create_dir_all(&root).unwrap();
    for (entry, data) in files {
        let full = root.join(entry);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, data).unwrap();
    }
    root
}

/// Write arbitrary bytes to `dir/name` (for corrupt/non-archive inputs).
pub fn write_raw(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

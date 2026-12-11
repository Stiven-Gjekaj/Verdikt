//! The reader for unpacked mod folders.

use super::EntrySink;
use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

/// Read each file under `root` and give it to the sink. The paths are
/// relative to `root`. The order is by name, so each run gives the same
/// result.
pub(crate) fn walk(root: &Path, sink: &mut dyn EntrySink) -> Result<()> {
    let mut files = Vec::new();
    collect(root, Path::new(""), &mut files)?;
    files.sort();
    for relative in files {
        let full = root.join(&relative);
        let mut file = std::fs::File::open(&full).map_err(|e| Error::Io {
            path: full.clone(),
            source: e,
        })?;
        let raw = relative.to_string_lossy().replace('\\', "/");
        sink.entry(&raw, &mut file)?;
    }
    Ok(())
}

/// Find the regular files under `dir`. The function does not follow
/// symbolic links, so a link loop cannot stop it.
fn collect(root: &Path, relative: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let dir = root.join(relative);
    let entries = std::fs::read_dir(&dir).map_err(|e| Error::Io {
        path: dir.clone(),
        source: e,
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| Error::Io {
            path: dir.clone(),
            source: e,
        })?;
        let kind = entry.file_type().map_err(|e| Error::Io {
            path: entry.path(),
            source: e,
        })?;
        let child = relative.join(entry.file_name());
        if kind.is_dir() {
            collect(root, &child, out)?;
        } else if kind.is_file() {
            out.push(child);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::tests::Collect;

    #[test]
    fn reads_files_relative_to_the_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("Textures/Sub")).unwrap();
        std::fs::write(dir.path().join("Textures/Sub/a.dds"), b"a").unwrap();
        std::fs::write(dir.path().join("b.esp"), b"b").unwrap();
        let mut sink = Collect::default();
        walk(dir.path(), &mut sink).unwrap();
        let paths: Vec<&str> = sink.0.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["Textures/Sub/a.dds", "b.esp"]);
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let mut sink = Collect::default();
        assert!(walk(Path::new("/no/such/folder/verdikt"), &mut sink).is_err());
    }
}

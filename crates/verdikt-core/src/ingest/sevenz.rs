//! The reader for 7z archives.

use super::EntrySink;
use crate::error::{Error, Result};
use sevenz_rust2::{ArchiveReader, Password};
use std::io::{Read, Seek};

/// Read each file of a 7z archive and give it to the sink.
pub(crate) fn walk<R: Read + Seek>(name: &str, reader: R, sink: &mut dyn EntrySink) -> Result<()> {
    let mut archive =
        ArchiveReader::new(reader, Password::empty()).map_err(|e| Error::corrupt(name, e))?;
    // One thread works in every target, the browser included.
    archive.set_thread_count(1);
    let mut failure: Option<Error> = None;
    archive
        .for_each_entries(|entry, data| {
            if entry.is_directory {
                return Ok(true);
            }
            match sink.entry(&entry.name, data) {
                Ok(()) => Ok(true),
                Err(e) => {
                    failure = Some(e);
                    Ok(false)
                }
            }
        })
        .map_err(|e| Error::corrupt(name, e))?;
    match failure {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ingest::tests::Collect;
    use std::io::Cursor;

    /// Build a 7z archive in memory.
    pub(crate) fn build(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for (path, data) in files {
            writer
                .push_archive_entry(
                    sevenz_rust2::ArchiveEntry::new_file(path),
                    Some(&mut &data[..]),
                )
                .unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn reads_files() {
        let bytes = build(&[("textures/a.dds", b"aaa"), ("b.esp", b"bb")]);
        let mut sink = Collect::default();
        walk("t.7z", Cursor::new(bytes), &mut sink).unwrap();
        assert_eq!(sink.0.len(), 2);
        assert_eq!(sink.get("textures/a.dds"), Some(&b"aaa"[..]));
        assert_eq!(sink.get("b.esp"), Some(&b"bb"[..]));
    }

    #[test]
    fn rejects_broken_data() {
        let mut sink = Collect::default();
        let data = vec![0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0, 4, 1, 2, 3];
        assert!(walk("t.7z", Cursor::new(data), &mut sink).is_err());
    }
}

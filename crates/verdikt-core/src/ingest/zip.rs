//! The reader for zip archives. Many games use zip for `.pak` files too.

use super::EntrySink;
use crate::error::{Error, Result};
use std::io::{Read, Seek};

/// Read each file of a zip archive and give it to the sink.
pub(crate) fn walk<R: Read + Seek>(name: &str, reader: R, sink: &mut dyn EntrySink) -> Result<()> {
    let mut archive = ::zip::ZipArchive::new(reader).map_err(|e| Error::corrupt(name, e))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| Error::corrupt(name, e))?;
        if file.is_dir() {
            continue;
        }
        let raw = match file.name() {
            Ok(text) => text.into_owned(),
            Err(_) => String::from_utf8_lossy(file.name_raw()).into_owned(),
        };
        sink.entry(&raw, &mut file)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ingest::tests::Collect;
    use std::io::{Cursor, Write};

    /// Build a zip archive in memory.
    pub(crate) fn build(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ::zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = ::zip::write::SimpleFileOptions::default()
            .compression_method(::zip::CompressionMethod::Deflated);
        for (path, data) in files {
            if path.ends_with('/') {
                writer.add_directory(*path, options).unwrap();
            } else {
                writer.start_file(*path, options).unwrap();
                writer.write_all(data).unwrap();
            }
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn reads_files_and_skips_folders() {
        let bytes = build(&[
            ("textures/", b""),
            ("textures/a.dds", b"aaa"),
            ("b.esp", b"b"),
        ]);
        let mut sink = Collect::default();
        walk("t.zip", Cursor::new(bytes), &mut sink).unwrap();
        assert_eq!(sink.0.len(), 2);
        assert_eq!(sink.get("textures/a.dds"), Some(&b"aaa"[..]));
    }

    #[test]
    fn rejects_broken_data() {
        let mut sink = Collect::default();
        let err = walk("t.zip", Cursor::new(b"PK\x03\x04junk".to_vec()), &mut sink);
        assert!(err.is_err());
    }
}

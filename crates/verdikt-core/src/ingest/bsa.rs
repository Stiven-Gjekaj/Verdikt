//! The reader for Bethesda Softworks Archives (`.bsa`).
//!
//! The reader supports version 103 (Oblivion), version 104 (Fallout 3,
//! Fallout: New Vegas, Skyrim), and version 105 (Skyrim Special Edition).

use super::EntrySink;
use super::bytes::{Le, read_exact_vec};
use crate::error::{Error, Result};
use flate2::read::ZlibDecoder;
use std::io::{Read, Seek, SeekFrom};

const FLAG_DIR_NAMES: u32 = 0x1;
const FLAG_FILE_NAMES: u32 = 0x2;
const FLAG_COMPRESSED: u32 = 0x4;
const FLAG_EMBED_NAMES: u32 = 0x100;

const SIZE_TOGGLE_COMPRESSION: u32 = 0x4000_0000;
const SIZE_MASK: u32 = 0x3FFF_FFFF;

struct Record {
    path: String,
    offset: u64,
    size: u32,
    compressed: bool,
}

/// Read each file of a BSA archive and give it to the sink.
pub(crate) fn walk<R: Read + Seek>(
    name: &str,
    reader: &mut R,
    sink: &mut dyn EntrySink,
) -> Result<()> {
    let bad = |reason: &str| Error::corrupt(name, reason);
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|e| Error::corrupt(name, e))?;
    let header = read_exact_vec(reader, 36).map_err(|_| bad("the header is too short"))?;
    let h = Le(&header);
    if &header[0..4] != b"BSA\0" {
        return Err(bad("the file does not start with BSA"));
    }
    let version = h.u32(4);
    if !matches!(version, 103..=105) {
        return Err(bad(&format!("version {version} is not supported")));
    }
    let folder_offset = h.u32(8) as u64;
    let flags = h.u32(12);
    let folder_count = h.u32(16) as usize;
    let file_count = h.u32(20) as usize;
    let file_names_length = h.u32(28) as usize;

    if flags & FLAG_DIR_NAMES == 0 || flags & FLAG_FILE_NAMES == 0 {
        return Err(bad("the archive does not store the names of its files"));
    }
    let default_compressed = flags & FLAG_COMPRESSED != 0;
    let embed_names = version >= 104 && flags & FLAG_EMBED_NAMES != 0;

    // The folder records. Version 105 uses 24 bytes and a 64-bit offset.
    let folder_record = if version == 105 { 24 } else { 16 };
    reader
        .seek(SeekFrom::Start(folder_offset))
        .map_err(|e| Error::corrupt(name, e))?;
    let folders = read_exact_vec(reader, folder_count * folder_record)
        .map_err(|_| bad("the folder records are cut short"))?;
    let counts: Vec<usize> = (0..folder_count)
        .map(|i| Le(&folders).u32(i * folder_record + 8) as usize)
        .collect();
    if counts.iter().sum::<usize>() != file_count {
        return Err(bad("the folder records do not agree with the file count"));
    }

    // The file record blocks come right after the folder records. Each block
    // starts with the folder name and then has one record for each file.
    let mut pending: Vec<(String, u64, u32)> = Vec::with_capacity(file_count);
    for count in counts {
        let len =
            read_exact_vec(reader, 1).map_err(|_| bad("a folder name is cut short"))?[0] as usize;
        let raw = read_exact_vec(reader, len).map_err(|_| bad("a folder name is cut short"))?;
        let folder = zstring(&raw);
        let records = read_exact_vec(reader, count * 16)
            .map_err(|_| bad("the file records are cut short"))?;
        for i in 0..count {
            let r = Le(&records);
            let size = r.u32(i * 16 + 8);
            let offset = r.u32(i * 16 + 12) as u64;
            pending.push((folder.clone(), offset, size));
        }
    }

    // The file names, in the same order as the records.
    let names = read_exact_vec(reader, file_names_length)
        .map_err(|_| bad("the file names are cut short"))?;
    let mut names = names.split(|b| *b == 0);
    let mut records = Vec::with_capacity(file_count);
    for (folder, offset, size) in pending {
        let file = names
            .next()
            .ok_or_else(|| bad("there are fewer file names than files"))?;
        let file = String::from_utf8_lossy(file).into_owned();
        let path = if folder.is_empty() || folder == "." {
            file
        } else {
            format!("{folder}\\{file}")
        };
        records.push(Record {
            path,
            offset,
            size: size & SIZE_MASK,
            compressed: default_compressed ^ (size & SIZE_TOGGLE_COMPRESSION != 0),
        });
    }

    for record in records {
        reader
            .seek(SeekFrom::Start(record.offset))
            .map_err(|e| Error::corrupt(name, e))?;
        let mut remaining = record.size as u64;
        if embed_names {
            let len = read_exact_vec(reader, 1).map_err(|_| bad("an embedded name is cut short"))?
                [0] as u64;
            reader
                .seek(SeekFrom::Current(len as i64))
                .map_err(|e| Error::corrupt(name, e))?;
            remaining = remaining
                .checked_sub(1 + len)
                .ok_or_else(|| bad("an embedded name is longer than its file"))?;
        }
        if record.compressed {
            // The first four bytes give the size after decompression.
            let _original =
                read_exact_vec(reader, 4).map_err(|_| bad("a compressed file is cut short"))?;
            remaining = remaining
                .checked_sub(4)
                .ok_or_else(|| bad("a compressed file is too short"))?;
            let packed = (&mut *reader).take(remaining);
            if version == 105 {
                let mut decoder = lz4_flex::frame::FrameDecoder::new(packed);
                sink.entry(&record.path, &mut decoder)?;
            } else {
                let mut decoder = ZlibDecoder::new(packed);
                sink.entry(&record.path, &mut decoder)?;
            }
        } else {
            let mut raw = (&mut *reader).take(remaining);
            sink.entry(&record.path, &mut raw)?;
        }
    }
    Ok(())
}

/// A BSA folder name ends with a zero byte.
fn zstring(raw: &[u8]) -> String {
    let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ingest::tests::Collect;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::{Cursor, Write};

    /// Build a BSA archive from the published format.
    ///
    /// `files` holds (folder, file name, content, compressed).
    pub(crate) fn build(version: u32, embed: bool, files: &[(&str, &str, &[u8], bool)]) -> Vec<u8> {
        /// A folder name with its files: name, content, compressed.
        type Folder<'a> = (&'a str, Vec<(&'a str, &'a [u8], bool)>);
        let mut folders: Vec<Folder> = Vec::new();
        for (folder, file, data, compressed) in files {
            match folders.iter_mut().find(|(f, _)| f == folder) {
                Some((_, list)) => list.push((file, data, *compressed)),
                None => folders.push((folder, vec![(file, data, *compressed)])),
            }
        }
        let flags = FLAG_DIR_NAMES | FLAG_FILE_NAMES | if embed { FLAG_EMBED_NAMES } else { 0 };
        let folder_record = if version == 105 { 24 } else { 16 };
        let folder_names_len: usize = folders.iter().map(|(f, _)| f.len() + 1).sum();
        let file_names: Vec<u8> = folders
            .iter()
            .flat_map(|(_, list)| list.iter())
            .flat_map(|(file, _, _)| file.bytes().chain(std::iter::once(0)))
            .collect();

        // Build the data block first, so the offsets are known.
        let blocks_len: usize = folders
            .iter()
            .map(|(f, list)| 1 + f.len() + 1 + list.len() * 16)
            .sum();
        let data_start = 36 + folders.len() * folder_record + blocks_len + file_names.len();
        let mut data = Vec::new();
        let mut sizes_offsets = Vec::new();
        for (folder, list) in &folders {
            for (file, content, compressed) in list {
                let start = data_start + data.len();
                if embed {
                    let full = format!("{folder}\\{file}");
                    data.push(full.len() as u8);
                    data.extend_from_slice(full.as_bytes());
                }
                if *compressed {
                    data.extend_from_slice(&(content.len() as u32).to_le_bytes());
                    if version == 105 {
                        let mut enc = lz4_flex::frame::FrameEncoder::new(Vec::new());
                        enc.write_all(content).unwrap();
                        data.extend(enc.finish().unwrap());
                    } else {
                        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
                        enc.write_all(content).unwrap();
                        data.extend(enc.finish().unwrap());
                    }
                } else {
                    data.extend_from_slice(content);
                }
                let mut size = (data_start + data.len() - start) as u32;
                if *compressed {
                    size |= SIZE_TOGGLE_COMPRESSION;
                }
                sizes_offsets.push((size, start as u32));
            }
        }

        let mut out = Vec::new();
        out.extend_from_slice(b"BSA\0");
        for v in [
            version,
            36,
            flags,
            folders.len() as u32,
            files.len() as u32,
            folder_names_len as u32,
            file_names.len() as u32,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&[0u8; 4]);
        for (_, list) in &folders {
            out.extend_from_slice(&0u64.to_le_bytes());
            out.extend_from_slice(&(list.len() as u32).to_le_bytes());
            if version == 105 {
                out.extend_from_slice(&[0u8; 4]);
                out.extend_from_slice(&0u64.to_le_bytes());
            } else {
                out.extend_from_slice(&0u32.to_le_bytes());
            }
        }
        let mut index = 0;
        for (folder, list) in &folders {
            out.push(folder.len() as u8 + 1);
            out.extend_from_slice(folder.as_bytes());
            out.push(0);
            for _ in list {
                let (size, offset) = sizes_offsets[index];
                index += 1;
                out.extend_from_slice(&0u64.to_le_bytes());
                out.extend_from_slice(&size.to_le_bytes());
                out.extend_from_slice(&offset.to_le_bytes());
            }
        }
        out.extend_from_slice(&file_names);
        assert_eq!(out.len(), data_start);
        out.extend(data);
        out
    }

    fn read(bytes: Vec<u8>) -> Collect {
        let mut sink = Collect::default();
        walk("test.bsa", &mut Cursor::new(bytes), &mut sink).unwrap();
        sink
    }

    #[test]
    fn reads_version_104_with_zlib() {
        let sink = read(build(
            104,
            false,
            &[
                ("textures\\rock", "a.dds", b"plain", false),
                ("textures\\rock", "b.dds", b"packed packed packed", true),
                ("meshes", "c.nif", b"mesh", true),
            ],
        ));
        assert_eq!(sink.0.len(), 3);
        assert_eq!(sink.get("textures\\rock\\a.dds"), Some(&b"plain"[..]));
        assert_eq!(
            sink.get("textures\\rock\\b.dds"),
            Some(&b"packed packed packed"[..])
        );
        assert_eq!(sink.get("meshes\\c.nif"), Some(&b"mesh"[..]));
    }

    #[test]
    fn reads_version_105_with_lz4_and_embedded_names() {
        let sink = read(build(
            105,
            true,
            &[
                ("scripts", "a.pex", b"script data", true),
                ("scripts", "b.pex", b"raw", false),
            ],
        ));
        assert_eq!(sink.get("scripts\\a.pex"), Some(&b"script data"[..]));
        assert_eq!(sink.get("scripts\\b.pex"), Some(&b"raw"[..]));
    }

    #[test]
    fn reads_version_103() {
        let sink = read(build(103, false, &[("sound", "x.wav", b"wave", true)]));
        assert_eq!(sink.get("sound\\x.wav"), Some(&b"wave"[..]));
    }

    #[test]
    fn rejects_bad_archives() {
        let mut sink = Collect::default();
        assert!(walk("x", &mut Cursor::new(b"BSA\0".to_vec()), &mut sink).is_err());
        let mut v = build(104, false, &[("a", "b.txt", b"x", false)]);
        v[4] = 99;
        assert!(walk("x", &mut Cursor::new(v), &mut sink).is_err());
        let v = build(104, false, &[("a", "b.txt", b"x", false)]);
        let cut = v[..40].to_vec();
        assert!(walk("x", &mut Cursor::new(cut), &mut sink).is_err());
    }
}

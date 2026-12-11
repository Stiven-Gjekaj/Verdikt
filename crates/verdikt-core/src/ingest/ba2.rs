//! The reader for Bethesda Archive 2 files (`.ba2`).
//!
//! The reader supports versions 1, 2, 3, 7, and 8 (Fallout 4, Fallout 76,
//! Starfield) with the GNRL type (general files) and the DX10 type
//! (textures).

use super::EntrySink;
use super::bytes::{Le, read_exact_vec};
use crate::error::{Error, Result};
use flate2::read::ZlibDecoder;
use std::io::{Cursor, Read, Seek, SeekFrom};

const GNRL_RECORD: usize = 36;
const DX10_RECORD: usize = 24;
const DX10_CHUNK: usize = 24;

/// How the data of each file is compressed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Codec {
    Zlib,
    Lz4Block,
}

struct Chunk {
    offset: u64,
    packed: u32,
    unpacked: u32,
}

struct Record {
    /// For a texture: the fields of the texture header that describe it.
    texture_header: Option<Vec<u8>>,
    chunks: Vec<Chunk>,
}

/// Read each file of a BA2 archive and give it to the sink.
pub(crate) fn walk<R: Read + Seek>(
    name: &str,
    reader: &mut R,
    sink: &mut dyn EntrySink,
) -> Result<()> {
    let bad = |reason: &str| Error::corrupt(name, reason);
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|e| Error::corrupt(name, e))?;
    let header = read_exact_vec(reader, 24).map_err(|_| bad("the header is too short"))?;
    let h = Le(&header);
    if &header[0..4] != b"BTDX" {
        return Err(bad("the file does not start with BTDX"));
    }
    let version = h.u32(4);
    let kind = &header[8..12];
    let file_count = h.u32(12) as usize;
    let name_table = h.u64(16);

    let codec = match version {
        1 | 7 | 8 => Codec::Zlib,
        2 => {
            read_exact_vec(reader, 8).map_err(|_| bad("the header is too short"))?;
            Codec::Zlib
        }
        3 => {
            let extra = read_exact_vec(reader, 12).map_err(|_| bad("the header is too short"))?;
            match Le(&extra).u32(8) {
                3 => Codec::Lz4Block,
                _ => Codec::Zlib,
            }
        }
        other => return Err(bad(&format!("version {other} is not supported"))),
    };

    let records = match kind {
        b"GNRL" => {
            read_general(reader, file_count).map_err(|_| bad("the file records are cut short"))?
        }
        b"DX10" => read_textures(reader, file_count)
            .map_err(|_| bad("the texture records are cut short"))?,
        _ => {
            return Err(bad(&format!(
                "the type {} is not supported",
                String::from_utf8_lossy(kind)
            )));
        }
    };

    reader
        .seek(SeekFrom::Start(name_table))
        .map_err(|e| Error::corrupt(name, e))?;
    let mut names = Vec::with_capacity(file_count.min(1 << 20));
    for _ in 0..file_count {
        let len = read_exact_vec(reader, 2).map_err(|_| bad("the name table is cut short"))?;
        let len = Le(&len).u16(0) as usize;
        let raw = read_exact_vec(reader, len).map_err(|_| bad("the name table is cut short"))?;
        names.push(String::from_utf8_lossy(&raw).into_owned());
    }

    for (path, record) in names.iter().zip(records) {
        let mut content = Vec::new();
        if let Some(header) = &record.texture_header {
            content.extend_from_slice(header);
        }
        for chunk in &record.chunks {
            reader
                .seek(SeekFrom::Start(chunk.offset))
                .map_err(|e| Error::corrupt(name, e))?;
            if chunk.packed == 0 {
                let raw = read_exact_vec(reader, chunk.unpacked as usize)
                    .map_err(|_| bad("a file is cut short"))?;
                content.extend(raw);
                continue;
            }
            let packed = read_exact_vec(reader, chunk.packed as usize)
                .map_err(|_| bad("a compressed file is cut short"))?;
            match codec {
                Codec::Zlib => {
                    let mut out = Vec::new();
                    ZlibDecoder::new(packed.as_slice())
                        .take(chunk.unpacked as u64)
                        .read_to_end(&mut out)
                        .map_err(|e| Error::corrupt(name, format!("{path}: {e}")))?;
                    content.extend(out);
                }
                Codec::Lz4Block => {
                    let out = lz4_flex::block::decompress(&packed, chunk.unpacked as usize)
                        .map_err(|e| Error::corrupt(name, format!("{path}: {e}")))?;
                    content.extend(out);
                }
            }
        }
        sink.entry(path, &mut Cursor::new(content))?;
    }
    Ok(())
}

fn read_general<R: Read>(reader: &mut R, count: usize) -> std::io::Result<Vec<Record>> {
    let mut out = Vec::with_capacity(count.min(1 << 20));
    for _ in 0..count {
        let raw = read_exact_vec(reader, GNRL_RECORD)?;
        let r = Le(&raw);
        out.push(Record {
            texture_header: None,
            chunks: vec![Chunk {
                offset: r.u64(16),
                packed: r.u32(24),
                unpacked: r.u32(28),
            }],
        });
    }
    Ok(out)
}

fn read_textures<R: Read>(reader: &mut R, count: usize) -> std::io::Result<Vec<Record>> {
    let mut out = Vec::with_capacity(count.min(1 << 20));
    for _ in 0..count {
        let raw = read_exact_vec(reader, DX10_RECORD)?;
        let chunk_count = raw[13] as usize;
        // Height, width, mip count, format, cube map flag, and tile mode
        // describe the texture. They go before the pixel data, so two
        // textures with the same pixels but another format do not agree.
        let texture_header = raw[16..24].to_vec();
        let mut chunks = Vec::with_capacity(chunk_count);
        for _ in 0..chunk_count {
            let c = read_exact_vec(reader, DX10_CHUNK)?;
            let c = Le(&c);
            chunks.push(Chunk {
                offset: c.u64(0),
                packed: c.u32(8),
                unpacked: c.u32(12),
            });
        }
        out.push(Record {
            texture_header: Some(texture_header),
            chunks,
        });
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ingest::tests::Collect;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    fn header(version: u32, kind: &[u8; 4], count: usize, lz4: bool) -> Vec<u8> {
        let mut out = b"BTDX".to_vec();
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(&(count as u32).to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes()); // name table, set later
        if version == 2 || version == 3 {
            out.extend_from_slice(&[0u8; 8]);
        }
        if version == 3 {
            out.extend_from_slice(&(if lz4 { 3u32 } else { 0 }).to_le_bytes());
        }
        out
    }

    fn finish(mut out: Vec<u8>, data: Vec<u8>, names: &[&str]) -> Vec<u8> {
        out.extend(data);
        let table = out.len() as u64;
        out[16..24].copy_from_slice(&table.to_le_bytes());
        for n in names {
            out.extend_from_slice(&(n.len() as u16).to_le_bytes());
            out.extend_from_slice(n.as_bytes());
        }
        out
    }

    /// Build a GNRL archive. `files` holds (path, content, compressed).
    pub(crate) fn build_general(version: u32, files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out = header(version, b"GNRL", files.len(), false);
        let data_start = out.len() + files.len() * GNRL_RECORD;
        let mut data = Vec::new();
        for (_, content, compressed) in files {
            let offset = (data_start + data.len()) as u64;
            let packed = if *compressed {
                let z = zlib(content);
                let len = z.len() as u32;
                data.extend(z);
                len
            } else {
                data.extend_from_slice(content);
                0
            };
            out.extend_from_slice(&[0u8; 4]); // name hash
            out.extend_from_slice(b"dds\0");
            out.extend_from_slice(&[0u8; 4]); // folder hash
            out.extend_from_slice(&0u32.to_le_bytes()); // flags
            out.extend_from_slice(&offset.to_le_bytes());
            out.extend_from_slice(&packed.to_le_bytes());
            out.extend_from_slice(&(content.len() as u32).to_le_bytes());
            out.extend_from_slice(&0xBAAD_F00Du32.to_le_bytes());
        }
        let names: Vec<&str> = files.iter().map(|f| f.0).collect();
        finish(out, data, &names)
    }

    /// Build a DX10 archive with one texture made of the given chunks.
    fn build_texture(version: u32, path: &str, chunks: &[&[u8]], lz4: bool) -> Vec<u8> {
        let mut out = header(version, b"DX10", 1, lz4);
        let data_start = out.len() + DX10_RECORD + chunks.len() * DX10_CHUNK;
        out.extend_from_slice(&[0u8; 12]);
        out.push(0); // unknown
        out.push(chunks.len() as u8);
        out.extend_from_slice(&(DX10_CHUNK as u16).to_le_bytes());
        out.extend_from_slice(&64u16.to_le_bytes()); // height
        out.extend_from_slice(&64u16.to_le_bytes()); // width
        out.extend_from_slice(&[7, 98, 0, 8]); // mips, format, cube, tile mode
        let mut data = Vec::new();
        for chunk in chunks {
            let offset = (data_start + data.len()) as u64;
            let packed = if lz4 {
                lz4_flex::block::compress(chunk)
            } else {
                zlib(chunk)
            };
            out.extend_from_slice(&offset.to_le_bytes());
            out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            out.extend_from_slice(&[0u8; 4]); // mips
            out.extend_from_slice(&0xBAAD_F00Du32.to_le_bytes());
            data.extend(packed);
        }
        finish(out, data, &[path])
    }

    fn read(bytes: Vec<u8>) -> Collect {
        let mut sink = Collect::default();
        walk("test.ba2", &mut Cursor::new(bytes), &mut sink).unwrap();
        sink
    }

    #[test]
    fn reads_general_files() {
        for version in [1, 2, 7, 8] {
            let sink = read(build_general(
                version,
                &[
                    ("Meshes\\a.nif", b"raw mesh", false),
                    ("Scripts\\b.pex", b"packed script packed", true),
                ],
            ));
            assert_eq!(
                sink.get("Meshes\\a.nif"),
                Some(&b"raw mesh"[..]),
                "v{version}"
            );
            assert_eq!(
                sink.get("Scripts\\b.pex"),
                Some(&b"packed script packed"[..])
            );
        }
    }

    #[test]
    fn reads_textures_with_zlib_and_lz4() {
        let zlib_sink = read(build_texture(
            1,
            "Textures\\a.dds",
            &[b"mip0 data", b"mip1"],
            false,
        ));
        let lz4_sink = read(build_texture(
            3,
            "Textures\\a.dds",
            &[b"mip0 data", b"mip1"],
            true,
        ));
        let a = zlib_sink.get("Textures\\a.dds").unwrap();
        let b = lz4_sink.get("Textures\\a.dds").unwrap();
        assert_eq!(a, b);
        assert!(a.ends_with(b"mip0 datamip1"));
    }

    #[test]
    fn texture_format_changes_the_content() {
        let a = read(build_texture(1, "t.dds", &[b"pixels"], false));
        let mut bytes = build_texture(1, "t.dds", &[b"pixels"], false);
        bytes[24 + 21] = 71; // another pixel format
        let b = read(bytes);
        assert_ne!(a.get("t.dds"), b.get("t.dds"));
    }

    #[test]
    fn rejects_bad_archives() {
        let mut sink = Collect::default();
        assert!(walk("x", &mut Cursor::new(b"BTDX".to_vec()), &mut sink).is_err());
        let mut v = build_general(1, &[("a", b"x", false)]);
        v[4] = 9;
        assert!(walk("x", &mut Cursor::new(v), &mut sink).is_err());
        let mut v = build_general(1, &[("a", b"x", false)]);
        v[8..12].copy_from_slice(b"GNMF");
        assert!(walk("x", &mut Cursor::new(v), &mut sink).is_err());
        let v = build_general(1, &[("a", b"x", false)]);
        assert!(walk("x", &mut Cursor::new(v[..30].to_vec()), &mut sink).is_err());
    }
}

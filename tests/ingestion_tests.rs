//! Ingestion: manifests are sorted, normalized, and correctly hashed across
//! all three formats; format detection trusts magic bytes, not extensions.

mod common;

use common::{make_7z, make_dir, make_zip, write_raw};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use verdikt::ingestion::{self, detect_format};
use verdikt::manifest::ArchiveFormat;

fn sha(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

fn paths(m: &verdikt::manifest::ModManifest) -> Vec<&str> {
    m.files.iter().map(|f| f.path.as_str()).collect()
}

#[test]
fn zip_manifest_sorted_normalized_hashed() {
    let td = TempDir::new().unwrap();
    let p = make_zip(
        td.path(),
        "ModA.zip",
        &[("b.txt", b"two"), ("a.txt", b"one")],
    );
    let m = ingestion::ingest(&p).unwrap();
    assert_eq!(m.format, ArchiveFormat::Zip);
    assert_eq!(m.name, "ModA");
    assert_eq!(paths(&m), vec!["a.txt", "b.txt"]); // sorted ascending
    assert_eq!(m.files[0].size, 3);
    assert_eq!(m.files[0].hash, sha(b"one"));
}

#[test]
fn sevenz_manifest_sorted_hashed() {
    let td = TempDir::new().unwrap();
    let p = make_7z(td.path(), "ModB.7z", &[("z.txt", b"zed"), ("m.txt", b"em")]);
    let m = ingestion::ingest(&p).unwrap();
    assert_eq!(m.format, ArchiveFormat::SevenZ);
    assert_eq!(paths(&m), vec!["m.txt", "z.txt"]);
    assert_eq!(m.files[1].size, 3);
    assert_eq!(m.files[1].hash, sha(b"zed"));
}

#[test]
fn directory_manifest_relative_and_hashed() {
    let td = TempDir::new().unwrap();
    let root = make_dir(
        td.path(),
        "ModC",
        &[("textures/rock.dds", b"pixels"), ("a.txt", b"hi")],
    );
    let m = ingestion::ingest(&root).unwrap();
    assert_eq!(m.format, ArchiveFormat::Directory);
    assert_eq!(m.name, "ModC");
    // Paths are relative to the mod root (no "ModC/" prefix), sorted.
    assert_eq!(paths(&m), vec!["a.txt", "textures/rock.dds"]);
    assert_eq!(m.files[1].size, 6);
    assert_eq!(m.files[1].hash, sha(b"pixels"));
}

#[test]
fn normalization_lowercases_and_flips_separators() {
    let td = TempDir::new().unwrap();
    // Backslashes and mixed case in a zip entry name.
    let p = make_zip(td.path(), "Mod.zip", &[("Textures\\Rock.DDS", b"x")]);
    let m = ingestion::ingest(&p).unwrap();
    assert_eq!(paths(&m), vec!["textures/rock.dds"]);
}

#[test]
fn pak_with_zip_magic_is_detected_as_zip() {
    let td = TempDir::new().unwrap();
    // A zip-format archive named .pak — detection is by magic bytes.
    let p = make_zip(td.path(), "Mod.pak", &[("a.txt", b"hi")]);
    assert_eq!(detect_format(&p).unwrap(), ArchiveFormat::Zip);
    let m = ingestion::ingest(&p).unwrap();
    assert_eq!(m.format, ArchiveFormat::Zip);
}

#[test]
fn renamed_text_file_is_rejected() {
    let td = TempDir::new().unwrap();
    // A plain text file with a .zip extension — not a real archive.
    let p = write_raw(td.path(), "fake.zip", b"this is not an archive");
    assert!(detect_format(&p).is_err());
    assert!(ingestion::ingest(&p).is_err());
}

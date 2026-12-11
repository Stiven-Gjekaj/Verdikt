//! The readers for each mod format.

use crate::error::{Error, Result};
use crate::manifest::{BuildOptions, Format, ManifestBuilder, ModManifest};
use std::collections::{BTreeSet, HashMap};
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

pub(crate) mod ba2;
pub(crate) mod bsa;
mod bytes;
mod folder;
mod sevenz;
pub(crate) mod zip;

/// Where the engine reads a mod from.
#[derive(Debug, Clone)]
pub enum ModSource {
    /// An archive or a folder on disk.
    Path(PathBuf),
    /// An archive in memory, for example a file that a user dropped on the
    /// web page.
    Bytes { name: String, data: Vec<u8> },
    /// A folder in memory: a list of relative paths and their content.
    Files {
        name: String,
        files: Vec<(String, Vec<u8>)>,
    },
}

impl ModSource {
    /// The name of the mod: the file name without the extension, or the
    /// folder name.
    pub fn mod_name(&self) -> String {
        match self {
            ModSource::Path(path) => {
                let part = if path.is_dir() {
                    path.file_name()
                } else {
                    path.file_stem()
                };
                part.map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string_lossy().into_owned())
            }
            ModSource::Bytes { name, .. } => match name.rsplit_once('.') {
                Some((stem, _)) if !stem.is_empty() => stem.to_string(),
                _ => name.clone(),
            },
            ModSource::Files { name, .. } => name.clone(),
        }
    }

    /// The source for people, for example the path on disk.
    pub fn label(&self) -> String {
        match self {
            ModSource::Path(path) => path.display().to_string(),
            ModSource::Bytes { name, .. } | ModSource::Files { name, .. } => name.clone(),
        }
    }

    /// The format of the source.
    pub fn format(&self) -> Result<Format> {
        match self {
            ModSource::Path(path) if path.is_dir() => Ok(Format::Folder),
            ModSource::Path(path) => {
                let mut file = std::fs::File::open(path).map_err(|e| Error::Io {
                    path: path.clone(),
                    source: e,
                })?;
                let mut magic = Vec::new();
                (&mut file)
                    .take(8)
                    .read_to_end(&mut magic)
                    .map_err(|e| Error::Io {
                        path: path.clone(),
                        source: e,
                    })?;
                detect(&magic).ok_or_else(|| Error::UnknownFormat(self.label()))
            }
            ModSource::Bytes { data, .. } => {
                detect(data).ok_or_else(|| Error::UnknownFormat(self.label()))
            }
            ModSource::Files { .. } => Ok(Format::Folder),
        }
    }
}

/// Read a mod and build its manifest.
pub fn ingest(source: &ModSource, options: &BuildOptions) -> Result<ModManifest> {
    let format = source.format()?;
    let mut builder = ManifestBuilder::new(options);
    walk(source, format, &mut builder)?;
    Ok(builder.finish(source.mod_name(), source.label(), format))
}

/// Read the full content of some loose files of a mod in one pass.
///
/// The result holds only the paths that the mod has.
pub fn read_files(
    source: &ModSource,
    options: &BuildOptions,
    paths: &BTreeSet<String>,
) -> Result<HashMap<String, Vec<u8>>> {
    if paths.is_empty() {
        return Ok(HashMap::new());
    }
    let format = source.format()?;
    let quiet = BuildOptions {
        expand_nested: false,
        read_plugins: false,
        ..options.clone()
    };
    let mut builder = ManifestBuilder::new(&quiet);
    builder.want(paths.iter().cloned());
    walk(source, format, &mut builder)?;
    Ok(builder.take_captured())
}

fn walk(source: &ModSource, format: Format, sink: &mut dyn EntrySink) -> Result<()> {
    let name = source.label();
    match source {
        ModSource::Path(path) => match format {
            Format::Folder => folder::walk(path, sink),
            _ => {
                let file = open(path)?;
                walk_archive(&name, format, std::io::BufReader::new(file), sink)
            }
        },
        ModSource::Bytes { data, .. } => walk_archive(&name, format, Cursor::new(data), sink),
        ModSource::Files { files, .. } => {
            let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            for (path, data) in sorted {
                sink.entry(path, &mut data.as_slice())?;
            }
            Ok(())
        }
    }
}

fn open(path: &Path) -> Result<std::fs::File> {
    std::fs::File::open(path).map_err(|e| Error::Io {
        path: path.to_path_buf(),
        source: e,
    })
}

fn walk_archive<R: Read + Seek>(
    name: &str,
    format: Format,
    mut reader: R,
    sink: &mut dyn EntrySink,
) -> Result<()> {
    match format {
        Format::Zip => zip::walk(name, reader, sink),
        Format::SevenZ => sevenz::walk(name, reader, sink),
        Format::Bsa => bsa::walk(name, &mut reader, sink),
        Format::Ba2 => ba2::walk(name, &mut reader, sink),
        Format::Folder => Err(Error::corrupt(name, "a folder is not an archive")),
    }
}

/// Make each mod name unique. The second mod with a name gets ` (2)`, the
/// third gets ` (3)`, and so on. A number is never one that another mod
/// already has as its own name.
pub fn make_names_unique(mods: &mut [ModManifest]) {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let originals: BTreeSet<String> = mods.iter().map(|m| m.name.clone()).collect();
    for m in mods.iter_mut() {
        if taken.insert(m.name.clone()) {
            continue;
        }
        let mut n = 2;
        loop {
            let candidate = format!("{} ({n})", m.name);
            if !originals.contains(&candidate) && taken.insert(candidate.clone()) {
                m.name = candidate;
                break;
            }
            n += 1;
        }
    }
}

/// A receiver for the entries of a mod. Each reader of a format calls
/// `entry` one time for each file, in the order of the archive.
pub(crate) trait EntrySink {
    fn entry(&mut self, raw_path: &str, reader: &mut dyn Read) -> Result<()>;
}

/// Find the format of an archive from its first bytes.
pub fn detect(magic: &[u8]) -> Option<Format> {
    if magic.starts_with(b"PK\x03\x04") || magic.starts_with(b"PK\x05\x06") {
        Some(Format::Zip)
    } else if magic.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some(Format::SevenZ)
    } else if magic.starts_with(b"BSA\0") {
        Some(Format::Bsa)
    } else if magic.starts_with(b"BTDX") {
        Some(Format::Ba2)
    } else {
        None
    }
}

/// Read a BSA or BA2 archive that is inside a mod.
pub(crate) fn walk_nested<R: Read + std::io::Seek>(
    name: &str,
    reader: &mut R,
    sink: &mut dyn EntrySink,
) -> Result<()> {
    let mut magic = [0u8; 4];
    let n = reader
        .read(&mut magic)
        .map_err(|e| crate::Error::corrupt(name, e))?;
    match detect(&magic[..n]) {
        Some(Format::Bsa) => bsa::walk(name, reader, sink),
        Some(Format::Ba2) => ba2::walk(name, reader, sink),
        _ => Err(crate::Error::corrupt(
            name,
            "the file is not a BSA or BA2 archive",
        )),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::hash::ContentHash;

    /// A sink that keeps each raw path with the hash of its content.
    #[derive(Default)]
    pub(crate) struct Collect(pub Vec<(String, Vec<u8>)>);

    impl EntrySink for Collect {
        fn entry(&mut self, raw_path: &str, reader: &mut dyn Read) -> Result<()> {
            let mut data = Vec::new();
            reader.read_to_end(&mut data).unwrap();
            self.0.push((raw_path.to_string(), data));
            Ok(())
        }
    }

    impl Collect {
        pub(crate) fn get(&self, path: &str) -> Option<&[u8]> {
            self.0
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, d)| d.as_slice())
        }

        #[allow(dead_code)]
        pub(crate) fn hash(&self, path: &str) -> Option<ContentHash> {
            self.get(path).map(ContentHash::of)
        }
    }

    fn manifest(name: &str) -> ModManifest {
        ModManifest {
            name: name.to_string(),
            source: name.to_string(),
            format: Format::Folder,
            files: Vec::new(),
            plugins: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn unique_names_never_take_a_real_name() {
        let mut mods = vec![
            manifest("a"),
            manifest("a"),
            manifest("a (2)"),
            manifest("a"),
        ];
        make_names_unique(&mut mods);
        let names: Vec<&str> = mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["a", "a (3)", "a (2)", "a (4)"]);
    }

    #[test]
    fn ingests_each_source_kind() {
        let options = BuildOptions::default();
        let zip = zip::tests::build(&[("Data/a.esp", b"x"), ("readme.txt", b"r")]);
        let m = ingest(
            &ModSource::Bytes {
                name: "Cool Mod-1.2.zip".into(),
                data: zip.clone(),
            },
            &options,
        )
        .unwrap();
        assert_eq!(m.name, "Cool Mod-1.2");
        assert_eq!(m.format, Format::Zip);
        assert_eq!(m.files.len(), 1);

        let seven = sevenz::tests::build(&[("a.dds", b"x")]);
        let m = ingest(
            &ModSource::Bytes {
                name: "s.7z".into(),
                data: seven,
            },
            &options,
        )
        .unwrap();
        assert_eq!(m.format, Format::SevenZ);

        let m = ingest(
            &ModSource::Files {
                name: "Loose".into(),
                files: vec![
                    ("b.dds".into(), b"b".to_vec()),
                    ("a.dds".into(), b"a".to_vec()),
                ],
            },
            &options,
        )
        .unwrap();
        assert_eq!(m.format, Format::Folder);
        assert_eq!(m.files[0].path, "a.dds");

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mod.zip");
        std::fs::write(&path, &zip).unwrap();
        let m = ingest(&ModSource::Path(path), &options).unwrap();
        assert_eq!(m.name, "mod");
    }

    #[test]
    fn unknown_data_is_an_error() {
        let err = ingest(
            &ModSource::Bytes {
                name: "x.rar".into(),
                data: b"Rar!\x1a".to_vec(),
            },
            &BuildOptions::default(),
        )
        .unwrap_err();
        assert!(matches!(err, Error::UnknownFormat(_)));
    }

    #[test]
    fn read_files_reads_only_wanted_paths() {
        let zip = zip::tests::build(&[("a.ini", b"1"), ("b.ini", b"2"), ("c.ini", b"3")]);
        let source = ModSource::Bytes {
            name: "m.zip".into(),
            data: zip,
        };
        let wanted: BTreeSet<String> = ["a.ini".to_string(), "c.ini".into(), "z.ini".into()].into();
        let got = read_files(&source, &BuildOptions::default(), &wanted).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got["c.ini"], b"3");
    }

    #[test]
    fn detects_each_format() {
        assert_eq!(detect(b"PK\x03\x04rest"), Some(Format::Zip));
        assert_eq!(detect(b"PK\x05\x06"), Some(Format::Zip));
        assert_eq!(
            detect(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0, 4]),
            Some(Format::SevenZ)
        );
        assert_eq!(detect(b"BSA\0\x69\0\0\0"), Some(Format::Bsa));
        assert_eq!(detect(b"BTDX\x01\0\0\0"), Some(Format::Ba2));
        assert_eq!(detect(b"MZ\x90\0"), None);
        assert_eq!(detect(b""), None);
    }
}

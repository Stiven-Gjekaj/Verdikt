//! The manifest of a mod: the list of its files with their hashes.

use crate::error::Result;
use crate::hash::{ContentHash, hash_stream};
use crate::ignore::IgnoreRules;
use crate::ingest::EntrySink;
use crate::path::{self, NormalPath};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;

/// The shape that the engine read a mod from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// A zip archive. This includes `.pak` files that use zip.
    Zip,
    /// A 7z archive.
    #[serde(rename = "7z")]
    SevenZ,
    /// A Bethesda Softworks Archive (Oblivion, Fallout 3, Skyrim).
    Bsa,
    /// A Bethesda Archive 2 (Fallout 4, Fallout 76, Starfield).
    Ba2,
    /// An unpacked folder.
    Folder,
}

impl Format {
    /// The name of the format for people.
    pub fn label(self) -> &'static str {
        match self {
            Format::Zip => "zip",
            Format::SevenZ => "7z",
            Format::Bsa => "BSA",
            Format::Ba2 => "BA2",
            Format::Folder => "folder",
        }
    }
}

/// One file in a mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    /// The path in normal form, relative to the mod root.
    pub path: String,
    /// The size of the uncompressed content in bytes.
    pub size: u64,
    /// The hash of the uncompressed content.
    pub hash: ContentHash,
    /// The path of the BSA or BA2 archive inside the mod that holds this
    /// file. `None` for a loose file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
}

/// The full manifest of one mod.
#[derive(Debug, Clone, Serialize)]
pub struct ModManifest {
    /// The unique name of the mod in this run.
    pub name: String,
    /// Where the engine read the mod from, for people.
    pub source: String,
    /// The shape of the mod.
    pub format: Format,
    /// The files, sorted by path and then by container.
    pub files: Vec<FileEntry>,
    /// Bethesda plugins at the root of the mod, with their masters.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<crate::plugin::PluginInfo>,
    /// Problems that did not stop the read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Options for the build of a manifest.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    /// Files that match these rules are not in the manifest.
    pub ignore: IgnoreRules,
    /// Folder prefixes to remove from each path, for example `data`.
    pub strip_prefixes: Vec<String>,
    /// Open BSA and BA2 archives inside the mod and add their files.
    pub expand_nested: bool,
    /// The largest nested archive that the engine opens, in bytes.
    pub max_nested_bytes: u64,
    /// Read the masters from the header of Bethesda plugins.
    pub read_plugins: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        BuildOptions {
            ignore: IgnoreRules::default(),
            strip_prefixes: Vec::new(),
            expand_nested: true,
            max_nested_bytes: 2 * 1024 * 1024 * 1024,
            read_plugins: true,
        }
    }
}

/// The number of bytes that the engine keeps from the start of a plugin.
/// The header of a plugin is at the start and is much smaller than this.
const PLUGIN_HEADER_BYTES: usize = 1024 * 1024;

/// Collects the entries of one mod into a manifest.
pub(crate) struct ManifestBuilder<'a> {
    options: &'a BuildOptions,
    container: Option<String>,
    entries: BTreeMap<(String, Option<String>), FileEntry>,
    seen_raw: HashMap<(String, Option<String>), String>,
    plugins: Vec<crate::plugin::PluginInfo>,
    warnings: Vec<String>,
    /// Paths to read in full, and the bytes that the build read for them.
    wanted: BTreeSet<String>,
    captured: HashMap<String, Vec<u8>>,
}

impl<'a> ManifestBuilder<'a> {
    pub(crate) fn new(options: &'a BuildOptions) -> Self {
        ManifestBuilder {
            options,
            container: None,
            entries: BTreeMap::new(),
            seen_raw: HashMap::new(),
            plugins: Vec::new(),
            warnings: Vec::new(),
            wanted: BTreeSet::new(),
            captured: HashMap::new(),
        }
    }

    /// Ask the build to keep the full content of these loose files.
    pub(crate) fn want(&mut self, paths: impl IntoIterator<Item = String>) {
        self.wanted.extend(paths);
    }

    pub(crate) fn warn(&mut self, message: String) {
        self.warnings.push(message);
    }

    /// Give the bytes that the build kept for the wanted paths.
    pub(crate) fn take_captured(&mut self) -> HashMap<String, Vec<u8>> {
        std::mem::take(&mut self.captured)
    }

    pub(crate) fn finish(self, name: String, source: String, format: Format) -> ModManifest {
        let mut plugins = self.plugins;
        plugins.sort_by(|a, b| a.name.cmp(&b.name));
        ModManifest {
            name,
            source,
            format,
            files: self.entries.into_values().collect(),
            plugins,
            warnings: self.warnings,
        }
    }

    fn display_path(&self, raw: &str) -> String {
        match &self.container {
            Some(c) => format!("{c}: {raw}"),
            None => raw.to_string(),
        }
    }

    fn expand(&mut self, archive_path: &str, bytes: Vec<u8>) {
        let mut child = ManifestBuilder {
            options: self.options,
            container: Some(archive_path.to_string()),
            entries: BTreeMap::new(),
            seen_raw: HashMap::new(),
            plugins: Vec::new(),
            warnings: Vec::new(),
            wanted: BTreeSet::new(),
            captured: HashMap::new(),
        };
        let mut cursor = std::io::Cursor::new(bytes);
        let result = crate::ingest::walk_nested(archive_path, &mut cursor, &mut child);
        self.warnings.append(&mut child.warnings);
        match result {
            Ok(()) => self.entries.append(&mut child.entries),
            Err(e) => self
                .warnings
                .push(format!("cannot open the archive {archive_path}: {e}")),
        }
    }
}

impl EntrySink for ManifestBuilder<'_> {
    fn entry(&mut self, raw_path: &str, reader: &mut dyn Read) -> Result<()> {
        let normal = match path::normalize(raw_path) {
            NormalPath::File(p) => p,
            NormalPath::Skip => return Ok(()),
            NormalPath::Escapes => {
                let shown = self.display_path(raw_path);
                self.warn(format!("skipped {shown}: the path goes out of the mod"));
                return Ok(());
            }
        };
        // Paths inside a nested archive are already relative to the game
        // data folder, so the prefixes apply only to loose files.
        let normal = if self.container.is_none() {
            path::strip_prefix(&normal, &self.options.strip_prefixes).to_string()
        } else {
            normal
        };
        if self.options.ignore.matches(&normal) {
            return Ok(());
        }

        let ext = path::extension(&normal).unwrap_or("");
        let at_root = !normal.contains('/');
        let is_nested = self.container.is_none()
            && self.options.expand_nested
            && (ext == "bsa" || ext == "ba2");
        let is_plugin = self.container.is_none()
            && self.options.read_plugins
            && at_root
            && matches!(ext, "esp" | "esm" | "esl");
        let is_wanted = self.container.is_none() && self.wanted.contains(&normal);

        let keep = if is_nested {
            usize::try_from(self.options.max_nested_bytes).unwrap_or(usize::MAX)
        } else if is_wanted {
            usize::MAX
        } else if is_plugin {
            PLUGIN_HEADER_BYTES
        } else {
            0
        };

        let (size, hash, kept) = hash_stream(reader, keep)
            .map_err(|e| crate::error::Error::corrupt(&self.display_path(raw_path), e))?;

        let key = (normal.clone(), self.container.clone());
        if let Some(previous) = self.seen_raw.insert(key.clone(), raw_path.to_string()) {
            let shown = self.display_path(raw_path);
            self.warn(format!(
                "{shown} and {previous} are the same path when the letter case is ignored; \
                 the engine keeps the last one"
            ));
        }
        self.entries.insert(
            key,
            FileEntry {
                path: normal.clone(),
                size,
                hash,
                container: self.container.clone(),
            },
        );

        if is_plugin {
            match crate::plugin::parse_header(path::file_name(&normal), &kept) {
                Ok(info) => {
                    self.plugins.retain(|p| p.name != info.name);
                    self.plugins.push(info);
                }
                Err(reason) => self.warn(format!("cannot read the plugin {normal}: {reason}")),
            }
        }
        if is_wanted {
            self.captured.insert(normal.clone(), kept.clone());
        }
        if is_nested {
            if size > self.options.max_nested_bytes {
                self.warn(format!(
                    "did not open {normal}: it is larger than {} bytes",
                    self.options.max_nested_bytes
                ));
            } else {
                self.expand(&normal, kept);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Feed a list of raw paths and contents to a builder.
    pub(crate) fn build(options: &BuildOptions, files: &[(&str, &[u8])]) -> ModManifest {
        let mut builder = ManifestBuilder::new(options);
        for (raw, data) in files {
            builder.entry(raw, &mut &data[..]).unwrap();
        }
        builder.finish("test".into(), "test".into(), Format::Folder)
    }

    #[test]
    fn normalizes_sorts_and_hashes() {
        let m = build(
            &BuildOptions::default(),
            &[("Textures\\B.dds", b"b"), ("textures/a.dds", b"aa")],
        );
        let paths: Vec<&str> = m.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["textures/a.dds", "textures/b.dds"]);
        assert_eq!(m.files[0].size, 2);
        assert_eq!(m.files[0].hash, ContentHash::of(b"aa"));
    }

    #[test]
    fn applies_ignore_rules() {
        let m = build(
            &BuildOptions::default(),
            &[
                ("readme.txt", b"x"),
                ("fomod/info.xml", b"x"),
                ("a.esp", b""),
            ],
        );
        let paths: Vec<&str> = m.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a.esp"]);
    }

    #[test]
    fn strips_prefixes() {
        let options = BuildOptions {
            strip_prefixes: vec!["data".into()],
            ..BuildOptions::default()
        };
        let m = build(&options, &[("Data/meshes/a.nif", b"x")]);
        assert_eq!(m.files[0].path, "meshes/a.nif");
    }

    #[test]
    fn warns_on_case_collisions_and_keeps_the_last() {
        let m = build(
            &BuildOptions::default(),
            &[("Rock.dds", b"first"), ("rock.DDS", b"second")],
        );
        assert_eq!(m.files.len(), 1);
        assert_eq!(m.files[0].hash, ContentHash::of(b"second"));
        assert_eq!(m.warnings.len(), 1);
        assert!(m.warnings[0].contains("same path"));
    }

    #[test]
    fn warns_on_paths_that_escape() {
        let m = build(&BuildOptions::default(), &[("../x.dll", b"x")]);
        assert!(m.files.is_empty());
        assert!(m.warnings[0].contains("goes out of the mod"));
    }

    #[test]
    fn captures_wanted_files() {
        let options = BuildOptions::default();
        let mut builder = ManifestBuilder::new(&options);
        builder.want(["a.ini".to_string()]);
        builder.entry("A.ini", &mut &b"[s]\nk=1\n"[..]).unwrap();
        builder.entry("b.ini", &mut &b"[s]\n"[..]).unwrap();
        let captured = builder.take_captured();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured["a.ini"], b"[s]\nk=1\n");
    }

    #[test]
    fn opens_nested_archives() {
        let bsa =
            crate::ingest::bsa::tests::build(104, false, &[("textures", "a.dds", b"inside", true)]);
        let m = build(
            &BuildOptions::default(),
            &[("MyMod.bsa", &bsa), ("textures/b.dds", b"loose")],
        );
        let rows: Vec<(&str, Option<&str>)> = m
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.container.as_deref()))
            .collect();
        assert_eq!(
            rows,
            [
                ("mymod.bsa", None),
                ("textures/a.dds", Some("mymod.bsa")),
                ("textures/b.dds", None),
            ]
        );
        assert_eq!(m.files[1].hash, ContentHash::of(b"inside"));
    }

    #[test]
    fn warns_on_a_broken_nested_archive() {
        let m = build(&BuildOptions::default(), &[("x.ba2", b"BTDXbroken")]);
        assert_eq!(m.files.len(), 1);
        assert!(m.warnings[0].contains("cannot open the archive x.ba2"));
    }

    #[test]
    fn can_skip_nested_archives() {
        let bsa = crate::ingest::bsa::tests::build(104, false, &[("t", "a.dds", b"x", false)]);
        let options = BuildOptions {
            expand_nested: false,
            ..BuildOptions::default()
        };
        let m = build(&options, &[("a.bsa", &bsa)]);
        assert_eq!(m.files.len(), 1);
    }

    #[test]
    fn reads_plugins_at_the_root_only() {
        let header = crate::plugin::tests::plugin(&["Skyrim.esm"], 0, 24);
        let m = build(
            &BuildOptions::default(),
            &[("MyMod.esp", &header), ("optional/Other.esp", &header)],
        );
        assert_eq!(m.plugins.len(), 1);
        assert_eq!(m.plugins[0].name, "mymod.esp");
        assert_eq!(m.plugins[0].masters, ["skyrim.esm"]);
    }
}

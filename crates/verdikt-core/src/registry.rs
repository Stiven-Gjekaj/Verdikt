//! The registry of known conflicts.
//!
//! Each entry describes a problem between mods that people found in real
//! use. An entry names each mod by one or more of its files and their
//! SHA-256 hashes, so a match does not depend on the name of an archive.
//! The entries live in `registry/entries/` in the repository, one TOML file
//! for each entry. People add entries with a pull request.

use crate::error::{Error, Result};
use crate::hash::ContentHash;
use crate::manifest::ModManifest;
use crate::path::{NormalPath, normalize};
use crate::severity::{Severity, SeverityRules};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// The version of the registry file form.
pub const REGISTRY_SCHEMA: u32 = 1;

/// The registry: a list of entries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    pub schema: u32,
    pub entries: Vec<Entry>,
}

/// One known problem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// A unique id of lowercase letters, digits, and hyphens. The file name
    /// of the entry is `<id>.toml`.
    pub id: String,
    /// A short title.
    pub title: String,
    /// The game, for example `skyrim-se` or `fallout-4`.
    pub game: String,
    pub severity: Severity,
    /// What goes wrong.
    pub note: String,
    /// What the user can do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    /// Pages with more information. Each link starts with `https://`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// The mods. The entry applies when the run has all of them.
    pub mods: Vec<ModPattern>,
}

/// A mod, known by some of its files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModPattern {
    /// The name of the mod for people.
    pub name: String,
    /// A mod matches when it has each of these files with the same hash.
    pub files: Vec<FilePattern>,
}

/// One file of a mod pattern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilePattern {
    /// The path in normal form: lowercase, with slashes.
    pub path: String,
    pub sha256: ContentHash,
}

/// An entry that applies to the mods of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegistryMatch {
    pub id: String,
    pub title: String,
    pub game: String,
    pub severity: Severity,
    pub note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// The mods of the run that match, in the order of the entry.
    pub mods: Vec<String>,
}

/// The registry file that this version of Verdikt holds. CI builds it
/// from `registry/entries/`.
const BUILTIN: &str = include_str!("../data/registry.json");

impl Registry {
    /// The registry from the time of the build.
    pub fn builtin() -> Self {
        Registry::from_json(BUILTIN).expect("the built-in registry is valid")
    }

    /// Read the built registry file (JSON).
    pub fn from_json(text: &str) -> Result<Self> {
        let registry: Registry = serde_json::from_str(text).map_err(|e| Error::Config {
            name: "registry".into(),
            reason: e.to_string(),
        })?;
        if registry.schema > REGISTRY_SCHEMA {
            return Err(Error::Config {
                name: "registry".into(),
                reason: format!(
                    "the registry uses schema {}, but this version of Verdikt reads up to {}; \
                     update Verdikt",
                    registry.schema, REGISTRY_SCHEMA
                ),
            });
        }
        Ok(registry)
    }

    /// Build the registry from entry files. Each item is the file name and
    /// the TOML text. The function checks each entry.
    pub fn from_entries(files: &[(String, String)]) -> Result<Self> {
        let mut entries = Vec::new();
        let mut ids = BTreeSet::new();
        for (file_name, text) in files {
            let entry: Entry = toml::from_str(text).map_err(|e| Error::Config {
                name: file_name.clone(),
                reason: e.to_string(),
            })?;
            let problems = entry.problems(Some(file_name));
            if !problems.is_empty() {
                return Err(Error::Config {
                    name: file_name.clone(),
                    reason: problems.join("; "),
                });
            }
            if !ids.insert(entry.id.clone()) {
                return Err(Error::Config {
                    name: file_name.clone(),
                    reason: format!("the id `{}` is used two times", entry.id),
                });
            }
            entries.push(entry);
        }
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(Registry {
            schema: REGISTRY_SCHEMA,
            entries,
        })
    }

    /// The built registry as JSON text, with a line break at the end.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("the registry is valid JSON");
        text.push('\n');
        text
    }

    /// The entries that apply to these mods.
    pub fn matches(&self, mods: &[ModManifest]) -> Vec<RegistryMatch> {
        let lookups: Vec<HashMap<&str, ContentHash>> = mods
            .iter()
            .map(|m| {
                m.files
                    .iter()
                    .filter(|f| f.container.is_none())
                    .map(|f| (f.path.as_str(), f.hash))
                    .collect()
            })
            .collect();
        let mut out = Vec::new();
        for entry in &self.entries {
            let mut names = Vec::new();
            for pattern in &entry.mods {
                let found = mods.iter().zip(&lookups).find(|(_, files)| {
                    pattern
                        .files
                        .iter()
                        .all(|f| files.get(f.path.as_str()) == Some(&f.sha256))
                });
                match found {
                    Some((m, _)) => names.push(m.name.clone()),
                    None => break,
                }
            }
            if names.len() == entry.mods.len() {
                out.push(RegistryMatch {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    game: entry.game.clone(),
                    severity: entry.severity,
                    note: entry.note.clone(),
                    fix: entry.fix.clone(),
                    links: entry.links.clone(),
                    mods: names,
                });
            }
        }
        out
    }
}

impl Entry {
    /// The problems with this entry. An empty list means that it is correct.
    pub fn problems(&self, file_name: Option<&str>) -> Vec<String> {
        let mut out = Vec::new();
        let id_ok = !self.id.is_empty()
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            out.push("the id must use only lowercase letters, digits, and hyphens".into());
        }
        if let Some(file_name) = file_name {
            let stem = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
            if stem != format!("{}.toml", self.id) {
                out.push(format!("the file name must be `{}.toml`", self.id));
            }
        }
        for (field, value) in [
            ("title", &self.title),
            ("game", &self.game),
            ("note", &self.note),
        ] {
            if value.trim().is_empty() {
                out.push(format!("the {field} is empty"));
            }
        }
        for link in &self.links {
            if !link.starts_with("https://") {
                out.push(format!("the link `{link}` does not start with https://"));
            }
        }
        if self.mods.is_empty() {
            out.push("the entry has no mods".into());
        }
        for pattern in &self.mods {
            if pattern.files.is_empty() {
                out.push(format!("the mod `{}` has no files", pattern.name));
            }
            for file in &pattern.files {
                match normalize(&file.path) {
                    NormalPath::File(p) if p == file.path => {}
                    _ => out.push(format!(
                        "the path `{}` is not in normal form (lowercase, with slashes)",
                        file.path
                    )),
                }
            }
        }
        out
    }
}

/// Choose files that identify a mod and write them as a registry pattern in
/// TOML.
///
/// The function prefers plugins, then files with a high severity, then large
/// files. Small common files are bad choices, because many mods have them.
pub fn fingerprint(manifest: &ModManifest, count: usize) -> String {
    let rules = SeverityRules::default();
    let mut loose: Vec<&crate::manifest::FileEntry> = manifest
        .files
        .iter()
        .filter(|f| f.container.is_none())
        .collect();
    loose.sort_by(|a, b| {
        let rank = |f: &crate::manifest::FileEntry| {
            let is_plugin = matches!(crate::path::extension(&f.path), Some("esp" | "esm" | "esl"));
            (is_plugin, rules.of(&f.path), f.size)
        };
        rank(b).cmp(&rank(a)).then_with(|| a.path.cmp(&b.path))
    });
    let mut text = format!("[[mods]]\nname = {}\n", toml_string(&manifest.name));
    for file in loose.into_iter().take(count.max(1)) {
        text.push_str(&format!(
            "\n[[mods.files]]\npath = {}\nsha256 = \"{}\"\n",
            toml_string(&file.path),
            file.hash
        ));
    }
    text
}

fn toml_string(value: &str) -> String {
    toml::Value::String(value.to_string()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{FileEntry, Format};

    fn manifest(name: &str, files: &[(&str, &[u8])]) -> ModManifest {
        ModManifest {
            name: name.into(),
            source: name.into(),
            format: Format::Folder,
            files: files
                .iter()
                .map(|(p, d)| FileEntry {
                    path: p.to_string(),
                    size: d.len() as u64,
                    hash: ContentHash::of(d),
                    container: None,
                })
                .collect(),
            plugins: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn entry_text(id: &str, hash_a: ContentHash, hash_b: ContentHash) -> String {
        format!(
            r#"
id = "{id}"
title = "A breaks B"
game = "skyrim-se"
severity = "critical"
note = "The game stops at the main menu."
fix = "Load B after A."
links = ["https://example.org/a"]

[[mods]]
name = "Mod A"
[[mods.files]]
path = "a.esp"
sha256 = "{hash_a}"

[[mods]]
name = "Mod B"
[[mods.files]]
path = "scripts/b.pex"
sha256 = "{hash_b}"
"#
        )
    }

    #[test]
    fn builds_and_matches_entries() {
        let a = manifest("My A", &[("a.esp", b"a")]);
        let b = manifest("My B", &[("scripts/b.pex", b"b"), ("x.dds", b"x")]);
        let other = manifest("Other", &[("a.esp", b"another")]);
        let text = entry_text("a-breaks-b", ContentHash::of(b"a"), ContentHash::of(b"b"));
        let registry = Registry::from_entries(&[("a-breaks-b.toml".into(), text)]).unwrap();

        let found = registry.matches(&[a.clone(), b.clone()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].mods, ["My A", "My B"]);
        assert_eq!(found[0].severity, Severity::Critical);

        assert!(registry.matches(&[other, b]).is_empty());
        assert!(registry.matches(&[a]).is_empty());
    }

    #[test]
    fn json_round_trips() {
        let text = entry_text("x", ContentHash::of(b"a"), ContentHash::of(b"b"));
        let registry = Registry::from_entries(&[("x.toml".into(), text)]).unwrap();
        let back = Registry::from_json(&registry.to_json()).unwrap();
        assert_eq!(back, registry);
    }

    #[test]
    fn rejects_bad_entries() {
        let good = entry_text("x", ContentHash::of(b"a"), ContentHash::of(b"b"));
        let wrong_name = Registry::from_entries(&[("y.toml".into(), good.clone())]);
        assert!(wrong_name.unwrap_err().to_string().contains("x.toml"));

        let bad_path = good.replace("scripts/b.pex", "Scripts\\\\B.pex");
        let err = Registry::from_entries(&[("x.toml".into(), bad_path)]).unwrap_err();
        assert!(err.to_string().contains("normal form"));

        let bad_link = good.replace("https://example.org/a", "http://example.org");
        assert!(Registry::from_entries(&[("x.toml".into(), bad_link)]).is_err());

        let unknown_field = format!("{good}\nextra = 1\n");
        assert!(Registry::from_entries(&[("x.toml".into(), unknown_field)]).is_err());

        let twice = vec![
            ("x.toml".to_string(), good.clone()),
            ("x.toml".into(), good),
        ];
        assert!(
            Registry::from_entries(&twice)
                .unwrap_err()
                .to_string()
                .contains("two times")
        );
    }

    #[test]
    fn builtin_registry_is_valid() {
        let registry = Registry::builtin();
        assert_eq!(registry.schema, REGISTRY_SCHEMA);
        for entry in &registry.entries {
            assert!(entry.problems(None).is_empty(), "{}", entry.id);
        }
    }

    #[test]
    fn rejects_a_newer_schema() {
        let err = Registry::from_json(r#"{"schema": 99, "entries": []}"#).unwrap_err();
        assert!(err.to_string().contains("update Verdikt"));
    }

    #[test]
    fn fingerprint_prefers_plugins_and_parses_as_a_pattern() {
        let m = manifest(
            "Cool \"Mod\"",
            &[
                ("textures/big.dds", &[0u8; 5000]),
                ("cool.esp", b"plugin"),
                ("scripts/a.pex", b"script"),
            ],
        );
        let text = fingerprint(&m, 2);
        #[derive(Deserialize)]
        struct Wrapper {
            mods: Vec<ModPattern>,
        }
        let parsed: Wrapper = toml::from_str(&text).unwrap();
        let pattern = &parsed.mods[0];
        assert_eq!(pattern.name, "Cool \"Mod\"");
        let paths: Vec<&str> = pattern.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["cool.esp", "scripts/a.pex"]);
        assert_eq!(pattern.files[0].sha256, ContentHash::of(b"plugin"));
    }
}

//! Merged INI files for conflicts where the mods change different keys.

use crate::ini::{Entry, Ini, Section, display};
use serde::Serialize;

/// The result of the merge of one INI file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PatchNote {
    /// The path of the INI file in the mods.
    pub path: String,
    /// The mods whose copies went into the merge, in load order.
    pub sources: Vec<String>,
    /// The keys that two or more mods set to a different value. The value of
    /// the mod that loads last is in the merged file.
    pub overlaps: Vec<Overlap>,
    /// Where the merged file is, if the CLI wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written_to: Option<String>,
}

/// A key that two or more mods set to a different value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Overlap {
    pub key: String,
    /// The mod whose value is in the merged file.
    pub chosen: String,
}

/// Merge the copies of an INI file. `copies` holds the mod name and the text
/// of each copy, in load order.
///
/// The merged file has each section and each key of all copies, in the order
/// of first appearance. For each key, the value comes from the last mod in
/// load order that sets it. The function returns the merged text and a note.
pub fn merge_ini(path: &str, copies: &[(String, String)]) -> (String, PatchNote) {
    /// Who set a key last, and if two mods set it to different values.
    struct Setter {
        owner: String,
        overlap: bool,
    }

    let mut merged = Ini::default();
    let mut setters: Vec<Vec<Setter>> = Vec::new();
    for (mod_name, text) in copies {
        let ini = Ini::parse(text);
        for section in &ini.sections {
            let si = match merged
                .sections
                .iter()
                .position(|s| s.name.eq_ignore_ascii_case(&section.name))
            {
                Some(i) => i,
                None => {
                    merged.sections.push(Section {
                        name: section.name.clone(),
                        entries: Vec::new(),
                    });
                    setters.push(Vec::new());
                    merged.sections.len() - 1
                }
            };
            for entry in &section.entries {
                let entries = &mut merged.sections[si].entries;
                match entries
                    .iter()
                    .position(|e| e.key.eq_ignore_ascii_case(&entry.key))
                {
                    Some(ei) => {
                        let setter = &mut setters[si][ei];
                        if entries[ei].value != entry.value {
                            setter.overlap = true;
                        }
                        entries[ei].value = entry.value.clone();
                        setter.owner = mod_name.clone();
                    }
                    None => {
                        entries.push(Entry {
                            key: entry.key.clone(),
                            value: entry.value.clone(),
                        });
                        setters[si].push(Setter {
                            owner: mod_name.clone(),
                            overlap: false,
                        });
                    }
                }
            }
        }
    }

    let mut overlaps = Vec::new();
    for (section, owners) in merged.sections.iter().zip(&setters) {
        for (entry, setter) in section.entries.iter().zip(owners) {
            if setter.overlap {
                overlaps.push(Overlap {
                    key: display(&section.name, &entry.key),
                    chosen: setter.owner.clone(),
                });
            }
        }
    }

    let sources: Vec<String> = copies.iter().map(|(m, _)| m.clone()).collect();
    let mut text = format!(
        "; Merged by Verdikt from: {}\r\n; The value of the mod that loads last wins for each key.\r\n",
        sources.join(", ")
    );
    text.push_str(&merged.render());
    (
        text,
        PatchNote {
            path: path.to_string(),
            sources,
            overlaps,
            written_to: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copies(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(m, t)| (m.to_string(), t.to_string()))
            .collect()
    }

    #[test]
    fn merges_keys_from_all_mods() {
        let (text, note) = merge_ini(
            "a.ini",
            &copies(&[
                ("A", "[General]\nfA=1\nshared=same\n"),
                ("B", "[general]\nfB=2\nshared=same\n[Extra]\nx=1\n"),
            ]),
        );
        let merged = Ini::parse(&text);
        let all: Vec<(String, String)> = merged
            .entries()
            .map(|(_, d, v)| (d, v.to_string()))
            .collect();
        assert_eq!(
            all,
            [
                ("[General] fA".to_string(), "1".to_string()),
                ("[General] shared".to_string(), "same".to_string()),
                ("[General] fB".to_string(), "2".to_string()),
                ("[Extra] x".to_string(), "1".to_string()),
            ]
        );
        assert!(note.overlaps.is_empty());
        assert_eq!(note.sources, ["A", "B"]);
        assert!(text.starts_with("; Merged by Verdikt from: A, B"));
    }

    #[test]
    fn the_last_mod_wins_an_overlap() {
        let (text, note) = merge_ini(
            "a.ini",
            &copies(&[
                ("A", "[S]\nk=1\n"),
                ("B", "[S]\nK=2\n"),
                ("C", "[S]\nother=3\n"),
            ]),
        );
        assert!(text.contains("k=2"));
        assert_eq!(
            note.overlaps,
            [Overlap {
                key: "[S] k".into(),
                chosen: "B".into()
            }]
        );
    }
}

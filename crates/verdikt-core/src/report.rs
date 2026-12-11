//! The result of a run. The CLI, the TUI, and the web page all show this
//! one structure, and the JSON output is this structure.

use crate::hash::ContentHash;
use crate::manifest::{Format, ModManifest};
use crate::plugin::PluginInfo;
use crate::severity::Severity;
use serde::Serialize;
use std::collections::BTreeMap;

/// The version of the JSON form. It goes up when a field changes meaning or
/// goes away.
pub const SCHEMA: u32 = 1;

/// The full result of a run.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// The version of the JSON form.
    pub schema: u32,
    /// The program and version that made the report.
    pub generator: String,
    /// The mods, in load order.
    pub mods: Vec<ModSummary>,
    /// The paths that two or more mods have with a different content.
    pub conflicts: Vec<Conflict>,
    /// The paths that two or more mods have with the same content.
    pub redundant: Vec<Redundant>,
    /// For each pair of mods: the paths where the two mods differ.
    pub pairs: Vec<Pair>,
    /// The suggested load order, if the user asked for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_order: Option<Vec<String>>,
    /// Known problems from the registry that apply to these mods.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub registry: Vec<crate::registry::RegistryMatch>,
    /// The INI files that the engine merged, if the user asked for it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<crate::patch::PatchNote>,
    /// Problems that did not stop the run.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// A short description of one mod.
#[derive(Debug, Clone, Serialize)]
pub struct ModSummary {
    pub name: String,
    pub source: String,
    pub format: Format,
    /// The number of files after the ignore rules.
    pub files: usize,
    /// The total size of the files in bytes.
    pub bytes: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<PluginInfo>,
}

impl ModSummary {
    pub fn of(m: &ModManifest) -> Self {
        ModSummary {
            name: m.name.clone(),
            source: m.source.clone(),
            format: m.format,
            files: m.files.len(),
            bytes: m.files.iter().map(|f| f.size).sum(),
            plugins: m.plugins.clone(),
        }
    }
}

/// One mod that has a shared path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Provider {
    #[serde(rename = "mod")]
    pub mod_name: String,
    pub hash: ContentHash,
    pub size: u64,
    /// The BSA or BA2 archive inside the mod that holds the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
}

/// A path that two or more mods have with a different content.
#[derive(Debug, Clone, Serialize)]
pub struct Conflict {
    pub path: String,
    pub severity: Severity,
    /// The mods that have the path, in load order.
    pub providers: Vec<Provider>,
    /// The mod whose copy the game uses.
    pub winner: String,
    /// The difference between the copies, if the user asked for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<crate::diff::FileDiff>,
}

/// A path that two or more mods have with the same content.
#[derive(Debug, Clone, Serialize)]
pub struct Redundant {
    pub path: String,
    pub mods: Vec<String>,
}

/// One file in a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PairFile {
    pub path: String,
    pub severity: Severity,
    /// The mod of the two whose copy wins.
    pub winner: String,
}

/// The conflicts between two mods. `mod_a` loads before `mod_b`.
#[derive(Debug, Clone, Serialize)]
pub struct Pair {
    pub mod_a: String,
    pub mod_b: String,
    pub count: usize,
    pub max_severity: Severity,
    pub severity_counts: BTreeMap<Severity, usize>,
    pub files: Vec<PairFile>,
}

impl Report {
    /// The number of paths in conflict.
    pub fn conflict_count(&self) -> usize {
        self.conflicts.len()
    }

    /// The highest severity of all the conflicts.
    pub fn max_severity(&self) -> Option<Severity> {
        self.conflicts.iter().map(|c| c.severity).max()
    }

    /// Remove the conflicts below `min` and build the pairs again.
    pub fn retain_severity(&mut self, min: Severity) {
        self.conflicts.retain(|c| c.severity >= min);
        self.pairs = build_pairs(&self.mods, &self.conflicts);
    }
}

/// Build the pair list from the conflicts.
///
/// Two mods are a pair for a path when both have the path and their copies
/// differ. When three mods have a path and two of them agree, those two are
/// not a pair for that path.
pub fn build_pairs(mods: &[ModSummary], conflicts: &[Conflict]) -> Vec<Pair> {
    let position: BTreeMap<&str, usize> = mods
        .iter()
        .enumerate()
        .map(|(i, m)| (m.name.as_str(), i))
        .collect();
    let mut pairs: BTreeMap<(usize, usize), Vec<PairFile>> = BTreeMap::new();
    for conflict in conflicts {
        for (i, a) in conflict.providers.iter().enumerate() {
            for b in &conflict.providers[i + 1..] {
                if a.hash == b.hash {
                    continue;
                }
                let (Some(&pa), Some(&pb)) = (
                    position.get(a.mod_name.as_str()),
                    position.get(b.mod_name.as_str()),
                ) else {
                    continue;
                };
                let (first, second) = if pa < pb { (pa, pb) } else { (pb, pa) };
                // The winner of the pair is the overall winner if it is one
                // of the two, else the mod of the two that loads later.
                let winner = if conflict.winner == a.mod_name || conflict.winner == b.mod_name {
                    conflict.winner.clone()
                } else {
                    mods[second].name.clone()
                };
                pairs.entry((first, second)).or_default().push(PairFile {
                    path: conflict.path.clone(),
                    severity: conflict.severity,
                    winner,
                });
            }
        }
    }
    pairs
        .into_iter()
        .map(|((a, b), mut files)| {
            files.sort_by(|x, y| x.path.cmp(&y.path));
            let mut severity_counts = BTreeMap::new();
            for f in &files {
                *severity_counts.entry(f.severity).or_insert(0) += 1;
            }
            Pair {
                mod_a: mods[a].name.clone(),
                mod_b: mods[b].name.clone(),
                count: files.len(),
                max_severity: files.iter().map(|f| f.severity).max().unwrap_or_default(),
                severity_counts,
                files,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(name: &str) -> ModSummary {
        ModSummary {
            name: name.into(),
            source: name.into(),
            format: Format::Folder,
            files: 0,
            bytes: 0,
            plugins: Vec::new(),
        }
    }

    fn provider(name: &str, data: &[u8]) -> Provider {
        Provider {
            mod_name: name.into(),
            hash: ContentHash::of(data),
            size: data.len() as u64,
            container: None,
        }
    }

    fn conflict(
        path: &str,
        severity: Severity,
        providers: Vec<Provider>,
        winner: &str,
    ) -> Conflict {
        Conflict {
            path: path.into(),
            severity,
            providers,
            winner: winner.into(),
            diff: None,
        }
    }

    #[test]
    fn pairs_skip_mods_that_agree() {
        let mods = vec![summary("A"), summary("B"), summary("C")];
        let conflicts = vec![conflict(
            "x.ini",
            Severity::High,
            vec![
                provider("A", b"1"),
                provider("B", b"2"),
                provider("C", b"1"),
            ],
            "C",
        )];
        let pairs = build_pairs(&mods, &conflicts);
        let names: Vec<(&str, &str)> = pairs
            .iter()
            .map(|p| (p.mod_a.as_str(), p.mod_b.as_str()))
            .collect();
        assert_eq!(names, [("A", "B"), ("B", "C")]);
        // A and B: C wins overall, so the later of the two (B) wins the pair.
        assert_eq!(pairs[0].files[0].winner, "B");
        assert_eq!(pairs[1].files[0].winner, "C");
    }

    #[test]
    fn retain_severity_rebuilds_pairs() {
        let mods = vec![summary("A"), summary("B")];
        let mut report = Report {
            schema: SCHEMA,
            generator: "test".into(),
            conflicts: vec![
                conflict(
                    "a.dds",
                    Severity::Low,
                    vec![provider("A", b"1"), provider("B", b"2")],
                    "B",
                ),
                conflict(
                    "b.esp",
                    Severity::Critical,
                    vec![provider("A", b"1"), provider("B", b"2")],
                    "B",
                ),
            ],
            pairs: Vec::new(),
            mods,
            redundant: Vec::new(),
            suggested_order: None,
            registry: Vec::new(),
            patches: Vec::new(),
            warnings: Vec::new(),
        };
        report.pairs = build_pairs(&report.mods, &report.conflicts);
        assert_eq!(report.pairs[0].count, 2);
        report.retain_severity(Severity::High);
        assert_eq!(report.conflict_count(), 1);
        assert_eq!(report.pairs[0].count, 1);
        assert_eq!(report.pairs[0].max_severity, Severity::Critical);
        assert_eq!(report.max_severity(), Some(Severity::Critical));
    }
}

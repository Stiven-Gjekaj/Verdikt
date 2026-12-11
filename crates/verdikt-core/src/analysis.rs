//! The conflict analysis: compare the manifests of the mods.

use crate::manifest::{FileEntry, ModManifest};
use crate::profile::Profile;
use crate::report::{Conflict, ModSummary, Provider, Redundant, Report, SCHEMA, build_pairs};
use std::collections::BTreeMap;

/// The name and version of this program.
pub fn generator() -> String {
    format!("verdikt {}", env!("CARGO_PKG_VERSION"))
}

/// Compare the mods and build a report. The order of `mods` is the load
/// order: a mod later in the list wins over an earlier one.
pub fn analyze(mods: &[ModManifest], profile: &Profile) -> Report {
    // For each path: the copy of each mod, in load order.
    let mut by_path: BTreeMap<&str, Vec<(usize, &FileEntry)>> = BTreeMap::new();
    for (index, m) in mods.iter().enumerate() {
        for file in &m.files {
            let copies = by_path.entry(file.path.as_str()).or_default();
            match copies.last_mut() {
                // The same mod has the path loose and in an archive, or in
                // two archives. Inside one mod, a loose file wins over an
                // archive, as it does in the game.
                Some((last, entry)) if *last == index => {
                    if prefer(file, entry) {
                        *entry = file;
                    }
                }
                _ => copies.push((index, file)),
            }
        }
    }

    let mut conflicts = Vec::new();
    let mut redundant = Vec::new();
    for (path, copies) in by_path {
        if copies.len() < 2 {
            continue;
        }
        let first = copies[0].1.hash;
        if copies.iter().all(|(_, f)| f.hash == first) {
            redundant.push(Redundant {
                path: path.to_string(),
                mods: copies.iter().map(|(i, _)| mods[*i].name.clone()).collect(),
            });
            continue;
        }
        let winner = winner(&copies, profile.loose_files_win);
        conflicts.push(Conflict {
            path: path.to_string(),
            severity: profile.severity.of(path),
            providers: copies
                .iter()
                .map(|(i, f)| Provider {
                    mod_name: mods[*i].name.clone(),
                    hash: f.hash,
                    size: f.size,
                    container: f.container.clone(),
                })
                .collect(),
            winner: mods[winner].name.clone(),
            diff: None,
        });
    }

    let summaries: Vec<ModSummary> = mods.iter().map(ModSummary::of).collect();
    let pairs = build_pairs(&summaries, &conflicts);
    let warnings = mods
        .iter()
        .flat_map(|m| m.warnings.iter().map(move |w| format!("{}: {w}", m.name)))
        .collect();
    Report {
        schema: SCHEMA,
        generator: generator(),
        mods: summaries,
        conflicts,
        redundant,
        pairs,
        suggested_order: None,
        registry: Vec::new(),
        patches: Vec::new(),
        warnings,
    }
}

/// True if `candidate` must replace `current` as the copy of one mod.
fn prefer(candidate: &FileEntry, current: &FileEntry) -> bool {
    match (&candidate.container, &current.container) {
        (None, Some(_)) => true,
        (Some(_), None) => false,
        // Two archives: the archive with the later name loads later.
        (Some(a), Some(b)) => a > b,
        (None, None) => false,
    }
}

/// The index of the mod whose copy the game uses.
fn winner(copies: &[(usize, &FileEntry)], loose_files_win: bool) -> usize {
    if loose_files_win
        && let Some((index, _)) = copies.iter().rev().find(|(_, f)| f.container.is_none())
    {
        return *index;
    }
    copies.last().expect("two or more copies").0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::ContentHash;
    use crate::manifest::Format;
    use crate::severity::Severity;

    fn file(path: &str, data: &[u8], container: Option<&str>) -> FileEntry {
        FileEntry {
            path: path.into(),
            size: data.len() as u64,
            hash: ContentHash::of(data),
            container: container.map(String::from),
        }
    }

    fn manifest(name: &str, files: Vec<FileEntry>) -> ModManifest {
        ModManifest {
            name: name.into(),
            source: name.into(),
            format: Format::Folder,
            files,
            plugins: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn finds_conflicts_and_redundant_copies() {
        let mods = vec![
            manifest(
                "A",
                vec![file("a.esp", b"1", None), file("t.dds", b"same", None)],
            ),
            manifest(
                "B",
                vec![file("a.esp", b"2", None), file("t.dds", b"same", None)],
            ),
            manifest("C", vec![file("only.nif", b"x", None)]),
        ];
        let report = analyze(&mods, &Profile::generic());
        assert_eq!(report.conflicts.len(), 1);
        let c = &report.conflicts[0];
        assert_eq!(c.path, "a.esp");
        assert_eq!(c.severity, Severity::Critical);
        assert_eq!(c.winner, "B");
        assert_eq!(report.redundant.len(), 1);
        assert_eq!(report.redundant[0].mods, ["A", "B"]);
        assert_eq!(report.pairs.len(), 1);
        assert_eq!(report.mods.len(), 3);
    }

    #[test]
    fn the_later_mod_wins() {
        let mods = vec![
            manifest("A", vec![file("x.ini", b"1", None)]),
            manifest("B", vec![file("x.ini", b"2", None)]),
            manifest("C", vec![file("x.ini", b"3", None)]),
        ];
        assert_eq!(analyze(&mods, &Profile::generic()).conflicts[0].winner, "C");
    }

    #[test]
    fn loose_files_win_over_archives_when_the_profile_says_so() {
        let mods = vec![
            manifest("Loose", vec![file("t.dds", b"loose", None)]),
            manifest("Packed", vec![file("t.dds", b"packed", Some("packed.bsa"))]),
        ];
        let mut profile = Profile::generic();
        assert_eq!(analyze(&mods, &profile).conflicts[0].winner, "Packed");
        profile.loose_files_win = true;
        assert_eq!(analyze(&mods, &profile).conflicts[0].winner, "Loose");
    }

    #[test]
    fn one_mod_with_a_loose_and_an_archived_copy_is_not_a_conflict() {
        let mods = vec![
            manifest(
                "A",
                vec![
                    file("t.dds", b"archived", Some("a.bsa")),
                    file("t.dds", b"loose", None),
                ],
            ),
            manifest("B", vec![file("other.dds", b"x", None)]),
        ];
        let report = analyze(&mods, &Profile::generic());
        assert!(report.conflicts.is_empty());
        assert!(report.redundant.is_empty());
    }

    #[test]
    fn uses_the_loose_copy_of_a_mod_to_compare() {
        let mods = vec![
            manifest(
                "A",
                vec![
                    file("t.dds", b"archived", Some("a.bsa")),
                    file("t.dds", b"same", None),
                ],
            ),
            manifest("B", vec![file("t.dds", b"same", None)]),
        ];
        let report = analyze(&mods, &Profile::generic());
        assert!(report.conflicts.is_empty());
        assert_eq!(report.redundant.len(), 1);
    }

    #[test]
    fn collects_warnings_with_the_mod_name() {
        let mut m = manifest("A", vec![]);
        m.warnings.push("bad path".into());
        let report = analyze(&[m, manifest("B", vec![])], &Profile::generic());
        assert_eq!(report.warnings, ["A: bad path"]);
    }
}

//! One full run of the engine: read, compare, and add the extra results.

use crate::error::{Error, Result};
use crate::ingest::{ModSource, ingest, make_names_unique, read_files};
use crate::manifest::{BuildOptions, ModManifest};
use crate::profile::Profile;
use crate::registry::Registry;
use crate::report::Report;
use crate::severity::Severity;
use std::collections::{BTreeSet, HashMap};

/// What a run does.
#[derive(Debug, Clone)]
pub struct RunOptions {
    pub profile: Profile,
    /// More ignore globs from the user.
    pub extra_ignore: Vec<String>,
    /// Use the default ignore list.
    pub default_ignores: bool,
    /// Keep only the conflicts at or above this level.
    pub min_severity: Severity,
    /// Compare the copies of text files.
    pub deep: bool,
    /// Suggest a load order.
    pub suggest_order: bool,
    /// Merge the copies of INI files.
    pub merge_ini: bool,
    /// The registry of known conflicts to check.
    pub registry: Option<Registry>,
}

impl Default for RunOptions {
    fn default() -> Self {
        RunOptions {
            profile: Profile::generic(),
            extra_ignore: Vec::new(),
            default_ignores: true,
            min_severity: Severity::Low,
            deep: false,
            suggest_order: false,
            merge_ini: false,
            registry: None,
        }
    }
}

/// The result of a run.
#[derive(Debug, Clone)]
pub struct RunOutput {
    pub report: Report,
    /// The manifests of the mods that the engine could read, in load order.
    pub manifests: Vec<ModManifest>,
    /// The merged INI files: the path in the mods and the text.
    pub merged: Vec<(String, String)>,
}

/// Read the mods, compare them, and build the report. The order of
/// `sources` is the load order.
///
/// A mod that the engine cannot read gives a warning, and the run goes on
/// with the other mods.
pub fn run(sources: &[ModSource], options: &RunOptions) -> Result<RunOutput> {
    let build = options
        .profile
        .build_options(&options.extra_ignore, options.default_ignores)?;
    let mut warnings = Vec::new();
    let mut manifests = Vec::new();
    let mut read_from = Vec::new();
    for source in sources {
        match ingest(source, &build) {
            Ok(m) => {
                manifests.push(m);
                read_from.push(source);
            }
            Err(e) => warnings.push(format!("skipped {}: {e}", source.label())),
        }
    }
    if manifests.len() < 2 {
        return Err(Error::NotEnoughMods(manifests.len()));
    }
    make_names_unique(&mut manifests);

    let mut report = crate::analysis::analyze(&manifests, &options.profile);
    warnings.append(&mut report.warnings);

    if options.suggest_order {
        let (order, mut order_warnings) = crate::order::suggest(&manifests, &report.pairs);
        report.suggested_order = Some(order);
        warnings.append(&mut order_warnings);
    }
    if let Some(registry) = &options.registry {
        report.registry = registry.matches(&manifests);
    }
    report.retain_severity(options.min_severity);

    let mut merged = Vec::new();
    if options.deep || options.merge_ini {
        let copies = read_copies(
            &report,
            &manifests,
            &read_from,
            &build,
            options,
            &mut warnings,
        );
        for conflict in &mut report.conflicts {
            let Some(found) = copies.get(&conflict.path) else {
                continue;
            };
            if options.deep && crate::diff::is_text(&conflict.path) {
                conflict.diff = Some(crate::diff::diff_file(
                    &conflict.path,
                    found,
                    &conflict.winner,
                ));
            }
            if options.merge_ini
                && crate::path::extension(&conflict.path) == Some("ini")
                && found.len() >= 2
            {
                let texts: Vec<(String, String)> = found
                    .iter()
                    .map(|(m, b)| (m.clone(), String::from_utf8_lossy(b).into_owned()))
                    .collect();
                let (text, note) = crate::patch::merge_ini(&conflict.path, &texts);
                report.patches.push(note);
                merged.push((conflict.path.clone(), text));
            }
        }
    }

    report.warnings = warnings;
    Ok(RunOutput {
        report,
        manifests,
        merged,
    })
}

/// For each path: the mod name and the bytes of each copy, in load order.
type Copies = HashMap<String, Vec<(String, Vec<u8>)>>;

/// Read the loose copies of the text files in conflict. Each mod is read
/// one time. The result maps a path to the mod name and bytes of each copy,
/// in load order.
fn read_copies(
    report: &Report,
    manifests: &[ModManifest],
    sources: &[&ModSource],
    build: &BuildOptions,
    options: &RunOptions,
    warnings: &mut Vec<String>,
) -> Copies {
    let wanted_path = |path: &str| {
        (options.deep && crate::diff::is_text(path))
            || (options.merge_ini && crate::path::extension(path) == Some("ini"))
    };
    let mut per_mod: HashMap<&str, BTreeSet<String>> = HashMap::new();
    for conflict in &report.conflicts {
        if !wanted_path(&conflict.path) {
            continue;
        }
        for p in conflict.providers.iter().filter(|p| p.container.is_none()) {
            per_mod
                .entry(p.mod_name.as_str())
                .or_default()
                .insert(conflict.path.clone());
        }
    }
    let mut by_mod: HashMap<&str, HashMap<String, Vec<u8>>> = HashMap::new();
    for (m, source) in manifests.iter().zip(sources) {
        let Some(paths) = per_mod.get(m.name.as_str()) else {
            continue;
        };
        match read_files(source, build, paths) {
            Ok(files) => {
                by_mod.insert(m.name.as_str(), files);
            }
            Err(e) => warnings.push(format!("{}: cannot read files to compare: {e}", m.name)),
        }
    }
    let mut out = Copies::new();
    for conflict in &report.conflicts {
        let mut copies = Vec::new();
        for p in &conflict.providers {
            if let Some(bytes) = by_mod
                .get(p.mod_name.as_str())
                .and_then(|files| files.get(&conflict.path))
            {
                copies.push((p.mod_name.clone(), bytes.clone()));
            }
        }
        if !copies.is_empty() {
            out.insert(conflict.path.clone(), copies);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::FileDiff;
    use crate::ingest::zip::tests::build as zip;

    fn source(name: &str, files: &[(&str, &[u8])]) -> ModSource {
        ModSource::Bytes {
            name: format!("{name}.zip"),
            data: zip(files),
        }
    }

    #[test]
    fn full_run_with_diffs_order_and_merge() {
        let sources = vec![
            source("A", &[("a.ini", b"[S]\nx=1\nk=1\n"), ("t.dds", b"a")]),
            source(
                "B",
                &[
                    ("a.ini", b"[S]\ny=2\nk=2\n"),
                    ("t.dds", b"b"),
                    ("readme.txt", b"r"),
                ],
            ),
            ModSource::Bytes {
                name: "broken.zip".into(),
                data: b"PK\x03\x04broken".to_vec(),
            },
        ];
        let options = RunOptions {
            deep: true,
            merge_ini: true,
            suggest_order: true,
            ..RunOptions::default()
        };
        let out = run(&sources, &options).unwrap();
        let report = &out.report;
        assert_eq!(report.mods.len(), 2);
        assert_eq!(report.conflicts.len(), 2);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.starts_with("skipped broken.zip"))
        );
        let ini = report.conflicts.iter().find(|c| c.path == "a.ini").unwrap();
        assert!(matches!(ini.diff, Some(FileDiff::Keys { .. })));
        let dds = report.conflicts.iter().find(|c| c.path == "t.dds").unwrap();
        assert!(dds.diff.is_none());
        assert_eq!(report.patches.len(), 1);
        assert_eq!(report.patches[0].overlaps.len(), 1);
        assert_eq!(out.merged[0].0, "a.ini");
        assert!(out.merged[0].1.contains("x=1"));
        assert!(out.merged[0].1.contains("y=2"));
        assert_eq!(report.suggested_order.as_ref().unwrap().len(), 2);
    }

    #[test]
    fn min_severity_filters_conflicts() {
        let sources = vec![
            source("A", &[("a.esp", b"1"), ("t.dds", b"a")]),
            source("B", &[("a.esp", b"2"), ("t.dds", b"b")]),
        ];
        let options = RunOptions {
            min_severity: Severity::Critical,
            ..RunOptions::default()
        };
        let out = run(&sources, &options).unwrap();
        assert_eq!(out.report.conflicts.len(), 1);
        assert_eq!(out.report.conflicts[0].path, "a.esp");
    }

    #[test]
    fn needs_two_readable_mods() {
        let sources = vec![
            source("A", &[("a.esp", b"1")]),
            ModSource::Bytes {
                name: "x.bin".into(),
                data: b"nothing".to_vec(),
            },
        ];
        let err = run(&sources, &RunOptions::default()).unwrap_err();
        assert!(matches!(err, Error::NotEnoughMods(1)));
    }

    #[test]
    fn checks_the_registry() {
        let a = source("A", &[("a.esp", b"1")]);
        let b = source("B", &[("b.esp", b"2")]);
        let entry = format!(
            "id = \"x\"\ntitle = \"t\"\ngame = \"g\"\nseverity = \"high\"\nnote = \"n\"\n\
             [[mods]]\nname = \"A\"\n[[mods.files]]\npath = \"a.esp\"\nsha256 = \"{}\"\n",
            crate::ContentHash::of(b"1")
        );
        let registry = Registry::from_entries(&[("x.toml".into(), entry)]).unwrap();
        let options = RunOptions {
            registry: Some(registry),
            ..RunOptions::default()
        };
        let out = run(&[a, b], &options).unwrap();
        assert_eq!(out.report.registry.len(), 1);
        assert_eq!(out.report.registry[0].mods, ["A"]);
    }
}

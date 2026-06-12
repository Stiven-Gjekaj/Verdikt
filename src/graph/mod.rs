//! Conflict-graph construction and load-order inference.

pub mod types;

use crate::manifest::ModManifest;
use crate::scoring::severity_for_path;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use types::{ConflictEdge, ConflictFile, ConflictReport, Redundancy, Severity};

/// Build the conflict graph for a set of mods (§6.4).
///
/// The returned report contains the *unfiltered* conflict set; severity
/// filtering is applied by the caller.
pub fn build_graph(mods: &[ModManifest]) -> ConflictReport {
    // Per-mod path -> hash lookup.
    let maps: Vec<HashMap<&str, &[u8; 32]>> = mods
        .iter()
        .map(|m| m.files.iter().map(|f| (f.path.as_str(), &f.hash)).collect())
        .collect();

    let mut conflicts: Vec<ConflictEdge> = Vec::new();
    let mut redundancies: Vec<Redundancy> = Vec::new();

    let n = mods.len();
    for i in 0..n {
        for j in (i + 1)..n {
            // Order the pair so that mod_a.name < mod_b.name.
            let (a, b) = if mods[i].name < mods[j].name {
                (i, j)
            } else {
                (j, i)
            };
            let map_a = &maps[a];
            let map_b = &maps[b];
            // Iterate the smaller map for the intersection.
            let (small, large) = if map_a.len() <= map_b.len() {
                (map_a, map_b)
            } else {
                (map_b, map_a)
            };

            let mut files: Vec<ConflictFile> = Vec::new();
            for (path, h_small) in small.iter() {
                if let Some(h_large) = large.get(path) {
                    if h_small == h_large {
                        redundancies.push(Redundancy {
                            mod_a: mods[a].name.clone(),
                            mod_b: mods[b].name.clone(),
                            path: (*path).to_string(),
                        });
                    } else {
                        files.push(ConflictFile {
                            path: (*path).to_string(),
                            severity: severity_for_path(path),
                            diff: None,
                        });
                    }
                }
            }

            if !files.is_empty() {
                files.sort_by(|x, y| x.path.cmp(&y.path));
                let max_severity = files.iter().map(|f| f.severity).max().unwrap();
                let mut severity_counts: BTreeMap<Severity, usize> = BTreeMap::new();
                for f in &files {
                    *severity_counts.entry(f.severity).or_insert(0) += 1;
                }
                let count = files.len();
                conflicts.push(ConflictEdge {
                    mod_a: mods[a].name.clone(),
                    mod_b: mods[b].name.clone(),
                    files,
                    max_severity,
                    severity_counts,
                    count,
                });
            }
        }
    }

    conflicts.sort_by(|x, y| (x.mod_a.as_str(), x.mod_b.as_str()).cmp(&(&y.mod_a, &y.mod_b)));
    redundancies.sort_by(|x, y| {
        (x.mod_a.as_str(), x.mod_b.as_str(), x.path.as_str()).cmp(&(
            y.mod_a.as_str(),
            y.mod_b.as_str(),
            y.path.as_str(),
        ))
    });

    ConflictReport {
        mods: mods.to_vec(),
        conflicts,
        redundancies,
        suggested_order: None,
    }
}

/// Suggest a deterministic load order from the unfiltered conflict set (§6.5).
pub fn suggest_order(report: &ConflictReport) -> Vec<String> {
    let names: Vec<&str> = report.mods.iter().map(|m| m.name.as_str()).collect();
    let pathsets: HashMap<&str, HashSet<&str>> = report
        .mods
        .iter()
        .map(|m| {
            (
                m.name.as_str(),
                m.files.iter().map(|f| f.path.as_str()).collect(),
            )
        })
        .collect();

    let mut adj: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut indeg: BTreeMap<&str, usize> = names.iter().map(|n| (*n, 0usize)).collect();

    for edge in &report.conflicts {
        let a = edge.mod_a.as_str();
        let b = edge.mod_b.as_str();
        let sa = &pathsets[a];
        let sb = &pathsets[b];
        // files(A) ⊂ files(B) (proper subset) => A loads before B.
        if sa.len() < sb.len() && sa.is_subset(sb) && adj.entry(a).or_default().insert(b) {
            *indeg.get_mut(b).unwrap() += 1;
        } else if sb.len() < sa.len() && sb.is_subset(sa) && adj.entry(b).or_default().insert(a) {
            *indeg.get_mut(a).unwrap() += 1;
        }
    }

    // Kahn's algorithm with alphabetical tie-breaking.
    let mut ready: BTreeSet<&str> = indeg
        .iter()
        .filter_map(|(&name, &d)| if d == 0 { Some(name) } else { None })
        .collect();
    let mut order: Vec<String> = Vec::with_capacity(names.len());

    while let Some(&node) = ready.iter().next() {
        ready.remove(node);
        order.push(node.to_string());
        if let Some(succs) = adj.get(node) {
            for &s in succs {
                let d = indeg.get_mut(s).unwrap();
                *d -= 1;
                if *d == 0 {
                    ready.insert(s);
                }
            }
        }
    }

    if order.len() < names.len() {
        eprintln!("warning: load-order cycle detected; remaining mods ordered alphabetically");
        let placed: HashSet<&str> = order.iter().map(|s| s.as_str()).collect();
        let mut remaining: Vec<&str> = names
            .iter()
            .copied()
            .filter(|n| !placed.contains(n))
            .collect();
        remaining.sort_unstable();
        order.extend(remaining.into_iter().map(|s| s.to_string()));
    }

    order
}

//! The suggested load order.

use crate::manifest::ModManifest;
use crate::report::Pair;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Why one mod must load before another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    /// A plugin of the later mod has a plugin of the earlier mod as a
    /// master. The game does not start if this order is wrong.
    Master,
    /// The files of the earlier mod are a part of the files of the later
    /// mod, so the later mod is probably a patch for it.
    Subset,
}

/// Suggest a load order. The result holds the mod names in order and the
/// warnings.
///
/// The function keeps the given order where no rule applies. It breaks a
/// cycle first with the subset rules, because the master rules are facts and
/// the subset rules are guesses.
pub fn suggest(mods: &[ModManifest], pairs: &[Pair]) -> (Vec<String>, Vec<String>) {
    let index: HashMap<&str, usize> = mods
        .iter()
        .enumerate()
        .map(|(i, m)| (m.name.as_str(), i))
        .collect();
    let mut edges: BTreeSet<(usize, usize, Strength)> = BTreeSet::new();

    // Master rules.
    let mut plugin_owner: HashMap<&str, usize> = HashMap::new();
    for (i, m) in mods.iter().enumerate() {
        for plugin in &m.plugins {
            plugin_owner.insert(plugin.name.as_str(), i);
        }
    }
    for (i, m) in mods.iter().enumerate() {
        for plugin in &m.plugins {
            for master in &plugin.masters {
                if let Some(&owner) = plugin_owner.get(master.as_str())
                    && owner != i
                {
                    edges.insert((owner, i, Strength::Master));
                }
            }
        }
    }

    // Subset rules, only for pairs of mods that conflict.
    let paths: Vec<HashSet<&str>> = mods
        .iter()
        .map(|m| m.files.iter().map(|f| f.path.as_str()).collect())
        .collect();
    for pair in pairs {
        let (Some(&a), Some(&b)) = (
            index.get(pair.mod_a.as_str()),
            index.get(pair.mod_b.as_str()),
        ) else {
            continue;
        };
        if paths[a].len() < paths[b].len() && paths[a].is_subset(&paths[b]) {
            edges.insert((a, b, Strength::Subset));
        } else if paths[b].len() < paths[a].len() && paths[b].is_subset(&paths[a]) {
            edges.insert((b, a, Strength::Subset));
        }
    }

    let mut warnings = Vec::new();
    let all: Vec<(usize, usize)> = edges.iter().map(|(a, b, _)| (*a, *b)).collect();
    let order = match topo(mods.len(), &all) {
        Ok(order) => order,
        Err(_) => {
            let hard: Vec<(usize, usize)> = edges
                .iter()
                .filter(|(_, _, s)| *s == Strength::Master)
                .map(|(a, b, _)| (*a, *b))
                .collect();
            if hard.len() < all.len() {
                warnings.push(
                    "the subset rules make a cycle; the order uses only the plugin masters"
                        .to_string(),
                );
            }
            match topo(mods.len(), &hard) {
                Ok(order) => order,
                Err(partial) => {
                    warnings.push(
                        "the plugin masters make a cycle; the mods in the cycle keep the given order"
                            .to_string(),
                    );
                    partial
                }
            }
        }
    };
    (
        order.into_iter().map(|i| mods[i].name.clone()).collect(),
        warnings,
    )
}

/// Sort the nodes so that each edge goes forward. Among the nodes that are
/// ready, the node with the lowest index goes first. On a cycle, return an
/// order with the rest of the nodes at the end in index order.
fn topo(count: usize, edges: &[(usize, usize)]) -> Result<Vec<usize>, Vec<usize>> {
    let mut indegree = vec![0usize; count];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
    for &(a, b) in edges {
        next[a].push(b);
        indegree[b] += 1;
    }
    let mut ready: BTreeSet<usize> = (0..count).filter(|&i| indegree[i] == 0).collect();
    let mut order = Vec::with_capacity(count);
    while let Some(node) = ready.pop_first() {
        order.push(node);
        for &n in &next[node] {
            indegree[n] -= 1;
            if indegree[n] == 0 {
                ready.insert(n);
            }
        }
    }
    if order.len() == count {
        Ok(order)
    } else {
        let placed: HashSet<usize> = order.iter().copied().collect();
        order.extend((0..count).filter(|i| !placed.contains(i)));
        Err(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::ContentHash;
    use crate::manifest::{FileEntry, Format};
    use crate::plugin::PluginInfo;
    use crate::profile::Profile;

    fn manifest(name: &str, paths: &[&str], plugins: &[(&str, &[&str])]) -> ModManifest {
        ModManifest {
            name: name.into(),
            source: name.into(),
            format: Format::Folder,
            files: paths
                .iter()
                .map(|p| FileEntry {
                    path: p.to_string(),
                    size: 1,
                    hash: ContentHash::of(format!("{name}{p}").as_bytes()),
                    container: None,
                })
                .collect(),
            plugins: plugins
                .iter()
                .map(|(n, masters)| PluginInfo {
                    name: n.to_string(),
                    masters: masters.iter().map(|m| m.to_string()).collect(),
                    is_master: false,
                    is_light: false,
                })
                .collect(),
            warnings: Vec::new(),
        }
    }

    fn order(mods: &[ModManifest]) -> (Vec<String>, Vec<String>) {
        let report = crate::analysis::analyze(mods, &Profile::generic());
        suggest(mods, &report.pairs)
    }

    #[test]
    fn masters_load_first() {
        let mods = vec![
            manifest(
                "Patch",
                &["patch.esp"],
                &[("patch.esp", &["base.esm", "skyrim.esm"])],
            ),
            manifest("Base", &["base.esm"], &[("base.esm", &["skyrim.esm"])]),
        ];
        assert_eq!(order(&mods).0, ["Base", "Patch"]);
    }

    #[test]
    fn a_subset_loads_before_its_superset() {
        let mods = vec![
            manifest("Big", &["a.dds", "b.dds", "c.dds"], &[]),
            manifest("Small", &["a.dds"], &[]),
        ];
        assert_eq!(order(&mods).0, ["Small", "Big"]);
    }

    #[test]
    fn keeps_the_given_order_without_rules() {
        let mods = vec![
            manifest("Zeta", &["a.dds"], &[]),
            manifest("Alpha", &["a.dds"], &[]),
        ];
        let (names, warnings) = order(&mods);
        assert_eq!(names, ["Zeta", "Alpha"]);
        assert!(warnings.is_empty());
    }

    #[test]
    fn masters_win_over_a_subset_cycle() {
        // The subset rule says Small before Big. The master rule says Big
        // before Small. The master rule is a fact, so it wins.
        let mods = vec![
            manifest("Small", &["small.esp"], &[("small.esp", &["big.esm"])]),
            manifest("Big", &["small.esp", "big.esm"], &[("big.esm", &[])]),
        ];
        let (names, warnings) = order(&mods);
        assert_eq!(names, ["Big", "Small"]);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn a_master_cycle_keeps_the_given_order() {
        let mods = vec![
            manifest("A", &["a.esp"], &[("a.esp", &["b.esp"])]),
            manifest("B", &["b.esp"], &[("b.esp", &["a.esp"])]),
        ];
        let (names, warnings) = order(&mods);
        assert_eq!(names, ["A", "B"]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("masters make a cycle"));
    }
}

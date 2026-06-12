//! Conflict graph: conflict-vs-redundancy detection and load-order inference.

mod common;

use common::make_zip;
use tempfile::TempDir;
use verdikt::graph::{build_graph, suggest_order};
use verdikt::ingestion::ingest;
use verdikt::manifest::ModManifest;

fn ingest_all(paths: &[std::path::PathBuf]) -> Vec<ModManifest> {
    paths.iter().map(|p| ingest(p).unwrap()).collect()
}

#[test]
fn same_path_different_hash_is_conflict_same_hash_is_redundancy() {
    let td = TempDir::new().unwrap();
    let a = make_zip(
        td.path(),
        "ModA.zip",
        &[("shared.dds", b"identical"), ("x.lua", b"version-a")],
    );
    let b = make_zip(
        td.path(),
        "ModB.zip",
        &[("shared.dds", b"identical"), ("x.lua", b"version-b")],
    );
    let mods = ingest_all(&[a, b]);
    let report = build_graph(&mods);

    assert_eq!(report.conflicts.len(), 1);
    let edge = &report.conflicts[0];
    assert_eq!(edge.mod_a, "ModA");
    assert_eq!(edge.mod_b, "ModB");
    assert_eq!(edge.files.len(), 1);
    assert_eq!(edge.files[0].path, "x.lua");

    assert_eq!(report.redundancies.len(), 1);
    assert_eq!(report.redundancies[0].path, "shared.dds");
}

#[test]
fn disjoint_mods_produce_no_conflicts() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("a.txt", b"1")]);
    let b = make_zip(td.path(), "ModB.zip", &[("b.txt", b"2")]);
    let report = build_graph(&ingest_all(&[a, b]));
    assert!(report.conflicts.is_empty());
    assert!(report.redundancies.is_empty());
}

#[test]
fn load_order_places_subset_before_superset() {
    let td = TempDir::new().unwrap();
    // ModA's files are a proper subset of ModB's, and they conflict on x.txt.
    let a = make_zip(td.path(), "ModA.zip", &[("x.txt", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.txt", b"b"), ("y.txt", b"y")]);
    let report = build_graph(&ingest_all(&[a, b]));
    let order = suggest_order(&report);
    assert_eq!(order, vec!["ModA".to_string(), "ModB".to_string()]);
}

#[test]
fn unrelated_mods_order_alphabetically() {
    let td = TempDir::new().unwrap();
    // Built out of alphabetical order; no subset relationships.
    let b = make_zip(td.path(), "ModB.zip", &[("p.txt", b"1")]);
    let a = make_zip(td.path(), "ModA.zip", &[("q.txt", b"2")]);
    let c = make_zip(td.path(), "ModC.zip", &[("r.txt", b"3")]);
    let report = build_graph(&ingest_all(&[b, a, c]));
    let order = suggest_order(&report);
    assert_eq!(
        order,
        vec!["ModA".to_string(), "ModB".to_string(), "ModC".to_string()]
    );
}

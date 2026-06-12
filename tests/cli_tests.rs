//! End-to-end CLI behavior: exit codes, mods-folder mode, partial failure,
//! deep diffing, and the JSON / dot / mermaid output formats.

mod common;

use common::{make_zip, write_raw};
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

/// Run the verdikt binary, returning (exit code, stdout, stderr).
fn run<P: AsRef<Path>>(paths: &[P]) -> (i32, String, String) {
    run_with(&[], paths)
}

fn run_with<P: AsRef<Path>>(extra: &[&str], paths: &[P]) -> (i32, String, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_verdikt"));
    cmd.arg("check");
    cmd.args(extra);
    cmd.args(paths.iter().map(|p| p.as_ref()));
    let out = cmd.output().expect("failed to spawn verdikt");
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn exit_zero_when_no_conflicts() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("a.txt", b"1")]);
    let b = make_zip(td.path(), "ModB.zip", &[("b.txt", b"2")]);
    let (code, stdout, _) = run(&[&a, &b]);
    assert_eq!(code, 0);
    assert!(stdout.contains("CONFLICTS (0 pairs)"));
}

#[test]
fn exit_one_when_conflict() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.lua", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.lua", b"b")]);
    let (code, stdout, _) = run(&[&a, &b]);
    assert_eq!(code, 1);
    assert!(stdout.contains("x.lua"));
}

#[test]
fn exit_two_with_single_mod() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.lua", b"a")]);
    let (code, _, stderr) = run(&[&a]);
    assert_eq!(code, 2);
    assert!(stderr.contains("at least two mods"));
}

#[test]
fn mods_folder_mode_resolves_two_mods() {
    let td = TempDir::new().unwrap();
    let folder = td.path().join("mods");
    std::fs::create_dir_all(&folder).unwrap();
    make_zip(&folder, "ModA.zip", &[("a.txt", b"1")]);
    make_zip(&folder, "ModB.zip", &[("b.txt", b"2")]);
    let (code, stdout, _) = run(&[&folder]);
    assert_eq!(code, 0);
    assert!(stdout.contains("2 mods analyzed"));
}

#[test]
fn partial_failure_warns_and_continues() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.lua", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.lua", b"b")]);
    // Zip magic bytes followed by garbage → detected as zip, fails to parse.
    let bad = write_raw(td.path(), "Bad.zip", b"PK\x03\x04garbage-not-a-real-zip");
    let (code, stdout, stderr) = run(&[&a, &b, &bad]);
    assert!(stderr.contains("warning: skipping"));
    // The remaining two mods are still analyzed and conflict.
    assert_eq!(code, 1);
    assert!(stdout.contains("2 mods analyzed"));
}

#[test]
fn severity_filter_drops_low_only_conflicts() {
    let td = TempDir::new().unwrap();
    // The only conflict is on a .dds texture → Low severity.
    let a = make_zip(td.path(), "ModA.zip", &[("t.dds", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("t.dds", b"b")]);
    let (code, stdout, _) = run_with(&["--severity", "high"], &[&a, &b]);
    assert_eq!(code, 0);
    assert!(stdout.contains("CONFLICTS (0 pairs)"));
}

#[test]
fn deep_diff_shows_changed_line() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("settings.ini", b"a=1\nb=2\n")]);
    let b = make_zip(td.path(), "ModB.zip", &[("settings.ini", b"a=1\nb=3\n")]);
    let (code, stdout, _) = run_with(&["--deep"], &[&a, &b]);
    assert_eq!(code, 1);
    assert!(stdout.contains("settings.ini"));
    assert!(stdout.contains("b=3"));
}

#[test]
fn json_output_parses_with_expected_conflicts() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.lua", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.lua", b"b")]);
    let (code, stdout, _) = run_with(&["--format", "json"], &[&a, &b]);
    assert_eq!(code, 1);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(value["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(value["conflicts"][0]["files"][0]["severity"], "critical");
}

#[test]
fn dot_output_has_nodes_and_edge() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.lua", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.lua", b"b")]);
    let (_, stdout, _) = run_with(&["--output", "dot"], &[&a, &b]);
    assert!(stdout.contains("graph verdikt"));
    assert!(stdout.contains("\"ModA\""));
    assert!(stdout.contains("\"ModB\""));
    assert!(stdout.contains(" -- "));
}

#[test]
fn mermaid_output_starts_with_graph_lr() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.lua", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.lua", b"b")]);
    let (_, stdout, _) = run_with(&["--output", "mermaid"], &[&a, &b]);
    assert!(stdout.starts_with("graph LR"));
}

#[test]
fn suggest_order_appears_in_report() {
    let td = TempDir::new().unwrap();
    let a = make_zip(td.path(), "ModA.zip", &[("x.txt", b"a")]);
    let b = make_zip(td.path(), "ModB.zip", &[("x.txt", b"b"), ("y.txt", b"y")]);
    let (_, stdout, _) = run_with(&["--suggest-order"], &[&a, &b]);
    assert!(stdout.contains("Suggested load order:"));
    assert!(stdout.contains("ModA → ModB"));
}

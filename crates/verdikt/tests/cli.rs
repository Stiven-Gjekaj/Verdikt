//! Tests that run the `verdikt` binary.

use assert_cmd::Command;
use predicates::prelude::*;
use std::io::Write;
use std::path::Path;

fn zip(path: &Path, files: &[(&str, &[u8])]) {
    let file = std::fs::File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    for (name, data) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}

fn verdikt() -> Command {
    Command::cargo_bin("verdikt").unwrap()
}

#[test]
fn conflicts_give_exit_code_1() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.zip");
    let b = dir.path().join("b.zip");
    zip(&a, &[("x.esp", b"1"), ("readme.txt", b"a")]);
    zip(&b, &[("x.esp", b"2"), ("readme.txt", b"b")]);
    verdikt()
        .args(["check", "--color", "never"])
        .arg(&a)
        .arg(&b)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("CRITICAL  x.esp"))
        .stdout(predicate::str::contains("readme").not());
}

#[test]
fn no_conflicts_give_exit_code_0() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("mods/one")).unwrap();
    std::fs::create_dir_all(dir.path().join("mods/two")).unwrap();
    std::fs::write(dir.path().join("mods/one/a.dds"), b"a").unwrap();
    std::fs::write(dir.path().join("mods/two/b.dds"), b"b").unwrap();
    verdikt()
        .args(["check", "--color", "never"])
        .arg(dir.path().join("mods"))
        .assert()
        .code(0)
        .stdout(predicate::str::contains("Result: no conflicts."));
}

#[test]
fn errors_give_exit_code_2() {
    verdikt()
        .args(["check", "/no/such/a.zip", "/no/such/b.zip"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("does not exist"));
    verdikt()
        .args(["check", "--game", "nope", "a", "b"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .assert()
        .code(2);
}

#[test]
fn severity_filter_hides_low_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.zip");
    let b = dir.path().join("b.zip");
    zip(&a, &[("t.dds", b"1")]);
    zip(&b, &[("t.dds", b"2")]);
    verdikt()
        .args(["check", "--severity", "high"])
        .arg(&a)
        .arg(&b)
        .assert()
        .code(0);
}

#[test]
fn other_formats_render() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.zip");
    let b = dir.path().join("b.zip");
    zip(&a, &[("x.ini", b"1")]);
    zip(&b, &[("x.ini", b"2")]);
    let run = |format: &str| {
        let out = verdikt()
            .args(["check", "--format", format])
            .arg(&a)
            .arg(&b)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        String::from_utf8(out.stdout).unwrap()
    };
    let json: serde_json::Value = serde_json::from_str(&run("json")).unwrap();
    assert_eq!(json["conflicts"][0]["path"], "x.ini");
    assert!(run("dot").contains("\"a\" -- \"b\" [label=\"1 file, high\""));
    assert!(run("mermaid").contains("m0 ---|\"1 file, high\"| m1"));
}

#[test]
fn deep_shows_key_changes_and_order_is_suggested() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("big.zip");
    let small = dir.path().join("small.zip");
    zip(&big, &[("x.ini", b"[S]\nk=big\n"), ("y.dds", b"1")]);
    zip(&small, &[("x.ini", b"[S]\nk=small\n")]);
    verdikt()
        .args(["check", "--color", "never", "--deep", "--suggest-order"])
        .arg(&big)
        .arg(&small)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("[S] k: big=big  small=small"))
        .stdout(predicate::str::contains(
            "Suggested load order\n   1. small\n   2. big",
        ));
}

#[test]
fn patch_writes_merged_ini_files() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.zip");
    let b = dir.path().join("b.zip");
    zip(&a, &[("SKSE/Plugins/x.ini", b"[S]\nfromA=1\n")]);
    zip(&b, &[("skse/plugins/X.ini", b"[S]\nfromB=2\n")]);
    let out_dir = dir.path().join("verdikt-patches");
    verdikt()
        .args(["check", "--color", "never", "--patch"])
        .arg(&out_dir)
        .arg(&a)
        .arg(&b)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("Merged INI files"));
    let merged = std::fs::read_to_string(out_dir.join("skse/plugins/x.ini")).unwrap();
    assert!(merged.contains("fromA=1"));
    assert!(merged.contains("fromB=2"));
}

#[test]
fn registry_build_fingerprint_and_match() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.zip");
    let b = dir.path().join("b.zip");
    zip(&a, &[("a.esp", b"plugin a"), ("t.dds", b"x")]);
    zip(&b, &[("b.esp", b"plugin b")]);

    let out = verdikt()
        .args(["registry", "fingerprint", "--files", "1"])
        .arg(&a)
        .output()
        .unwrap();
    assert!(out.status.success());
    let pattern = String::from_utf8(out.stdout).unwrap();
    assert!(pattern.contains("path = \"a.esp\""));

    let entries = dir.path().join("entries");
    std::fs::create_dir(&entries).unwrap();
    let entry = format!(
        "id = \"a-known\"\ntitle = \"A has a known problem\"\ngame = \"test\"\n\
         severity = \"high\"\nnote = \"It breaks.\"\n\n{pattern}"
    );
    std::fs::write(entries.join("a-known.toml"), entry).unwrap();
    let built = dir.path().join("registry.json");
    verdikt()
        .args(["registry", "build", "--entries"])
        .arg(&entries)
        .arg("--output")
        .arg(&built)
        .assert()
        .success();
    verdikt()
        .args(["registry", "build", "--check", "--entries"])
        .arg(&entries)
        .arg("--output")
        .arg(&built)
        .assert()
        .success();

    // Other line ends do not make the file out of date.
    let crlf = std::fs::read_to_string(&built)
        .unwrap()
        .replace('\n', "\r\n");
    std::fs::write(&built, crlf).unwrap();
    verdikt()
        .args(["registry", "build", "--check", "--entries"])
        .arg(&entries)
        .arg("--output")
        .arg(&built)
        .assert()
        .success();

    // A downloaded copy in the cache folder replaces the built-in copy.
    let cache = dir.path().join("cache");
    std::fs::create_dir(&cache).unwrap();
    std::fs::copy(&built, cache.join("registry.json")).unwrap();
    verdikt()
        .env("VERDIKT_CACHE_DIR", &cache)
        .args(["check", "--color", "never"])
        .arg(&a)
        .arg(&b)
        .assert()
        .code(0)
        .stdout(predicate::str::contains("A has a known problem"));
    verdikt()
        .env("VERDIKT_CACHE_DIR", &cache)
        .args(["check", "--no-registry"])
        .arg(&a)
        .arg(&b)
        .assert()
        .stdout(predicate::str::contains("known problem").not());
}

#[test]
fn the_repository_registry_is_up_to_date() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    verdikt()
        .current_dir(&root)
        .args(["registry", "build", "--check"])
        .assert()
        .success();
}

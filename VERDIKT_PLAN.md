# Verdikt — One-Shot Implementation Spec

> A game-agnostic mod conflict analysis engine built in Rust.
> Tagline: *"Know before you load."*

This document is a complete, self-contained specification. An implementer (human or AI)
should be able to build, test, and ship Verdikt v1 from this file alone, in a single pass,
without asking any clarifying questions. Every behavior an implementer would otherwise
have to guess — versions, defaults, algorithms, error handling, exit codes, test data —
is pinned down here.

---

## 1. Overview

Verdikt ingests mod archives in common formats, builds a file manifest per mod, constructs
a conflict graph, scores conflict severity, and reports results via CLI. It requires no
game-specific rules or databases — conflicts are derived purely from file structure.

**Goals (v1):**

- Detect file-level conflicts between 2+ mods supplied as `.zip`/`.pak`, `.7z`, or unpacked directories.
- Score each conflict by file-extension severity heuristics.
- Report as a colored terminal report, JSON, Graphviz dot, or Mermaid.
- Optionally show line-level diffs for conflicting text/config files (`--deep`).
- Optionally suggest a load order (`--suggest-order`).

**Non-goals (v1) — explicitly out of scope:**

- `.ba2` / `.bsa` Bethesda binary archive parsers (cannot be verified without real game
  fixtures; deferred — see §12).
- Patch/merge file generation, TUI mode, web UI, community registry (deferred — see §12).
- Game-specific plugin logic of any kind.

---

## 2. Project Setup

```bash
cargo new verdikt --bin
```

Toolchain: stable Rust ≥ 1.93 (MSRV is driven by `sevenz-rust2`). Edition 2024.

### Cargo.toml dependencies

Versions below were verified against crates.io on 2026-06-12. Prefer adding them with
`cargo add` so minor versions resolve cleanly; if `cargo add` is unavailable, the blocks
below are valid as written.

```toml
[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
owo-colors = "4"
petgraph = "0.8"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sevenz-rust2 = "0.21"   # NOTE: the old `sevenz-rust` crate is unmaintained; use the `2` fork
sha2 = "0.11"
similar = "3"
thiserror = "2"
walkdir = "2"
zip = "8"

[dev-dependencies]
tempfile = "3"
```

Notes:

- `sevenz-rust2` default features include `compress`, so tests can *write* `.7z` archives.
- `zip` default features include deflate read/write; no extra features needed.
- `owo-colors` provides terminal colors; disable styling when stdout is not a TTY
  (use `std::io::IsTerminal`).

---

## 3. Module Map

```
src/
├── main.rs            # Entry: parse CLI, run, map errors to exit codes
├── cli.rs             # clap derive types (Cli, Command, CheckArgs, enums)
├── error.rs           # VerdiktError (thiserror)
├── ingestion/
│   ├── mod.rs         # Format detection + dispatch; mod-set resolution
│   ├── zip.rs         # .zip / .pak reader
│   ├── sevenz.rs      # .7z reader
│   └── directory.rs   # Unpacked-directory reader (walkdir)
├── manifest/
│   ├── mod.rs         # re-exports
│   └── types.rs       # ModManifest, FileEntry, ArchiveFormat
├── graph/
│   ├── mod.rs         # build_graph(), suggest_order()
│   └── types.rs       # Severity, ConflictEdge, Redundancy, ConflictReport
├── scoring/
│   └── mod.rs         # severity_for_path()
├── diffing/
│   └── mod.rs         # deep_diff() for text conflicts
└── output/
    ├── mod.rs         # dispatch on OutputKind
    ├── cli_report.rs  # colored terminal report
    ├── json.rs        # JSON serializer
    ├── dot.rs         # Graphviz export
    └── mermaid.rs     # Mermaid export
tests/
├── common/mod.rs      # programmatic archive builders (no binary fixtures!)
├── ingestion_tests.rs
├── graph_tests.rs
├── scoring_tests.rs
└── cli_tests.rs
docs/
├── format_support.md  # short doc: supported formats + magic bytes
└── severity_rules.md  # short doc: the table from §7
```

Key public signatures (modules may add private helpers freely):

```rust
// ingestion/mod.rs
pub fn resolve_mod_paths(args: &[PathBuf]) -> Result<Vec<PathBuf>, VerdiktError>;
pub fn ingest(path: &Path) -> Result<ModManifest, VerdiktError>;
pub fn detect_format(path: &Path) -> Result<ArchiveFormat, VerdiktError>;
pub fn read_file(manifest: &ModManifest, inner_path: &str) -> Result<Vec<u8>, VerdiktError>;

// graph/mod.rs
pub fn build_graph(mods: &[ModManifest]) -> ConflictReport;
pub fn suggest_order(report: &ConflictReport) -> Vec<String>;

// scoring/mod.rs
pub fn severity_for_path(path: &str) -> Severity;

// diffing/mod.rs
pub fn deep_diff(a: &ModManifest, b: &ModManifest, path: &str) -> Option<String>;
```

---

## 4. Data Structures (complete definitions)

```rust
// manifest/types.rs
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArchiveFormat { Zip, SevenZ, Directory }

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub path: String,          // normalized (see §6.1)
    pub size: u64,
    #[serde(serialize_with = "hex_hash")] // serialize as 64-char lowercase hex
    pub hash: [u8; 32],        // SHA-256 of uncompressed content
}

#[derive(Debug, Clone, Serialize)]
pub struct ModManifest {
    pub name: String,          // see §6.2
    pub source_path: PathBuf,
    pub format: ArchiveFormat,
    pub files: Vec<FileEntry>, // sorted by path, ascending
}
```

```rust
// graph/types.rs
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Severity { Low, Medium, High, Critical }   // derives Ord: Low < ... < Critical

#[derive(Debug, Clone, Serialize)]
pub struct ConflictFile {
    pub path: String,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,  // populated only with --deep, for text files
}

#[derive(Debug, Clone, Serialize)]
pub struct ConflictEdge {
    pub mod_a: String,
    pub mod_b: String,
    pub files: Vec<ConflictFile>,          // sorted by path
    pub max_severity: Severity,
    pub severity_counts: BTreeMap<Severity, usize>,
    pub count: usize,                      // == files.len()
}

#[derive(Debug, Clone, Serialize)]
pub struct Redundancy {                    // same path AND same hash in two mods
    pub mod_a: String,
    pub mod_b: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConflictReport {
    pub mods: Vec<ModManifest>,
    pub conflicts: Vec<ConflictEdge>,      // sorted: (mod_a, mod_b) ascending
    pub redundancies: Vec<Redundancy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_order: Option<Vec<String>>,
}
```

Internally `build_graph` uses `petgraph::graph::UnGraph<String, ConflictEdge>` (nodes =
mod names, edges = conflicts); the petgraph structure is an implementation detail used for
graph construction/export, while `ConflictReport` is the serializable result.

---

## 5. CLI Contract

```
verdikt check <PATHS>... [OPTIONS]
```

Implemented with clap derive: `Cli { #[command(subcommand)] command: Command }`,
`Command::Check(CheckArgs)`.

| Flag | Type / values | Default | Meaning |
|---|---|---|---|
| `<PATHS>...` | 1+ paths | required | Mod archives and/or directories (see §6.0) |
| `--format <FMT>` | `text` \| `json` | `text` | Report format written to stdout |
| `--output <GRAPH>` | `dot` \| `mermaid` | unset | Emit graph export to stdout *instead of* a report. `conflicts_with = "format"` |
| `--severity <LVL>` | `low` \| `medium` \| `high` \| `critical` | `low` | Only conflicts whose `max_severity >= LVL` are reported and counted |
| `--deep` | flag | off | Extract conflicting text files and embed line diffs (§6.6) |
| `--suggest-order` | flag | off | Include suggested load order (§6.5) |

**Exit codes (set explicitly via `std::process::exit` / returning from `main`):**

| Code | Condition |
|---|---|
| `0` | Ran successfully, zero conflicts at/above the `--severity` threshold |
| `1` | Ran successfully, one or more conflicts at/above the threshold |
| `2` | Usage or fatal error: <2 resolvable mods, unreadable path, unknown format, etc. (clap's own usage errors also exit 2) |

**Streams:** the report/JSON/graph export goes to **stdout** only. All warnings
(corrupt archive skipped, redundancies in text mode are part of the report on stdout,
but processing warnings) and error messages go to **stderr**.

**Partial failure:** if an individual mod path fails to ingest (corrupt archive,
unsupported format), print `warning: skipping <path>: <reason>` to stderr and continue.
If fewer than 2 mods remain after skipping, print an error and exit 2. Never silently skip.

**Color:** severity coloring in the text report — Critical = red, High = yellow,
Medium = cyan, Low = green. Disable all styling when stdout is not a terminal.

---

## 6. Algorithms (normative — two implementations of this section must behave identically)

### 6.0 Mod-set resolution (`resolve_mod_paths`)

- If **exactly one** path argument is given **and** it is a directory, treat it as a
  *mods folder*: each top-level entry that is (a) a subdirectory, or (b) a file with
  extension `zip`, `pak`, or `7z` (case-insensitive) becomes one mod. Entries are taken
  in ascending filename order. Other top-level files are ignored.
- Otherwise, **each argument is exactly one mod** (archive file or unpacked directory).
- After resolution there must be ≥ 2 mods, else exit 2 with
  `error: need at least two mods to compare`.

### 6.1 Path normalization

Applied to every file path read from an archive or directory walk, in this order:

1. Replace every `\` with `/`.
2. Strip a leading `./` and any leading `/`.
3. Lowercase the entire string (ASCII + Unicode default lowercase).
4. Skip entries that are directories or whose normalized path is empty.

For **directory mods**, paths are made relative to the mod root before normalization
(ingesting `mods/ModA/` stores `textures/rock.dds`, never `mods/moda/textures/rock.dds`).
Hidden files (components starting with `.`) are included; symlinks are not followed.

### 6.2 Mod naming

`name` = file stem of the archive (`SkyUI_5.2.zip` → `SkyUI_5.2`) or the directory's
final component. If two resolved mods produce the same name, append ` (2)`, ` (3)`, …
in resolution order to keep names unique.

### 6.3 Format detection (`detect_format`)

- Path is a directory → `Directory`.
- Otherwise read the first 6 bytes:
  - `50 4B 03 04` or `50 4B 05 06` (empty zip) → `Zip` (covers `.pak` files that are zips).
  - `37 7A BC AF 27 1C` → `SevenZ`.
  - Anything else → `VerdiktError::UnknownFormat(path)` (the mod is skipped per §5
    partial-failure rules).

Detection is by magic bytes only; the file extension is never trusted for dispatch.

### 6.4 Conflict detection (`build_graph`)

For every unordered pair of mods `(A, B)` with `A.name < B.name`:

- Intersect their file sets by normalized path.
- Same path, **different** hash → conflict file (goes into the pair's `ConflictEdge`).
- Same path, **same** hash → `Redundancy` (warning; not a conflict; never affects exit code).
- A pair with ≥ 1 conflict file gets one `ConflictEdge`; `max_severity` = max over its
  files; `severity_counts` counts files per severity.

The `--severity` filter is applied **after** building: edges with
`max_severity < threshold` are dropped from the report and from the exit-code decision.

### 6.5 Load-order suggestion (`suggest_order`)

Deterministic heuristic over the *unfiltered* conflict set:

1. For each conflicting pair `(A, B)`: if `files(A) ⊂ files(B)` by normalized path
   (proper subset), add directed edge `A → B` (B is a patch over A; B loads **after** A).
   Symmetrically for `files(B) ⊂ files(A)`.
2. Topologically sort all mods: repeatedly emit the node with in-degree 0 that is
   alphabetically smallest; remove it; repeat (Kahn's algorithm with alphabetical
   tie-breaking → fully deterministic).
3. If a cycle remains, emit remaining nodes alphabetically and print
   `warning: load-order cycle detected; remaining mods ordered alphabetically` to stderr.

Mods with no subset relationship keep pure alphabetical relative order. The result is a
list of all mod names, first-to-load first.

### 6.6 Deep diff (`--deep`)

For each conflict file whose extension is one of `ini cfg json xml toml yaml yml`:

1. Re-open both source mods via `read_file` and extract that entry.
2. Skip (leave `diff: None`) if either side exceeds **1 MiB** or is not valid UTF-8
   (lossy conversion is not used); print a note to stderr.
3. Produce a unified diff with `similar::TextDiff::from_lines(...).unified_diff()`,
   3 lines of context, headers `a/<path>` and `b/<path>`.
4. Truncate diffs longer than **200 lines** to the first 200 plus a final line
   `... diff truncated ...`.

Non-text conflict files always have `diff: None`.

---

## 7. Severity Rules (normative table)

`severity_for_path` matches on the final extension, lowercased (path is already
normalized). Files with no extension fall to *Unknown*.

| File Type | Extensions | Severity | Reason |
|---|---|---|---|
| Game logic | `.lua` `.py` `.dll` `.so` `.esm` `.esp` `.esl` | Critical | Runtime behavior |
| Config | `.ini` `.cfg` `.json` `.xml` `.toml` `.yaml` `.yml` | High | Settings conflict |
| Shader | `.hlsl` `.glsl` `.fx` | High | Rendering |
| Mesh | `.nif` `.fbx` `.obj` `.mesh` | Medium | Visual geometry |
| Texture | `.dds` `.png` `.jpg` `.tga` `.bmp` | Low | Visual only |
| Audio | `.wav` `.ogg` `.mp3` `.xwm` | Low | Audio only |
| Unknown | anything else | Medium | Safe default |

---

## 8. Output Formats

### 8.1 Text report (default, stdout)

```
Verdikt — 3 mods analyzed

CONFLICTS (2 pairs)

  ModA ↔ ModB   4 files   max severity: CRITICAL
    scripts/init.lua                 CRITICAL
    config/settings.ini              HIGH
    textures/rock.dds                LOW
    textures/tree.dds                LOW

  ModA ↔ ModC   1 file    max severity: HIGH
    config/settings.ini              HIGH

REDUNDANT (identical copies, not conflicts)
  ModB ↔ ModC   textures/shared.dds

Suggested load order: ModA → ModC → ModB        (only with --suggest-order)

2 conflicting pairs, 5 conflicting files.
```

Severity labels are colored per §5. With `--deep`, each text conflict's unified diff is
printed indented under its file line. Exact spacing/wording may vary slightly; the
*structure* (summary line, per-pair blocks, per-file severity lines, redundancy section,
final count line) must not.

### 8.2 JSON (`--format json`)

`serde_json::to_writer_pretty(stdout, &report)`. Shape (hashes hex-encoded):

```json
{
  "mods": [
    { "name": "ModA", "source_path": "mods/ModA.zip", "format": "zip",
      "files": [ { "path": "scripts/init.lua", "size": 1024, "hash": "9f86d0..." } ] }
  ],
  "conflicts": [
    { "mod_a": "ModA", "mod_b": "ModB",
      "files": [ { "path": "scripts/init.lua", "severity": "critical" } ],
      "max_severity": "critical",
      "severity_counts": { "critical": 1 },
      "count": 1 }
  ],
  "redundancies": [ { "mod_a": "ModB", "mod_b": "ModC", "path": "textures/shared.dds" } ],
  "suggested_order": ["ModA", "ModC", "ModB"]
}
```

### 8.3 Graphviz (`--output dot`)

```dot
graph verdikt {
  node [shape=box];
  "ModA" -- "ModB" [label="4 files / critical", color="red"];
  "ModA" -- "ModC" [label="1 file / high", color="orange"];
}
```

Edge colors: critical=`red`, high=`orange`, medium=`blue`, low=`green`. Quote all names;
escape embedded `"` as `\"`.

### 8.4 Mermaid (`--output mermaid`)

```mermaid
graph LR
  n0["ModA"]
  n1["ModB"]
  n2["ModC"]
  n0 ---|"4 files / critical"| n1
  n0 ---|"1 file / high"| n2
```

Node ids are `n<index>`; display names go in the bracket labels (avoids Mermaid id
character restrictions).

---

## 9. Error Handling

`error.rs` defines:

```rust
#[derive(Debug, thiserror::Error)]
pub enum VerdiktError {
    #[error("unknown or unsupported archive format: {0}")]
    UnknownFormat(PathBuf),
    #[error("failed to read {path}: {source}")]
    Io { path: PathBuf, #[source] source: std::io::Error },
    #[error("corrupt archive {path}: {reason}")]
    CorruptArchive { path: PathBuf, reason: String },
    #[error("{0}")]
    Usage(String),
}
```

`main` uses `anyhow::Result` at the top level, maps `Usage`/fatal errors to exit 2, and
prints them as `error: <message>` on stderr. Per-mod ingestion errors are downgraded to
warnings per §5.

---

## 10. Testing Strategy — no binary fixtures

**The repo must contain zero committed binary archives.** All test inputs are generated
at test time by `tests/common/mod.rs`:

```rust
// Creates a zip at `dir.join(name)` containing the given (path, bytes) entries.
pub fn make_zip(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf;   // zip crate writer
// Same, as a .7z archive.
pub fn make_7z(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf;    // sevenz_rust2 writer
// Same, as an unpacked directory tree.
pub fn make_dir(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf;
```

All three are built inside a `tempfile::TempDir` owned by the test. CLI tests invoke the
binary via `std::process::Command::new(env!("CARGO_BIN_EXE_verdikt"))` (no extra dev-deps
needed).

**Required test cases (minimum):**

1. *Ingestion:* zip, 7z, and directory mods each produce sorted, normalized manifests
   with correct sizes and SHA-256 hashes (compare against `sha2` computed inline).
2. *Normalization:* entry `Textures\Rock.DDS` ingests as `textures/rock.dds`.
3. *Format detection:* a `.pak` file with zip magic ingests as zip; a renamed text file
   is rejected as `UnknownFormat`.
4. *Conflict vs redundancy:* same path + different content → conflict; same path + same
   content → redundancy and **not** a conflict.
5. *Scoring:* one representative extension per severity row of §7, plus the unknown
   fallback.
6. *Severity filter:* a low-only conflict pair with `--severity high` → exit 0, no edges.
7. *Exit codes:* no overlap → 0; conflict → 1; single mod argument → 2.
8. *Mods-folder mode:* one directory containing two zips resolves to two mods.
9. *Partial failure:* one corrupt zip among three mods → warning on stderr, analysis of
   the remaining two still succeeds.
10. *Load order:* B ⊃ A by files → suggested order places A before B; three unrelated
    mods come out alphabetically.
11. *Deep diff:* two zips with differing `settings.ini` + `--deep` → report contains a
    unified diff mentioning the changed line.
12. *Exports:* `--output dot` contains both node names and a `--` edge; `--output mermaid`
    starts with `graph LR`; `--format json` parses as JSON with expected `conflicts` length.

---

## 11. Acceptance Criteria (definition of done)

All of the following must pass from a clean checkout:

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

And these manual invocations must behave as stated:

```bash
# Two generated conflicting zips → exit 1, colored report listing the conflicting file
verdikt check a.zip b.zip

# Same, machine readable → exit 1, valid JSON on stdout
verdikt check a.zip b.zip --format json

# Disjoint mods → exit 0, "0 conflicting pairs"
verdikt check a.zip c.zip
```

---

## 12. Future Work (do NOT implement in the one-shot)

- `.ba2` (Fallout 4 / Starfield) and `.bsa` (Skyrim) parsers — require real game
  archives for verification.
- Auto-generated merge patches for non-overlapping `.ini` conflicts.
- `verdikt tui` interactive browser (ratatui).
- Web UI, community conflict-fingerprint registry, plugin system.
- CI matrix (Linux/macOS/Windows) and distribution via cargo install/Homebrew.

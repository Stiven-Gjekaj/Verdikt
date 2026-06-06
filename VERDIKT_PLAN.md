# Verdikt — Project Plan

> A game-agnostic mod conflict analysis engine built in Rust.
> Tagline: *"Know before you load."*

---

## Overview

Verdikt ingests mod archives in common formats, builds a file manifest per mod, constructs a conflict graph, scores conflict severity, and reports results via CLI. It requires no game-specific rules or databases — conflicts are derived purely from file structure.

---

## Architecture

```
verdikt/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── VERDIKT_PLAN.md
├── src/
│   ├── main.rs                  # CLI entry point
│   ├── cli.rs                   # Argument parsing (clap)
│   ├── error.rs                 # Unified error types
│   ├── ingestion/
│   │   ├── mod.rs               # Format dispatcher
│   │   ├── zip.rs               # .zip / .pak (zip-based) parser
│   │   ├── ba2.rs               # Bethesda Archive 2 parser
│   │   ├── bsa.rs               # Bethesda Softworks Archive parser
│   │   └── sevenz.rs            # .7z parser (sevenz-rust)
│   ├── manifest/
│   │   ├── mod.rs               # Manifest builder
│   │   └── types.rs             # ModManifest, FileEntry structs
│   ├── graph/
│   │   ├── mod.rs               # Conflict graph engine (petgraph)
│   │   └── types.rs             # ConflictEdge, ConflictNode structs
│   ├── scoring/
│   │   ├── mod.rs               # Severity heuristics
│   │   └── rules.rs             # File extension → severity rules
│   ├── diffing/
│   │   ├── mod.rs               # Diff dispatcher
│   │   ├── text.rs              # Semantic diff for ini/json/xml
│   │   └── binary.rs            # Binary conflict metadata
│   └── output/
│       ├── mod.rs               # Output dispatcher
│       ├── cli_report.rs        # Terminal report renderer
│       ├── json.rs              # JSON output serializer
│       └── dot.rs               # Graphviz .dot export
├── tests/
│   ├── fixtures/                # Sample mod archives for testing
│   ├── ingestion_tests.rs
│   ├── manifest_tests.rs
│   ├── graph_tests.rs
│   └── scoring_tests.rs
└── docs/
    ├── format_support.md
    └── severity_rules.md
```

---

## Dependencies

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }
zip = "2"
sevenz-rust = "0.6"
petgraph = "0.6"
ratatui = { version = "0.26", optional = true }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
similar = "2"
sha2 = "0.10"
walkdir = "2"
thiserror = "1"
anyhow = "1"
```

---

## Phases

### Phase 1 — Core Engine (v1) ✅ Target: Week 1–2

**Goal:** Working CLI that detects conflicts between mods.

#### Tasks

- [ ] `cargo new verdikt --bin` — initialize workspace
- [ ] Set up `clap` CLI with `check` subcommand
  - `verdikt check <mod1> <mod2> [mod3...]`
  - Flags: `--format json`, `--output dot`, `--severity <low|medium|critical>`
- [ ] **Ingestion layer**
  - [ ] `.zip` / `.pak` (zip-based) support via `zip` crate
  - [ ] Generic directory ingestion (unpacked mods)
  - [ ] Detect format automatically by file header magic bytes
- [ ] **Manifest builder**
  - [ ] Walk each archive, collect all file paths + sizes + SHA-256 hashes
  - [ ] Output: `ModManifest { name, source_path, files: Vec<FileEntry> }`
- [ ] **Conflict graph**
  - [ ] Use `petgraph::Graph` — nodes = mods, edges = shared file paths
  - [ ] Edge weight = number of conflicting files between two mods
  - [ ] Detect: same path, different hash = conflict
  - [ ] Detect: same path, same hash = redundant (warn, not conflict)
- [ ] **Severity scoring**
  - [ ] Extension-based rules:
    - `.lua`, `.py`, `.dll`, `.so`, `.esm`, `.esp`, `.esl` → Critical (game logic)
    - `.ini`, `.cfg`, `.json`, `.xml`, `.toml`, `.yaml` → High (config)
    - `.hlsl`, `.glsl`, `.fx` → High (shader)
    - `.nif`, `.fbx`, `.obj`, `.mesh` → Medium (geometry)
    - `.dds`, `.png`, `.jpg`, `.tga`, `.bmp` → Low (texture)
    - `.wav`, `.ogg`, `.mp3`, `.xwm` → Low (audio)
    - Unknown → Medium
- [ ] **CLI report output**
  - [ ] Summary table: mod pairs with conflict count + max severity
  - [ ] Per-conflict detail: file path, severity, which mods clash
  - [ ] Color coding: red = critical, yellow = high, green = low
- [ ] **JSON output**
  - [ ] `--format json` flag serializes full conflict graph
- [ ] Integration tests with fixture archives

---

### Phase 2 — Intelligence Layer (v2) 🎯 Target: Week 3–5

**Goal:** Make Verdikt smarter than a file-list comparator.

#### Tasks

- [ ] **Additional format support**
  - [ ] `.ba2` (Fallout 4 / Starfield) parser
  - [ ] `.bsa` (Skyrim / older Bethesda) parser
  - [ ] `.7z` via `sevenz-rust`
- [ ] **Dependency inference**
  - [ ] Analyze conflict patterns to suggest likely intended load order
  - [ ] If mod B patches a superset of mod A's files → B probably depends on A
  - [ ] Output: suggested load order alongside conflict report
- [ ] **Text-level diffing**
  - [ ] For `.ini`, `.json`, `.xml` conflicts: show which keys/sections differ
  - [ ] Use `similar` crate for line-level diff
  - [ ] Flag: `--deep` to enable (slower, more useful)
- [ ] **Patch suggestion (simple cases)**
  - [ ] For `.ini` conflicts with non-overlapping keys: auto-generate merged file
  - [ ] Output merged file to `./verdikt-patches/` directory
- [ ] **Graphviz export**
  - [ ] `--output dot` exports `.dot` file of the conflict graph
  - [ ] Nodes labeled with mod name, edges labeled with severity + count
  - [ ] Users can render with `dot -Tsvg graph.dot -o graph.svg`
- [ ] **Mermaid export**
  - [ ] `--output mermaid` for embedding in READMEs / docs
- [ ] **TUI mode** (optional, stretch)
  - [ ] `verdikt tui` — interactive conflict browser using `ratatui`
  - [ ] Navigate mods, expand conflicts, view per-file details

---

### Phase 3 — Polish & Community (v3) 🚀 Target: Open-ended

**Goal:** Make it shareable and adopted.

#### Tasks

- [ ] Web UI — drag and drop mod archives, interactive graph visualization
- [ ] Community conflict registry — submit/pull known conflict fingerprints
- [ ] Plugin system — game-specific parsers as optional features
- [ ] Homebrew/cargo install distribution
- [ ] GitHub Actions CI — test on Linux, macOS, Windows

---

## CLI Interface Reference

```bash
# Check two mods for conflicts
verdikt check mod_a.zip mod_b.zip

# Check multiple mods
verdikt check mods/

# JSON output
verdikt check mod_a.zip mod_b.zip --format json

# Deep text diffing for config conflicts
verdikt check mod_a.zip mod_b.zip --deep

# Only show critical conflicts
verdikt check mods/ --severity critical

# Export conflict graph
verdikt check mods/ --output dot > graph.dot

# Suggest load order
verdikt check mods/ --suggest-order
```

---

## Data Structures

```rust
// manifest/types.rs
pub struct FileEntry {
    pub path: String,          // Normalized path inside archive
    pub size: u64,
    pub hash: [u8; 32],        // SHA-256
}

pub struct ModManifest {
    pub name: String,                    // derived from archive filename
    pub display_name: Option<String>,    // from internal metadata if present
    pub version: Option<String>,
    pub source_path: PathBuf,
    pub format: ArchiveFormat,
    pub files: Vec<FileEntry>,
}

// graph/types.rs
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

pub struct ConflictEdge {
    pub files: Vec<String>,                        // Conflicting file paths
    pub max_severity: Severity,                    // Highest severity across all files
    pub severity_counts: HashMap<Severity, usize>, // Distribution by severity level
    pub count: usize,
}

// output
pub struct ConflictReport {
    pub mods: Vec<ModManifest>,
    pub conflicts: Vec<(String, String, ConflictEdge)>,
    pub suggested_order: Option<Vec<String>>,
}
```

---

## Severity Rules Reference

| File Type | Extensions | Severity | Reason |
|---|---|---|---|
| Game logic | `.lua` `.py` `.dll` `.so` `.esm` `.esp` `.esl` | Critical | Runtime behavior |
| Config | `.ini` `.cfg` `.json` `.xml` `.toml` `.yaml` | High | Settings conflict |
| Shader | `.hlsl` `.glsl` `.fx` | High | Rendering |
| Mesh | `.nif` `.fbx` `.obj` `.mesh` | Medium | Visual geometry |
| Texture | `.dds` `.png` `.jpg` `.tga` `.bmp` | Low | Visual only |
| Audio | `.wav` `.ogg` `.mp3` `.xwm` | Low | Audio only |
| Unknown | * | Medium | Safe default |

---

## Key Design Decisions

- **No game-specific knowledge required** — Verdikt infers everything from file structure
- **Graph-native** — conflicts are first-class graph edges, not just a flat list
- **Hash-based deduplication** — same file hash = redundant copy, not a conflict
- **Severity is additive** — a mod pair's severity = highest severity among all conflicting files
- **Normalized paths** — all paths lowercased + forward-slashed before comparison to avoid false positives on case-insensitive filesystems
- **Directory root stripping** — when ingesting a directory `mods/ModA/`, strip the root prefix so stored paths are relative to the mod root (e.g. `textures/rock.dds`, not `mods/ModA/textures/rock.dds`)
- **Partial failure handling** — if one archive is corrupt, emit a warning to stderr and continue processing the remaining mods; never silently skip

---

## Success Criteria

| Milestone | Definition of Done |
|---|---|
| v1 shipped | Detects conflicts between 2+ zip/pak mods, CLI report, JSON output |
| v2 shipped | BA2/BSA support, text diffing, dot export, load order suggestion |
| Community traction | 50+ GitHub stars, used in at least one modding community |

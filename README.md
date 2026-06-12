<p align="center">
  <img src="assets/logo.svg" alt="Verdikt logo" width="220">
</p>

<h1 align="center">Verdikt</h1>

<p align="center"><em>Know before you load.</em></p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.93%2B-orange?logo=rust" alt="Rust 1.93+"></a>
  <img src="https://img.shields.io/badge/edition-2024-blue" alt="Edition 2024">
  <img src="https://img.shields.io/badge/tests-24%20passing-brightgreen" alt="Tests">
  <img src="https://img.shields.io/badge/platform-linux%20%7C%20macos%20%7C%20windows-lightgrey" alt="Platforms">
</p>

---

Verdikt is a game-agnostic mod conflict analysis engine. It ingests mod archives, builds a file manifest per mod, constructs a conflict graph, scores conflict severity, and reports the results — all derived purely from file structure. No game-specific rules or databases are required.

## Contents

- [How It Works](#how-it-works)
- [Features](#features)
- [Installation](#installation)
- [Usage](#usage)
- [Output Formats](#output-formats)
- [Severity Model](#severity-model)
- [Exit Codes](#exit-codes)
- [Architecture](#architecture)
- [Testing](#testing)
- [Documentation](#documentation)
- [Roadmap](#roadmap)

## How It Works

```mermaid
flowchart LR
    A["Mod archives<br/>.zip / .pak / .7z / directories"] --> B["Ingestion<br/>magic-byte detection,<br/>path normalization"]
    B --> C["Manifest<br/>per-file SHA-256"]
    C --> D["Conflict graph<br/>pairwise intersection"]
    D --> E["Severity scoring<br/>extension heuristics"]
    E --> F["Report<br/>terminal / JSON / dot / mermaid"]
```

Two mods conflict when they ship the **same file path with different content** (compared by SHA-256). Identical copies of the same path are flagged separately as *redundant*, not as conflicts. All paths are normalized (lowercased, forward-slashed) before comparison, so case-insensitive filesystems and mixed path separators never produce false positives.

## Features

- **Format-agnostic ingestion** — `.zip`, zip-based `.pak`, `.7z`, and unpacked mod directories. Formats are detected by magic bytes, never by file extension. See [format support](docs/format_support.md).
- **Hash-based conflict detection** — same path with a differing SHA-256 is a conflict; an identical hash is reported as a redundant copy.
- **Severity scoring** — every conflict is ranked Low / Medium / High / Critical from its file type. See [severity rules](docs/severity_rules.md).
- **Load-order suggestion** — when one mod's file set is a proper superset of another's, Verdikt infers it is a patch and suggests loading it later.
- **Deep diffing** — line-level unified diffs for conflicting `ini`, `cfg`, `json`, `xml`, `toml`, and `yaml` files.
- **Multiple output formats** — colored terminal report, machine-readable JSON, Graphviz `dot`, and Mermaid.
- **Resilient by default** — a corrupt archive is skipped with a warning while the remaining mods are still analyzed.

## Installation

Requires [Rust](https://www.rust-lang.org/tools/install) 1.93 or newer.

```bash
git clone https://github.com/Stiven-Gjekaj/Verdikt.git
cd Verdikt
cargo build --release
# binary at target/release/verdikt
```

## Usage

```bash
# Check two mods for conflicts
verdikt check mod_a.zip mod_b.zip

# Check a whole folder of mods (each archive/subdirectory is one mod)
verdikt check mods/

# Machine-readable output
verdikt check mod_a.zip mod_b.zip --format json

# Line-level diffs for conflicting config files
verdikt check mod_a.zip mod_b.zip --deep

# Only report conflicts at or above a severity threshold
verdikt check mods/ --severity critical

# Suggest a load order
verdikt check mods/ --suggest-order

# Export the conflict graph
verdikt check mods/ --output dot > graph.dot
verdikt check mods/ --output mermaid
```

A typical terminal report:

```text
Verdikt — 3 mods analyzed

CONFLICTS (2 pairs)

  ModA ↔ ModB   3 files   max severity: CRITICAL
    config/settings.ini                      HIGH
    scripts/init.lua                         CRITICAL
    textures/rock.dds                        LOW

REDUNDANT (identical copies, not conflicts)
  ModA ↔ ModB   textures/shared.dds

Suggested load order: ModC → ModA → ModB

2 conflicting pairs, 4 conflicting files.
```

## Output Formats

| Flag | Output |
|---|---|
| *(default)* | Colored, human-readable terminal report |
| `--format json` | Full report as pretty-printed JSON: manifests with hex-encoded hashes, conflict edges, redundancies, suggested order |
| `--output dot` | Graphviz document — render with `dot -Tsvg graph.dot -o graph.svg` |
| `--output mermaid` | Mermaid graph for embedding in documentation |

The Mermaid export is valid Mermaid as emitted. For example, `verdikt check ModA.zip ModB.zip ModC.zip --output mermaid` renders as:

```mermaid
graph LR
  n0["ModA"]
  n1["ModB"]
  n2["ModC"]
  n0 ---|"3 files / critical"| n1
  n0 ---|"1 file / high"| n2
```

## Severity Model

Severity is derived from the conflicting file's extension. A mod pair's overall severity is the highest severity among its conflicting files.

| File type | Extensions | Severity |
|---|---|---|
| Game logic | `lua` `py` `dll` `so` `esm` `esp` `esl` | Critical |
| Config | `ini` `cfg` `json` `xml` `toml` `yaml` `yml` | High |
| Shader | `hlsl` `glsl` `fx` | High |
| Mesh | `nif` `fbx` `obj` `mesh` | Medium |
| Texture | `dds` `png` `jpg` `tga` `bmp` | Low |
| Audio | `wav` `ogg` `mp3` `xwm` | Low |
| Unknown | anything else | Medium |

## Exit Codes

| Code | Meaning |
|---|---|
| `0` | No conflicts at or above the selected severity threshold |
| `1` | One or more conflicts found |
| `2` | Usage or fatal error (fewer than two readable mods, unknown format, I/O failure) |

Reports go to stdout; warnings and errors go to stderr, which makes Verdikt straightforward to script against.

## Architecture

```mermaid
flowchart TD
    CLI["cli<br/>argument parsing"] --> ING["ingestion<br/>zip / sevenz / directory"]
    ING --> MAN["manifest<br/>ModManifest, FileEntry"]
    MAN --> GRAPH["graph<br/>conflict edges, load order"]
    GRAPH --> SCORE["scoring<br/>extension to severity"]
    GRAPH --> DIFF["diffing<br/>unified text diffs"]
    GRAPH --> OUT["output"]
    OUT --> O1["cli_report"]
    OUT --> O2["json"]
    OUT --> O3["dot"]
    OUT --> O4["mermaid"]
```

| Module | Responsibility |
|---|---|
| [`src/cli.rs`](src/cli.rs) | Clap-based argument parsing and flag semantics |
| [`src/ingestion/`](src/ingestion/) | Format detection, archive readers, path normalization, mod-set resolution |
| [`src/manifest/`](src/manifest/) | `ModManifest` and `FileEntry` data structures |
| [`src/graph/`](src/graph/) | Pairwise conflict detection, redundancy tracking, load-order inference |
| [`src/scoring/`](src/scoring/) | Extension-based severity rules |
| [`src/diffing/`](src/diffing/) | Deep text diffs for config conflicts |
| [`src/output/`](src/output/) | Terminal, JSON, Graphviz, and Mermaid renderers |

## Testing

The test suite is fully fixture-free: every archive used in tests is generated programmatically at runtime, so the repository contains no binary test assets.

```bash
cargo test                                  # 24 integration tests
cargo clippy --all-targets -- -D warnings   # lint
cargo fmt --check                           # formatting
```

## Documentation

- [Format support](docs/format_support.md) — supported formats, magic bytes, and mod-set resolution rules
- [Severity rules](docs/severity_rules.md) — the full scoring table and filtering semantics
- [Implementation specification](VERDIKT_PLAN.md) — the complete engineering spec this project was built from

## Roadmap

- Bethesda archive support (`.ba2`, `.bsa`)
- Auto-generated merge patches for non-overlapping `ini` conflicts
- Interactive TUI conflict browser
- Community conflict-fingerprint registry
- Prebuilt binaries and `cargo install` distribution

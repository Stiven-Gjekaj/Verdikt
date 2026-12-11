# Verdikt reboot: design

## Intent

Verdikt finds the file conflicts between game mods before the player loads
them. It reads mod archives and folders, compares the files, and tells the
user which mods overwrite which files, how dangerous each overwrite is, and
which mod wins.

The reboot makes Verdikt a finished product. People install it and use it.
It also shows the work of the author in a portfolio.

## Goals

- A command line tool that is correct, fast, and easy to read.
- Support for the archive formats that modders use: zip, 7z, BSA, BA2, and
  unpacked folders.
- A web page that runs the same engine in the browser. The files do not
  leave the computer of the user.
- A terminal UI to browse the conflicts.
- A registry of known conflicts. The registry lives in this repository.
  People add entries with a pull request.
- Binaries for Linux, macOS, and Windows on each release.

## Non-goals

- Verdikt does not change, move, or delete mod files. It only reads them.
  The one exception is the INI patch output, which goes to a new folder.
- Verdikt is not a mod manager. It does not install mods.
- Verdikt does not read records inside Bethesda plugins (the work of xEdit).
  It reads only the plugin header to find the masters.

## Anti-goals

- A false conflict on every pair of mods. Files such as `readme.txt` and
  `fomod/` must not count.
- A server that someone must pay for. The registry and the web page are
  static files.
- A registry entry that is not real. The registry ships empty with a
  documented format. It does not contain invented entries.

## Approaches

1. **Keep one crate, fix the faults, add features.** This is the fastest way.
   But the browser build must not pull in the terminal and file system
   code, and one crate makes that difficult.
2. **A workspace with a core crate and thin front ends (selected).** The
   `verdikt-core` crate holds the engine and reads from bytes or from a
   file. The `verdikt` crate is the command line tool and the TUI. The
   `verdikt-web` crate wraps the core for WebAssembly. Each front end only
   pulls what it needs.
3. **Start again in another language.** The old Rust code is a good base,
   and Rust compiles to WebAssembly. There is no reason to change.

## Workspace

    crates/verdikt-core   engine: ingest, graph, scoring, diff, patch,
                          order, registry match, game profiles
    crates/verdikt        binary: CLI, TUI, registry commands
    crates/verdikt-web    WebAssembly bindings
    web/                  static web page (HTML, CSS, JavaScript)
    registry/             known-conflict entries (TOML) and the built JSON
    docs/                 user documentation

## Engine

### Ingestion

- Detect the format from the magic bytes: zip (`PK\x03\x04`, `PK\x05\x06`),
  7z, BSA (`BSA\0`), BA2 (`BTDX`). A folder is a folder.
- Each reader works on `Read + Seek`, so the CLI reads files and the web page
  reads bytes in memory.
- BSA versions 103, 104, and 105. BA2 versions 1, 2, 3, 7, and 8, with GNRL
  and DX10 types. The reader decompresses the data (zlib, LZ4) before the
  hash, so two copies of the same file with a different compression agree.
- The engine opens a BSA or BA2 inside a mod, and its files go into the manifest
  with the name of the container. A loose file and an archived file at the
  same path are a conflict.
- Path normalization: backslash to slash, remove `.` and empty parts, make
  lowercase. The engine rejects a path with `..` and gives a warning.
- Two entries in one mod that become the same path (for example a change of
  letter case) give a warning. The engine keeps the last entry, as an extract on a
  file system that ignores case does.
- A mod name is unique. The engine adds ` (2)`, ` (3)` until the name is
  free. The old code made duplicate names here.

### Ignore rules

- Default ignore list: `readme*`, `changelog*`, `license*`, `credits*`,
  `*.md`, `fomod/**`, `meta.ini`, `__macosx/**`, `.ds_store`, `thumbs.db`,
  `desktop.ini`.
- `--ignore <glob>` adds a rule. `--no-default-ignores` removes the default
  list.

### Conflicts

- The load order is the order of the arguments. A later mod wins.
- For each path that two or more mods have, the engine records the mods,
  the hashes, and the winner.
- Same hash in all mods: redundant, not a conflict.
- The pair edges of the graph come from the per-path data.

### Severity

The rules of the old plan stay. A game profile can change them.

### Game profiles (the plugin system)

A profile is a set of rules: severity changes, ignore globs, and root
folders to remove. Built-in profiles are Cargo features:

- `generic` (always on).
- `bethesda`: removes a leading `data/`, opens BSA and BA2, and reads the
  masters from the header of `.esp`, `.esm`, and `.esl` files.

A user can give a TOML profile with `--profile <file>`.

### Load order suggestion

- Hard edges: a plugin master loads before the plugin that needs it.
- Soft edges: if the files of mod A are a subset of the files of mod B,
  A loads before B (B is probably a patch for A).
- A cycle breaks on the soft edges first. The rest is in name order.

### Deep diff

- `--deep` shows a diff for text files (ini, cfg, json, xml, toml, yaml).
- INI and JSON get a key diff: which keys are only in one mod and which
  keys have different values. Other text files get a line diff.
- The engine opens each mod one time. The engine reads all the files that it needs
  from that mod in one pass. The old code opened the archive again for each
  file.

### INI patches

- `--patch <dir>` writes a merged INI file when two or more mods change
  different keys of the same file.
- If two mods set the same key to different values, the winner of the load
  order gives the value, and the report says so.

## Front ends

### CLI

    verdikt check <mods...> [--format text|json] [--output dot|mermaid]
                            [--severity low|medium|high|critical]
                            [--deep] [--suggest-order] [--patch <dir>]
                            [--ignore <glob>]... [--no-default-ignores]
                            [--game generic|bethesda] [--profile <file>]
                            [--color auto|always|never]
    verdikt tui <mods...>
    verdikt registry fingerprint <mod>
    verdikt registry update

- Exit codes: 0 no conflict, 1 conflicts, 2 error.
- The text output uses ASCII only. It obeys `NO_COLOR`.
- The JSON output has a `schema` number.

### TUI

`ratatui` with three panes: the mod pairs, the files of the selected pair,
and the diff of the selected file.

### Registry

- `registry/entries/<id>.toml`: id, title, game, the mods (each identified
  by one or more files with a path and SHA-256), severity, note, and fix.
- CI checks each entry and builds `registry/registry.json`.
- The binary holds a copy from the time of the build. `verdikt registry
  update` downloads the newest copy from GitHub to the cache folder.
- `verdikt check` shows the registry notes for the mods that match.

### Web page

- The core compiles to WebAssembly with `wasm-bindgen`.
- The user drops archives on the page. The page shows a graph of the mods,
  a table of the conflicts, and the diffs.
- GitHub Pages hosts it. No server, no build tool other than `wasm-pack`.

## Release

- CI: format, clippy, and tests on Linux, macOS, and Windows, plus a
  WebAssembly build.
- A tag `v*` builds the binaries and attaches them to a GitHub release.
- A workflow deploys the web page to GitHub Pages.
- Packages for crates.io, Homebrew, and Scoop are ready, but they go out
  only when the owner agrees.

## Calls made by the builder

The owner said to make the best choices. These are the choices:

- The workspace layout (approach 2).
- Profiles are Cargo features and TOML files, not plugins that load at run
  time. Run time plugins add risk and give little value here.
- The load order comes from the order of the arguments.
- The registry ships empty with a documented format, because entries must be
  real.
- The tests for BSA and BA2 build small archives in the test from the
  published format. No real game archives are in the repository.

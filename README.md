<div align="center">

![Verdikt](assets/banner.svg)

### Know before you load

_Find the files that your game mods overwrite, before you start the game._

![Rust](https://img.shields.io/badge/rust-66bb6a?style=for-the-badge&logo=rust&logoColor=0f1115)
![WebAssembly](https://img.shields.io/badge/webassembly-4fc3f7?style=for-the-badge&logo=webassembly&logoColor=0f1115)
![Windows](https://img.shields.io/badge/windows-81a4f0?style=for-the-badge&logo=windows&logoColor=0f1115)
![macOS](https://img.shields.io/badge/macos-f5b041?style=for-the-badge&logo=apple&logoColor=0f1115)
![Linux](https://img.shields.io/badge/linux-f28a3d?style=for-the-badge&logo=linux&logoColor=0f1115)
[![GPL-3.0 licence](https://img.shields.io/badge/gpl--3.0_licence-ef5350?style=for-the-badge&logoColor=0f1115)](LICENSE)
[![Release](https://img.shields.io/github/v/release/Stiven-Gjekaj/Verdikt?style=for-the-badge&label=release&labelColor=fde2e1&color=fde2e1)](https://github.com/Stiven-Gjekaj/Verdikt/releases/latest)
[![crates.io](https://img.shields.io/crates/v/verdikt?style=for-the-badge&label=crates.io&labelColor=fef3c7&color=fef3c7)](https://crates.io/crates/verdikt)
[![CI](https://img.shields.io/github/actions/workflow/status/Stiven-Gjekaj/Verdikt/ci.yml?branch=main&style=for-the-badge&label=ci&labelColor=e8f5e9&color=e8f5e9)](https://github.com/Stiven-Gjekaj/Verdikt/actions/workflows/ci.yml)

<p align="center">
  <a href="#overview"><b>Overview</b></a> |
  <a href="#what-it-does"><b>Features</b></a> |
  <a href="#install"><b>Install</b></a> |
  <a href="#use"><b>Use</b></a> |
  <a href="#how-it-decides"><b>How it decides</b></a> |
  <a href="#the-registry-of-known-problems"><b>Registry</b></a> |
  <a href="https://stiven-gjekaj.github.io/Verdikt/"><b>Try it in the browser</b></a>
</p>

</div>

---

> [!NOTE]
> **Version 1.0.0 is out.** Install it with Homebrew, Scoop, or Cargo, or
> download it from the
> [release page](https://github.com/Stiven-Gjekaj/Verdikt/releases/latest).
> CI runs each test on Windows, on macOS, and on Linux, on each change.
> The readers of BSA and BA2 archives pass their tests against archives that
> the tests build from the published formats. They wait for a test on real
> game archives. The registry of known problems is empty until people add
> problems that they found in real use.

---

## Overview

**Verdikt** reads mod archives and folders, compares every file, gives each
conflict a severity, and tells you which mod wins.

Verdikt needs no database of mods and no rules for one game. It reads the
files themselves. It works for Skyrim, Fallout, Starfield, Stardew Valley,
Minecraft resource packs, and other games that load loose files or zip
archives from mods.

**[Try it in your browser](https://stiven-gjekaj.github.io/Verdikt/).** The
page runs the same engine with WebAssembly. Your files do not leave your
computer.

## What it does

- **Reads the formats that modders use.** zip (and `.pak` files that use
  zip), 7z, BSA (Oblivion, Fallout 3, Fallout: New Vegas, Skyrim, Skyrim SE),
  BA2 (Fallout 4, Fallout 76, Starfield), and unpacked folders. It also opens
  a BSA or BA2 archive that is inside a mod.
- **Finds real conflicts only.** Two mods that ship the same file with the
  same content do not conflict. Files such as `readme.txt`, `fomod/`, and
  `meta.ini` do not count.
- **Scores each conflict.** A script or a plugin is critical. A settings file
  is high. A texture is low.
- **Tells you which mod wins.** The load order is the order that you give the
  mods in. In Bethesda games, a loose file wins over a file in an archive.
- **Shows the difference.** For INI and JSON files, it lists each key with
  its value in each mod. For other text files, it shows a line diff.
- **Merges INI files.** When two mods change different keys of one INI file,
  Verdikt writes a merged file that keeps the keys of both.
- **Suggests a load order** from the masters of Bethesda plugins and from the
  overlap of the files.
- **Knows about known problems.** A community registry in this repository
  lists problems between mods that people found in real use.
- **Gives you four ways to look:** a text report, a terminal UI, a web page,
  and JSON, Graphviz, or Mermaid output for other tools.

![The Verdikt web page with the demo mods](docs/images/web.jpg)

## Install

### Download a binary

Download the package for your system from the
[latest release](https://github.com/Stiven-Gjekaj/Verdikt/releases/latest).
There are packages for Linux, macOS, and Windows, on x64 and ARM. Unpack it
and put `verdikt` (or `verdikt.exe`) in a folder on your `PATH`.

### Homebrew (macOS and Linux)

```bash
brew trust stiven-gjekaj/tap
brew install stiven-gjekaj/tap/verdikt
```

### Scoop (Windows)

```bash
scoop bucket add stiven-gjekaj https://github.com/Stiven-Gjekaj/scoop-bucket
scoop install stiven-gjekaj/verdikt
```

### winget (Windows)

When Microsoft accepts the manifest in
[winget-pkgs](https://github.com/microsoft/winget-pkgs/pull/503860):

```bash
winget install Stiven-Gjekaj.Verdikt
```

### Cargo

You need Rust 1.88 or later.

```bash
cargo install verdikt
```

The engine is a library on crates.io too:
[`verdikt-core`](https://crates.io/crates/verdikt-core).

### Use the web page

Open <https://stiven-gjekaj.github.io/Verdikt/>. You do not need to install
anything.

## Use

Give two or more mods in load order. The last mod wins a conflict.

```bash
verdikt check SkyUI.7z "SkyUI Patch.zip" Data/MyMod
```

Give one folder to check all the mods in it. The mods load in name order, so
number them if the order is important.

```bash
verdikt check ~/mods
```

Try it on the demo mods in this repository:

```bash
verdikt check examples/demo-mods --deep --suggest-order
```

```text
Conflicts (4) (1 critical, 2 high, 1 low)
  CRITICAL  scripts/waterfx.pex
            2 Water Patch -> 4 UI Tweaks  (4 UI Tweaks wins)
  HIGH      interface/config.json
            3 HD Rocks -> 4 UI Tweaks  (4 UI Tweaks wins)
              hud.scale: 3 HD Rocks=1.0  4 UI Tweaks=0.8
              fonts[0]: 3 HD Rocks=(none)  4 UI Tweaks="Futura"
  HIGH      skse/plugins/betterwater.ini
            1 Better Water -> 2 Water Patch  (2 Water Patch wins)
              [Water] fReflection: 1 Better Water=0.8  2 Water Patch=0.6
              [Water] fWaveHeight: 1 Better Water=(none)  2 Water Patch=1.2
  LOW       textures/water/water01.dds
            1 Better Water -> 2 Water Patch -> 3 HD Rocks  (3 HD Rocks wins)
```

### Options of `check`

| Option | What it does |
|---|---|
| `-g, --game <NAME>` | Use a game profile: `generic` (the default) or `bethesda`. |
| `--profile <FILE>` | Use a game profile from a TOML file. See [profiles](docs/profiles.md). |
| `-s, --severity <LEVEL>` | Show only conflicts at or above `low`, `medium`, `high`, or `critical`. |
| `-d, --deep` | Show the difference between the copies of text files. |
| `--suggest-order` | Suggest a load order. |
| `--patch <DIR>` | Write merged INI files to `DIR`. Install `DIR` as a mod that loads last. |
| `--ignore <GLOB>` | Skip the files that match `GLOB`. Use it more than one time for more globs. |
| `--no-default-ignores` | Do not skip readme files, `fomod/`, and the other default files. |
| `--no-registry` | Do not check the registry of known problems. |
| `-f, --format <FORMAT>` | `text` (the default), `json`, `dot` (Graphviz), or `mermaid`. |
| `--color <WHEN>` | `auto` (the default), `always`, or `never`. Verdikt obeys `NO_COLOR`. |

The exit code is 0 when there are no conflicts, 1 when there are conflicts,
and 2 when an error stops the check. Thus you can use Verdikt in a script:

```bash
verdikt check mods/ --severity critical --format json > report.json || echo "Critical conflicts found"
```

### The terminal UI

```bash
verdikt tui ~/mods --game bethesda
```

Use `j` and `k` (or the arrow keys) to move, `Tab` to go to the details pane,
`1` to `4` to set the minimum severity, `/` to search, `i` to see the mods,
the suggested order, and the known problems, and `q` to quit.

### The conflict graph

```bash
verdikt check mods/ --format dot | dot -Tsvg -o conflicts.svg
verdikt check mods/ --format mermaid > conflicts.mmd
```

## How it decides

1. **Read.** Verdikt reads each mod and makes a list of its files with a
   SHA-256 hash of the content. It decompresses BSA and BA2 data before the
   hash, so two copies of the same file agree when they are compressed in a
   different way.
2. **Normalize the paths.** It changes `\` to `/`, makes the path lowercase,
   and removes `.` parts, because games on Windows ignore the letter case. It
   skips a path that goes out of the mod with `..`, and it tells you when two
   files of one mod differ only in letter case.
3. **Compare.** A path that two or more mods have with different content is
   a conflict. A path that they have with the same content is an identical
   copy.
4. **Score.** The extension gives the severity. See
   [severity rules](docs/severity.md).
5. **Choose the winner.** The mod that loads last wins. With the `bethesda`
   profile, a loose file wins over a file in a BSA or BA2 archive.

## The registry of known problems

Some problems do not show as a file conflict. For example, two mods can
change the same game system in two different files. The
[registry](registry/README.md) lists such problems. Each entry names the
mods by the SHA-256 hash of their files, so a renamed archive still matches.

`verdikt check` uses the copy of the registry that came with your version.
To get the newest entries:

```bash
verdikt registry update
```

To add a problem that you found, see [the registry guide](registry/README.md).

## Build from source

```bash
git clone https://github.com/Stiven-Gjekaj/Verdikt
cd Verdikt
cargo test --workspace
cargo build --release
```

To build the web page, install wasm-pack (`cargo install wasm-pack`) and
run:

```bash
wasm-pack build crates/verdikt-web --target web --release --out-dir ../../web/pkg --no-typescript
```

Then serve the `web` folder with any static file server.

## Project layout

| Path | What it holds |
|---|---|
| `crates/verdikt-core` | The engine: readers, conflict analysis, diffs, merges, load order, registry, profiles. |
| `crates/verdikt` | The `verdikt` command line tool and the terminal UI. |
| `crates/verdikt-web` | The WebAssembly bindings for the web page. |
| `web` | The web page. |
| `registry` | The entries of the registry of known problems. |
| `examples/demo-mods` | Four small mods to try Verdikt on. |
| `scripts` | The scripts that draw the logo and the banner, and that write the Homebrew, Scoop, and winget manifests of a release. |
| `assets` | The logo and the banner. `scripts/make-banner.py` writes them. |
| `docs` | The documentation. |

The [design document](docs/superpowers/specs/2026-12-11-verdikt-reboot-design.md)
tells why the project has this shape.

## License

Verdikt is free software under the
[GNU General Public License, version 3 or later](LICENSE).

# Changelog

Each section lists the changes of one release.

## 1.0.0

The first release of the reboot. The engine, the command line tool, the
terminal UI, and the web page are new. Nothing of the old code stays, but
the old plan is complete.

### Read

- zip, 7z, BSA (versions 103, 104, 105), BA2 (versions 1, 2, 3, 7, 8, with
  general files and textures), and folders.
- BSA and BA2 archives inside a mod.
- A default ignore list for readme files, `fomod/`, and other files that are
  not game data.
- Bethesda plugin headers, for the masters of each plugin.

### Compare

- Conflicts per path, with the winner by load order.
- Identical copies are not conflicts.
- Severity rules by extension, and game profiles (`generic`, `bethesda`, or
  a TOML file).
- A key diff for INI and JSON files, and a line diff for other text files.
- Merged INI files for conflicts where the mods change different keys.
- A suggested load order from plugin masters and file overlap.
- A registry of known problems, with commands to show, update, and add to it.

### Show

- A text report, JSON, Graphviz, and Mermaid output.
- A terminal UI.
- A web page that runs the engine in the browser.

### Fixed from the old version

- Two mods could get the same name, which made wrong pairs.
- `readme.txt` and `fomod/` files counted as conflicts.
- Two files of one mod that differed only in letter case became one file
  with no warning.
- The deep diff opened an archive again for each file.
- The Graphviz output did not escape backslashes.
- The output did not obey `NO_COLOR`.

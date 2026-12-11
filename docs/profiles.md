# Game profiles

A game profile holds the rules for one game. Verdikt has two built-in
profiles. You can also write a profile in TOML.

## Built-in profiles

### generic

The default. It uses only the file structure:

- The default severity rules.
- The default ignore list.
- A mod that loads later wins.
- BSA and BA2 archives inside a mod are opened.

### bethesda

For Oblivion, Fallout 3, Fallout: New Vegas, Skyrim, Fallout 4, and
Starfield. Use it with `--game bethesda`. The names `skyrim`, `fallout`,
`oblivion`, and `starfield` also select it.

- It removes a leading `Data/` folder from each path, so a mod packed with
  `Data/` and a mod packed without it agree.
- A loose file wins over a file in a BSA or BA2 archive, as it does in the
  game.
- It reads the masters from the header of each plugin (`.esp`, `.esm`,
  `.esl`) at the root of a mod. `--suggest-order` puts a master before each
  plugin that needs it.
- It makes behavior files (`.hkx`) high.

The `bethesda` profile is a Cargo feature of `verdikt-core`. It is on by
default.

## A profile in TOML

Give the file with `--profile`. All keys are optional.

```toml
# The name in the report.
name = "my-game"

# Start from a built-in profile: "generic" (the default) or "bethesda".
base = "generic"

# More globs to skip. A glob without a slash matches a file name in any
# folder.
ignore = ["*.psd", "source/**"]

# Folders to remove from the start of each path.
strip_prefixes = ["Content"]

# A loose file wins over a file in an archive.
loose_files_win = false

# Open BSA and BA2 archives inside the mods.
expand_archives = true

# Read the masters of Bethesda plugins.
read_plugins = false

# Change the severity of an extension: low, medium, high, or critical.
[severity]
pak = "critical"
ucas = "critical"
```

## The default ignore list

Verdikt skips these files, because they are not game data. Use
`--no-default-ignores` to keep them.

```text
readme*   changelog*   changes.txt   license*   licence*   credits*
*.md   fomod/**   meta.ini   __macosx/**   .ds_store   thumbs.db
desktop.ini   .git/**
```

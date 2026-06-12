# Format Support

Verdikt ingests mods in three forms. The format of an archive file is determined
solely by its **magic bytes** — the file extension is never trusted for dispatch,
so a zip-based `.pak` is handled correctly and a text file renamed to `.zip` is
rejected.

| Format    | Detected by             | Magic bytes (hex)        | Notes |
|-----------|-------------------------|--------------------------|-------|
| Zip       | first 4 bytes           | `50 4B 03 04` (local file) or `50 4B 05 06` (empty archive) | Covers `.zip` and zip-based `.pak` |
| 7-Zip     | first 6 bytes           | `37 7A BC AF 27 1C`      | Read via `sevenz-rust2` |
| Directory | path is a directory     | —                        | Unpacked mod; paths are stored relative to the mod root |

A path that matches none of the above is reported as an unknown format. When a
mod is supplied alongside others and fails to ingest, it is skipped with a
warning on stderr and analysis continues with the remaining mods.

## Mod-set resolution

- A **single directory** argument is treated as a *folder of mods*: each
  top-level subdirectory, and each top-level `.zip` / `.pak` / `.7z` file
  (case-insensitive), becomes one mod.
- Otherwise, **each argument is one mod** (an archive file or an unpacked
  directory).

At least two mods must resolve, or Verdikt exits with a usage error.

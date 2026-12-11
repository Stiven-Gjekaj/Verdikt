# The registry of known problems

Some problems between mods do not show as a file conflict. Two mods can
change the same game system in different files, or a mod can need a patch
that its page does not mention. This registry lists such problems, so
`verdikt check` can warn about them.

Each entry is one TOML file in [`entries/`](entries). The file name is the
id of the entry. CI checks each entry and builds
`crates/verdikt-core/data/registry.json`, which goes into each release.
`verdikt registry update` downloads the newest copy from this repository.

## Rules for an entry

- The problem is real. You saw it in a game, or a mod author describes it.
  Add a link to the description if there is one.
- The entry names each mod by one or more files with their SHA-256 hashes.
  Choose files that only that mod has, such as its plugin.
- The text is short and plain. Say what goes wrong and what the user can do.

## Add an entry

1. Get the pattern for each mod:

   ```bash
   verdikt registry fingerprint "Better Water.zip"
   ```

   ```toml
   [[mods]]
   name = "Better Water"

   [[mods.files]]
   path = "betterwater.esp"
   sha256 = "4f2a..."
   ```

2. Write `registry/entries/<id>.toml`. The id uses lowercase letters,
   digits, and hyphens.

   ```toml
   id = "better-water-needs-water-patch"
   title = "Better Water makes lakes black without Water Patch"
   game = "skyrim-se"
   severity = "high"
   note = "Better Water changes the water shader. Lakes look black at night."
   fix = "Install Water Patch and load it after Better Water."
   links = ["https://example.org/better-water/posts"]

   [[mods]]
   name = "Better Water"

   [[mods.files]]
   path = "betterwater.esp"
   sha256 = "4f2a..."
   ```

   The entry applies when the check has all the mods in the entry. An entry
   with one mod warns about that mod alone.

3. Build the registry file and check it:

   ```bash
   cargo run -p verdikt -- registry build
   cargo test --workspace
   ```

4. Open a pull request with the entry and the new `registry.json`.

## Fields

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | The unique id. It is also the file name. |
| `title` | yes | One line. |
| `game` | yes | For example `skyrim-se`, `fallout-4`, `starfield`. |
| `severity` | yes | `low`, `medium`, `high`, or `critical`. |
| `note` | yes | What goes wrong. |
| `fix` | no | What the user can do. |
| `links` | no | Pages with more information. Each starts with `https://`. |
| `mods` | yes | One or more mods. Each has a `name` and one or more `files`. |
| `mods.files.path` | yes | The path in normal form: lowercase, with `/`. |
| `mods.files.sha256` | yes | The SHA-256 hash of the file, in hexadecimal. |

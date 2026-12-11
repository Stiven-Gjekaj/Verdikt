# Severity rules

Verdikt gives each conflict a severity from the extension of the file. The
severity tells you how much damage the conflict can do. It does not tell you
that the conflict is a fault. Many conflicts are on purpose: a patch mod
overwrites the files of the mod that it fixes.

| Severity | Extensions | Why |
|---|---|---|
| Critical | `lua` `py` `dll` `so` `dylib` `esm` `esp` `esl` `pex` `psc` `jar` `class` | Game logic. A wrong copy can stop the game or break a quest. |
| High | `ini` `cfg` `json` `xml` `toml` `yaml` `yml` | Settings. A wrong copy changes how the game or a mod works. |
| High | `hlsl` `glsl` `fx` | Shaders. A wrong copy can break the picture. |
| Medium | `nif` `fbx` `obj` `mesh` `hkx` | Geometry and animation. |
| Medium | `bsa` `ba2` | Archives that hold other files. |
| Low | `dds` `png` `jpg` `jpeg` `tga` `bmp` | Textures. A wrong copy changes only how a thing looks. |
| Low | `wav` `ogg` `mp3` `xwm` `fuz` | Audio. |
| Medium | any other extension, or no extension | A safe default. |

The `bethesda` profile makes `hkx` (behavior files) high. A game profile in
TOML can change any rule. See [profiles](profiles.md).

## Severity of a pair

The severity of a pair of mods is the highest severity of the files where
the two mods differ.

# Severity Rules

A conflict's severity is derived purely from the conflicting file's **final
extension** (lowercased; the path is already normalized). A file with no
extension, or with an extension not listed below, falls through to *Medium* —
the safe default. A mod pair's `max_severity` is the highest severity among all
of its conflicting files.

| File type  | Extensions                                  | Severity  | Reason            |
|------------|---------------------------------------------|-----------|-------------------|
| Game logic | `.lua` `.py` `.dll` `.so` `.esm` `.esp` `.esl` | Critical  | Runtime behavior  |
| Config     | `.ini` `.cfg` `.json` `.xml` `.toml` `.yaml` `.yml` | High | Settings conflict |
| Shader     | `.hlsl` `.glsl` `.fx`                        | High      | Rendering         |
| Mesh       | `.nif` `.fbx` `.obj` `.mesh`                 | Medium    | Visual geometry   |
| Texture    | `.dds` `.png` `.jpg` `.tga` `.bmp`          | Low       | Visual only       |
| Audio      | `.wav` `.ogg` `.mp3` `.xwm`                  | Low       | Audio only        |
| Unknown    | anything else                               | Medium    | Safe default      |

Severity is totally ordered: `Low < Medium < High < Critical`. The `--severity`
filter reports only conflicts whose `max_severity` is at or above the chosen
threshold; filtered-out conflicts also do not affect the exit code.

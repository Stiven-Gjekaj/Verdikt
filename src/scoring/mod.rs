//! Extension-based severity scoring (see `docs/severity_rules.md`).

use crate::graph::types::Severity;

/// Map a normalized path to a severity based on its final extension.
///
/// Paths with no extension fall through to `Medium` (the safe default).
pub fn severity_for_path(path: &str) -> Severity {
    let ext = match path.rsplit_once('.') {
        // Guard against treating a leading-dot filename (e.g. ".config") as an
        // extension: there must be a non-empty stem before the dot.
        Some((stem, ext)) if !stem.is_empty() => ext,
        _ => return Severity::Medium,
    };

    match ext {
        "lua" | "py" | "dll" | "so" | "esm" | "esp" | "esl" => Severity::Critical,
        "ini" | "cfg" | "json" | "xml" | "toml" | "yaml" | "yml" => Severity::High,
        "hlsl" | "glsl" | "fx" => Severity::High,
        "nif" | "fbx" | "obj" | "mesh" => Severity::Medium,
        "dds" | "png" | "jpg" | "tga" | "bmp" => Severity::Low,
        "wav" | "ogg" | "mp3" | "xwm" => Severity::Low,
        _ => Severity::Medium,
    }
}

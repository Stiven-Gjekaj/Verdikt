//! Line-level diffing of conflicting text/config files (`--deep`, §6.6).

use crate::ingestion;
use crate::manifest::ModManifest;
use similar::TextDiff;

/// Extensions eligible for deep diffing.
const TEXT_EXTS: [&str; 7] = ["ini", "cfg", "json", "xml", "toml", "yaml", "yml"];

const MAX_BYTES: usize = 1024 * 1024; // 1 MiB
const MAX_DIFF_LINES: usize = 200;

/// True if `path`'s extension is a diffable text/config type.
pub fn is_text_path(path: &str) -> bool {
    match path.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => TEXT_EXTS.contains(&ext),
        _ => false,
    }
}

/// Produce a unified diff of `path` between two mods, or `None` if it can't be
/// rendered (binary, oversized, unreadable). Notes skips on stderr.
pub fn deep_diff(a: &ModManifest, b: &ModManifest, path: &str) -> Option<String> {
    let left = read_text(a, path)?;
    let right = read_text(b, path)?;

    let diff = TextDiff::from_lines(&left, &right);
    let rendered = diff
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string();

    let mut lines: Vec<&str> = rendered.lines().collect();
    if lines.len() > MAX_DIFF_LINES {
        lines.truncate(MAX_DIFF_LINES);
        let mut out = lines.join("\n");
        out.push_str("\n... diff truncated ...");
        Some(out)
    } else {
        Some(lines.join("\n"))
    }
}

/// Read a mod's file as UTF-8 text, returning `None` (with a stderr note) if it
/// is oversized, unreadable, or not valid UTF-8.
fn read_text(m: &ModManifest, path: &str) -> Option<String> {
    let bytes = match ingestion::read_file(m, path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("note: skipping deep diff for {path} in {}: {e}", m.name);
            return None;
        }
    };
    if bytes.len() > MAX_BYTES {
        eprintln!(
            "note: skipping deep diff for {path} in {}: exceeds 1 MiB",
            m.name
        );
        return None;
    }
    match String::from_utf8(bytes) {
        Ok(s) => Some(s),
        Err(_) => {
            eprintln!(
                "note: skipping deep diff for {path} in {}: not valid UTF-8",
                m.name
            );
            None
        }
    }
}

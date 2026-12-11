//! The normalized form of a path inside a mod.

/// The result of path normalization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalPath {
    /// A file path in normal form.
    File(String),
    /// A folder entry or an empty path. The engine skips it.
    Skip,
    /// A path that goes out of the mod root with `..`. The engine skips it
    /// and gives a warning.
    Escapes,
}

/// Normalize a raw path from an archive or a folder.
///
/// The function changes a backslash to a slash, removes empty parts and `.`
/// parts, and makes the path lowercase. Game engines on Windows ignore the
/// letter case, so two paths that differ only in case are the same file.
pub fn normalize(raw: &str) -> NormalPath {
    let unified = raw.replace('\\', "/");
    if unified.ends_with('/') {
        return NormalPath::Skip;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in unified.split('/') {
        match part {
            "" | "." => {}
            ".." => return NormalPath::Escapes,
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return NormalPath::Skip;
    }
    NormalPath::File(parts.join("/").to_lowercase())
}

/// Remove the first prefix from `prefixes` that `path` starts with.
///
/// Each prefix is a folder name in normal form, for example `data`. The
/// function removes it only when it is a full path part.
pub fn strip_prefix<'a>(path: &'a str, prefixes: &[String]) -> &'a str {
    for prefix in prefixes {
        let prefix = prefix.trim_matches('/');
        if prefix.is_empty() {
            continue;
        }
        if let Some(rest) = path.strip_prefix(prefix)
            && let Some(rest) = rest.strip_prefix('/')
            && !rest.is_empty()
        {
            return rest;
        }
    }
    path
}

/// The extension of the last part of a path, without the dot.
///
/// A name that starts with a dot and has no other dot, such as `.config`,
/// has no extension.
pub fn extension(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => Some(ext),
        _ => None,
    }
}

/// The last part of a path.
pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(s: &str) -> NormalPath {
        NormalPath::File(s.to_string())
    }

    #[test]
    fn changes_separators_and_case() {
        assert_eq!(normalize(r"Textures\Rock.DDS"), file("textures/rock.dds"));
    }

    #[test]
    fn removes_empty_and_dot_parts() {
        assert_eq!(normalize("./a//b/./c.txt"), file("a/b/c.txt"));
        assert_eq!(normalize("/a/b"), file("a/b"));
    }

    #[test]
    fn skips_folders_and_empty_paths() {
        assert_eq!(normalize("textures/"), NormalPath::Skip);
        assert_eq!(normalize(""), NormalPath::Skip);
        assert_eq!(normalize("./"), NormalPath::Skip);
    }

    #[test]
    fn rejects_parent_parts() {
        assert_eq!(normalize("../evil.dll"), NormalPath::Escapes);
        assert_eq!(normalize("a/../../b"), NormalPath::Escapes);
    }

    #[test]
    fn strips_only_full_parts() {
        let prefixes = vec!["data".to_string()];
        assert_eq!(strip_prefix("data/meshes/a.nif", &prefixes), "meshes/a.nif");
        assert_eq!(strip_prefix("database/a.txt", &prefixes), "database/a.txt");
        assert_eq!(strip_prefix("data", &prefixes), "data");
        assert_eq!(strip_prefix("data/", &prefixes), "data/");
    }

    #[test]
    fn finds_the_extension() {
        assert_eq!(extension("a/b/c.tar.gz"), Some("gz"));
        assert_eq!(extension("a/.config"), None);
        assert_eq!(extension("a.d/noext"), None);
        assert_eq!(extension("a/b."), None);
    }
}

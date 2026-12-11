//! The difference between the copies of one text file in two or more mods.

use crate::ini::Ini;
use serde::Serialize;
use similar::TextDiff;
use std::collections::BTreeMap;

/// The largest file that the engine compares, in bytes.
pub const MAX_BYTES: usize = 1024 * 1024;
/// The most lines of a line diff that the engine keeps.
pub const MAX_LINES: usize = 200;

/// The extensions of the text files that the engine can compare.
const TEXT_EXTENSIONS: &[&str] = &[
    "ini", "cfg", "json", "xml", "toml", "yaml", "yml", "txt", "lua", "py", "psc", "csv",
];

/// True if the engine can compare this path as text.
pub fn is_text(path: &str) -> bool {
    crate::path::extension(path).is_some_and(|e| TEXT_EXTENSIONS.contains(&e))
}

/// The difference between the copies of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FileDiff {
    /// A key by key difference, for INI and JSON files.
    Keys { changes: Vec<KeyChange> },
    /// A line by line difference from each other copy to the copy that wins.
    Lines { diffs: Vec<LineDiff> },
    /// The engine did not compare the copies.
    Skipped { reason: String },
}

/// One key whose value is not the same in all copies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyChange {
    pub key: String,
    /// The value in each mod, in load order. `None` if the copy of that mod
    /// does not have the key.
    pub values: Vec<KeyValue>,
}

/// The value of a key in one mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyValue {
    #[serde(rename = "mod")]
    pub mod_name: String,
    pub value: Option<String>,
}

/// A unified diff from one copy to the copy that wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineDiff {
    pub from: String,
    pub to: String,
    pub text: String,
    pub truncated: bool,
}

/// Compare the copies of `path`. `copies` holds the mod name and the bytes
/// of each copy, in load order. `winner` is the mod whose copy wins.
pub fn diff_file(path: &str, copies: &[(String, Vec<u8>)], winner: &str) -> FileDiff {
    if copies.len() < 2 {
        return skipped("fewer than two copies could be read");
    }
    let mut texts = Vec::with_capacity(copies.len());
    for (name, bytes) in copies {
        if bytes.len() > MAX_BYTES {
            return skipped(&format!("the copy in {name} is larger than 1 MiB"));
        }
        match decode(bytes) {
            Some(text) => texts.push((name.clone(), text)),
            None => return skipped(&format!("the copy in {name} is not text")),
        }
    }
    match crate::path::extension(path) {
        Some("ini") => key_diff(&texts, ini_keys),
        Some("json") => match json_diff(&texts) {
            Some(diff) => diff,
            None => line_diff(path, &texts, winner),
        },
        _ => line_diff(path, &texts, winner),
    }
}

fn skipped(reason: &str) -> FileDiff {
    FileDiff::Skipped {
        reason: reason.to_string(),
    }
}

/// Read bytes as text. Accept UTF-8 with or without a byte order mark.
/// Read other bytes as Latin-1, which is close to the Windows code page that
/// old game tools use. Refuse data with a zero byte, which is not text.
fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.contains(&0) {
        return None;
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_string()),
        Err(_) => Some(bytes.iter().map(|&b| b as char).collect()),
    }
}

/// The keys of one copy in file order: id, display name, value.
#[derive(Default)]
struct KeyMap {
    order: Vec<String>,
    values: BTreeMap<String, (String, String)>,
}

impl KeyMap {
    fn insert(&mut self, id: String, entry: (String, String)) {
        if self.values.insert(id.clone(), entry).is_none() {
            self.order.push(id);
        }
    }
}

fn ini_keys(text: &str) -> Option<KeyMap> {
    let ini = Ini::parse(text);
    let mut out = KeyMap::default();
    for ((section, key), display, value) in ini.entries() {
        out.insert(format!("{section}\u{0}{key}"), (display, value.to_string()));
    }
    Some(out)
}

fn json_keys(text: &str) -> Option<KeyMap> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let mut out = KeyMap::default();
    flatten("", &value, &mut out);
    Some(out)
}

fn flatten(prefix: &str, value: &serde_json::Value, out: &mut KeyMap) {
    match value {
        serde_json::Value::Object(map) if !map.is_empty() => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(&key, v, out);
            }
        }
        serde_json::Value::Array(items) if !items.is_empty() => {
            for (i, v) in items.iter().enumerate() {
                flatten(&format!("{prefix}[{i}]"), v, out);
            }
        }
        other => {
            let key = if prefix.is_empty() { "(root)" } else { prefix };
            out.insert(key.to_string(), (key.to_string(), other.to_string()));
        }
    }
}

fn json_diff(texts: &[(String, String)]) -> Option<FileDiff> {
    // If one copy is not valid JSON, a key diff is not possible.
    if texts.iter().any(|(_, t)| json_keys(t).is_none()) {
        return None;
    }
    Some(key_diff(texts, json_keys))
}

fn key_diff(texts: &[(String, String)], keys: fn(&str) -> Option<KeyMap>) -> FileDiff {
    let maps: Vec<(String, KeyMap)> = texts
        .iter()
        .map(|(name, text)| (name.clone(), keys(text).unwrap_or_default()))
        .collect();
    // Keep the order of first appearance, in load order.
    let mut order: Vec<(String, String)> = Vec::new();
    for (_, map) in &maps {
        for id in &map.order {
            if !order.iter().any(|(i, _)| i == id) {
                order.push((id.clone(), map.values[id].0.clone()));
            }
        }
    }
    let mut changes = Vec::new();
    for (id, display) in order {
        let values: Vec<KeyValue> = maps
            .iter()
            .map(|(name, map)| KeyValue {
                mod_name: name.clone(),
                value: map.values.get(&id).map(|(_, v)| v.clone()),
            })
            .collect();
        let first = &values[0].value;
        if values.iter().any(|v| &v.value != first) {
            changes.push(KeyChange {
                key: display,
                values,
            });
        }
    }
    FileDiff::Keys { changes }
}

fn line_diff(path: &str, texts: &[(String, String)], winner: &str) -> FileDiff {
    let to = texts
        .iter()
        .find(|(name, _)| name == winner)
        .unwrap_or_else(|| texts.last().expect("two or more copies"));
    let mut diffs = Vec::new();
    for from in texts.iter().filter(|(name, _)| name != &to.0) {
        let rendered = TextDiff::from_lines(&from.1, &to.1)
            .unified_diff()
            .context_radius(3)
            .header(&format!("{}/{path}", from.0), &format!("{}/{path}", to.0))
            .to_string();
        let lines: Vec<&str> = rendered.lines().collect();
        let truncated = lines.len() > MAX_LINES;
        let text = lines[..lines.len().min(MAX_LINES)].join("\n");
        diffs.push(LineDiff {
            from: from.0.clone(),
            to: to.0.clone(),
            text,
            truncated,
        });
    }
    FileDiff::Lines { diffs }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copies(items: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
        items
            .iter()
            .map(|(n, t)| (n.to_string(), t.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn ini_diff_lists_changed_and_missing_keys() {
        let diff = diff_file(
            "skse.ini",
            &copies(&[
                ("A", "[General]\nSame=1\nSpeed=2\nOnlyA=x\n"),
                ("B", "[general]\nsame=1\nspeed=5\nOnlyB=y\n"),
            ]),
            "B",
        );
        let FileDiff::Keys { changes } = diff else {
            panic!("expected a key diff");
        };
        let keys: Vec<&str> = changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(
            keys,
            ["[General] Speed", "[General] OnlyA", "[general] OnlyB"]
        );
        assert_eq!(changes[0].values[1].value.as_deref(), Some("5"));
        assert_eq!(changes[1].values[1].value, None);
    }

    #[test]
    fn json_diff_uses_key_paths() {
        let diff = diff_file(
            "config.json",
            &copies(&[
                ("A", r#"{"a": {"b": 1, "c": [1, 2]}}"#),
                ("B", r#"{"a": {"b": 2, "c": [1, 3]}}"#),
            ]),
            "B",
        );
        let FileDiff::Keys { changes } = diff else {
            panic!("expected a key diff");
        };
        let keys: Vec<&str> = changes.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["a.b", "a.c[1]"]);
    }

    #[test]
    fn broken_json_falls_back_to_lines() {
        let diff = diff_file("x.json", &copies(&[("A", "{"), ("B", "{}")]), "B");
        assert!(matches!(diff, FileDiff::Lines { .. }));
    }

    #[test]
    fn line_diff_goes_from_each_copy_to_the_winner() {
        let diff = diff_file(
            "a.xml",
            &copies(&[
                ("A", "<a>1</a>\n"),
                ("B", "<a>2</a>\n"),
                ("C", "<a>3</a>\n"),
            ]),
            "B",
        );
        let FileDiff::Lines { diffs } = diff else {
            panic!("expected a line diff");
        };
        assert_eq!(diffs.len(), 2);
        assert_eq!((diffs[0].from.as_str(), diffs[0].to.as_str()), ("A", "B"));
        assert_eq!((diffs[1].from.as_str(), diffs[1].to.as_str()), ("C", "B"));
        assert!(diffs[0].text.contains("-<a>1</a>"));
        assert!(diffs[0].text.contains("+<a>2</a>"));
    }

    #[test]
    fn long_diffs_are_cut() {
        let a: String = (0..500).map(|i| format!("a{i}\n")).collect();
        let b: String = (0..500).map(|i| format!("b{i}\n")).collect();
        let FileDiff::Lines { diffs } = diff_file("x.txt", &copies(&[("A", &a), ("B", &b)]), "B")
        else {
            panic!("expected a line diff");
        };
        assert!(diffs[0].truncated);
        assert_eq!(diffs[0].text.lines().count(), MAX_LINES);
    }

    #[test]
    fn binary_and_large_files_are_skipped() {
        let binary = vec![("A".to_string(), vec![1, 0, 2]), ("B".to_string(), vec![1])];
        assert!(matches!(
            diff_file("x.ini", &binary, "B"),
            FileDiff::Skipped { .. }
        ));
        let big = vec![
            ("A".to_string(), vec![b'a'; MAX_BYTES + 1]),
            ("B".to_string(), vec![b'b']),
        ];
        assert!(matches!(
            diff_file("x.ini", &big, "B"),
            FileDiff::Skipped { .. }
        ));
    }

    #[test]
    fn latin1_text_is_read() {
        let copies = vec![
            ("A".to_string(), b"[S]\nname=caf\xe9\n".to_vec()),
            ("B".to_string(), b"[S]\nname=cafe\n".to_vec()),
        ];
        let FileDiff::Keys { changes } = diff_file("x.ini", &copies, "B") else {
            panic!("expected a key diff");
        };
        assert_eq!(changes[0].values[0].value.as_deref(), Some("caf\u{e9}"));
    }

    #[test]
    fn knows_text_extensions() {
        assert!(is_text("a/b.ini"));
        assert!(is_text("a/b.json"));
        assert!(!is_text("a/b.dds"));
    }
}

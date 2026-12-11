//! A small INI reader. Game INI files use `[Section]` lines and `key=value`
//! lines. The game ignores the letter case of section names and keys.

/// One `key=value` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub value: String,
}

/// One section with its entries, in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The name as the file writes it. The keys before the first section
    /// line go in a section with an empty name.
    pub name: String,
    pub entries: Vec<Entry>,
}

/// A parsed INI file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ini {
    pub sections: Vec<Section>,
}

/// The key of an entry for comparison: the section and the key in
/// lowercase.
pub type EntryId = (String, String);

impl Ini {
    /// Parse INI text. The parser skips comments (`;` and `#`) and lines
    /// that are not a section or an entry.
    pub fn parse(text: &str) -> Ini {
        let mut ini = Ini::default();
        let mut current: Option<usize> = None;
        for line in text.lines() {
            let line = line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[')
                && let Some(name) = rest.strip_suffix(']')
            {
                current = Some(ini.section_index(name.trim()));
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let index = match current {
                    Some(i) => i,
                    None => {
                        let i = ini.section_index("");
                        current = Some(i);
                        i
                    }
                };
                let key = key.trim().to_string();
                if key.is_empty() {
                    continue;
                }
                let value = value.trim().to_string();
                let entries = &mut ini.sections[index].entries;
                // A later line with the same key replaces the earlier one,
                // as the game does.
                match entries
                    .iter_mut()
                    .find(|e| e.key.eq_ignore_ascii_case(&key))
                {
                    Some(entry) => entry.value = value,
                    None => entries.push(Entry { key, value }),
                }
            }
        }
        ini
    }

    /// Find a section by name and ignore the letter case. Add it if it is
    /// not there.
    fn section_index(&mut self, name: &str) -> usize {
        match self
            .sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
        {
            Some(i) => i,
            None => {
                self.sections.push(Section {
                    name: name.to_string(),
                    entries: Vec::new(),
                });
                self.sections.len() - 1
            }
        }
    }

    /// Each entry with its id, its display name, and its value, in file
    /// order.
    pub fn entries(&self) -> impl Iterator<Item = (EntryId, String, &str)> {
        self.sections.iter().flat_map(|s| {
            s.entries.iter().map(move |e| {
                let id = (s.name.to_lowercase(), e.key.to_lowercase());
                (id, display(&s.name, &e.key), e.value.as_str())
            })
        })
    }

    /// Write the file as text. Each line ends with CRLF, as Windows tools
    /// expect.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for section in &self.sections {
            if !section.name.is_empty() {
                if !out.is_empty() {
                    out.push_str("\r\n");
                }
                out.push_str(&format!("[{}]\r\n", section.name));
            }
            for entry in &section.entries {
                out.push_str(&format!("{}={}\r\n", entry.key, entry.value));
            }
        }
        out
    }
}

/// The display name of an entry, for example `[Display] iSize W`.
pub fn display(section: &str, key: &str) -> String {
    if section.is_empty() {
        key.to_string()
    } else {
        format!("[{section}] {key}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_entries_and_comments() {
        let ini = Ini::parse(
            "\u{feff}top=1\r\n; comment\r\n[Display]\r\niSize W = 1920\r\n# other\r\n\
             not an entry\r\n[General]\r\nsLanguage=ENGLISH\r\n",
        );
        assert_eq!(ini.sections.len(), 3);
        assert_eq!(ini.sections[0].name, "");
        assert_eq!(ini.sections[1].entries[0].key, "iSize W");
        assert_eq!(ini.sections[1].entries[0].value, "1920");
    }

    #[test]
    fn ignores_letter_case_and_keeps_the_last_value() {
        let ini = Ini::parse("[A]\nKey=1\n[a]\nkey=2\n");
        assert_eq!(ini.sections.len(), 1);
        assert_eq!(ini.sections[0].entries.len(), 1);
        assert_eq!(ini.sections[0].entries[0].value, "2");
    }

    #[test]
    fn values_keep_equals_signs() {
        let ini = Ini::parse("[A]\nexpr=a=b\n");
        assert_eq!(ini.sections[0].entries[0].value, "a=b");
    }

    #[test]
    fn entries_have_lowercase_ids() {
        let ini = Ini::parse("[Display]\niSize=1\n");
        let all: Vec<_> = ini.entries().collect();
        assert_eq!(all[0].0, ("display".to_string(), "isize".to_string()));
        assert_eq!(all[0].1, "[Display] iSize");
        assert_eq!(all[0].2, "1");
    }

    #[test]
    fn render_round_trips() {
        let ini = Ini::parse("a=1\n[S]\nb=2\n[T]\nc=3\n");
        let again = Ini::parse(&ini.render());
        assert_eq!(ini, again);
        assert!(ini.render().contains("[S]\r\nb=2\r\n"));
    }
}

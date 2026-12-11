//! Rules that remove files which are not game data, such as a readme.

use crate::error::{Error, Result};
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};

/// The default rules. Each rule is a glob on the path in normal form.
///
/// A rule without a slash matches the file name in any folder.
pub const DEFAULT_IGNORES: &[&str] = &[
    "readme*",
    "changelog*",
    "changes.txt",
    "license*",
    "licence*",
    "credits*",
    "*.md",
    "fomod/**",
    "meta.ini",
    "__macosx/**",
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
    ".git/**",
];

/// A compiled set of ignore rules.
#[derive(Debug, Clone)]
pub struct IgnoreRules {
    set: GlobSet,
    patterns: Vec<String>,
}

impl Default for IgnoreRules {
    fn default() -> Self {
        let patterns: Vec<String> = DEFAULT_IGNORES.iter().map(|s| s.to_string()).collect();
        IgnoreRules::new(&patterns).expect("the default ignore rules are valid")
    }
}

impl IgnoreRules {
    /// No rules. The engine keeps every file.
    pub fn none() -> Self {
        IgnoreRules {
            set: GlobSet::empty(),
            patterns: Vec::new(),
        }
    }

    /// Compile a list of globs.
    pub fn new(patterns: &[String]) -> Result<Self> {
        let mut builder = GlobSetBuilder::new();
        for pattern in patterns {
            builder.add(compile(pattern)?);
        }
        let set = builder.build().map_err(|e| Error::Config {
            name: "ignore rules".to_string(),
            reason: e.to_string(),
        })?;
        Ok(IgnoreRules {
            set,
            patterns: patterns.to_vec(),
        })
    }

    /// Add more globs to the rules.
    pub fn with(&self, extra: &[String]) -> Result<Self> {
        let mut all = self.patterns.clone();
        all.extend(extra.iter().cloned());
        IgnoreRules::new(&all)
    }

    /// True if the engine must skip this path.
    pub fn matches(&self, path: &str) -> bool {
        self.set.is_match(path)
    }

    /// The globs in these rules.
    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }
}

fn compile(pattern: &str) -> Result<Glob> {
    let lowered = pattern.trim().replace('\\', "/").to_lowercase();
    let lowered = lowered.trim_start_matches('/');
    // A rule with no slash matches a file name in any folder.
    let full = if lowered.contains('/') {
        lowered.to_string()
    } else {
        format!("**/{lowered}")
    };
    GlobBuilder::new(&full)
        .literal_separator(true)
        .build()
        .map_err(|e| Error::Config {
            name: format!("ignore rule `{pattern}`"),
            reason: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_skip_documents_and_installer_files() {
        let rules = IgnoreRules::default();
        assert!(rules.matches("readme.txt"));
        assert!(rules.matches("docs/readme - skyui.txt"));
        assert!(rules.matches("fomod/info.xml"));
        assert!(rules.matches("fomod/images/a.png"));
        assert!(rules.matches("__macosx/textures/._a.dds"));
        assert!(rules.matches("meta.ini"));
        assert!(rules.matches("notes.md"));
    }

    #[test]
    fn default_rules_keep_game_data() {
        let rules = IgnoreRules::default();
        assert!(!rules.matches("textures/rock.dds"));
        assert!(!rules.matches("interface/readme_icon.dds.bak/x.dds"));
        assert!(!rules.matches("skse/plugins/meta.ini.d/a.ini"));
        assert!(!rules.matches("scripts/fomodhelper.pex"));
    }

    #[test]
    fn rules_with_a_slash_anchor_at_the_root() {
        let rules = IgnoreRules::new(&["optional/*.esp".to_string()]).unwrap();
        assert!(rules.matches("optional/a.esp"));
        assert!(!rules.matches("x/optional/a.esp"));
        assert!(!rules.matches("optional/sub/a.esp"));
    }

    #[test]
    fn user_rules_ignore_case() {
        let rules = IgnoreRules::none().with(&["*.PSD".to_string()]).unwrap();
        assert!(rules.matches("source/art.psd"));
    }

    #[test]
    fn none_keeps_everything() {
        assert!(!IgnoreRules::none().matches("readme.txt"));
    }

    #[test]
    fn bad_glob_is_an_error() {
        assert!(IgnoreRules::new(&["a[".to_string()]).is_err());
    }
}

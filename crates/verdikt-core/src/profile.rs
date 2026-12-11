//! Game profiles: the rules that change how the engine reads and scores the
//! mods of one game. This is the plugin system of Verdikt.
//!
//! A profile is data, not code. The built-in profiles are Cargo features of
//! this crate. A user can also write a profile in TOML.

use crate::error::{Error, Result};
use crate::ignore::IgnoreRules;
use crate::manifest::BuildOptions;
use crate::severity::{Severity, SeverityRules};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The rules for one game.
#[derive(Debug, Clone)]
pub struct Profile {
    /// The name of the profile, for example `bethesda`.
    pub name: String,
    pub severity: SeverityRules,
    /// Globs to add to the default ignore rules.
    pub ignore: Vec<String>,
    /// Folder prefixes to remove from each loose path.
    pub strip_prefixes: Vec<String>,
    /// A loose file wins over a file in a BSA or BA2 archive, whatever the
    /// load order is. Bethesda games work this way.
    pub loose_files_win: bool,
    /// Open BSA and BA2 archives inside the mods.
    pub expand_archives: bool,
    /// Read the masters from plugin headers.
    pub read_plugins: bool,
}

impl Profile {
    /// The profile for any game. It uses only the file structure.
    pub fn generic() -> Self {
        Profile {
            name: "generic".into(),
            severity: SeverityRules::default(),
            ignore: Vec::new(),
            strip_prefixes: Vec::new(),
            loose_files_win: false,
            expand_archives: true,
            read_plugins: false,
        }
    }

    /// The profile for Bethesda games: Oblivion, Fallout 3, Fallout: New
    /// Vegas, Skyrim, Fallout 4, and Starfield.
    #[cfg(feature = "bethesda")]
    pub fn bethesda() -> Self {
        let mut severity = SeverityRules::default();
        // Papyrus scripts change what the game does.
        severity.set("pex", Severity::Critical);
        // Behavior files change animations and can stop the game.
        severity.set("hkx", Severity::High);
        // A SKSE or F4SE plugin is native code.
        severity.set("dll", Severity::Critical);
        Profile {
            name: "bethesda".into(),
            severity,
            ignore: vec!["*.esp.bak".into(), "*.esm.bak".into()],
            strip_prefixes: vec!["data".into()],
            loose_files_win: true,
            expand_archives: true,
            read_plugins: true,
        }
    }

    /// The names of the built-in profiles.
    pub fn builtin_names() -> Vec<&'static str> {
        let mut names = vec!["generic"];
        if cfg!(feature = "bethesda") {
            names.push("bethesda");
        }
        names
    }

    /// Find a built-in profile by name.
    pub fn builtin(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "generic" => Some(Profile::generic()),
            #[cfg(feature = "bethesda")]
            "bethesda" | "skyrim" | "fallout" | "oblivion" | "starfield" => {
                Some(Profile::bethesda())
            }
            _ => None,
        }
    }

    /// Read a profile from TOML text.
    ///
    /// The file can start from a built-in profile with `base`, and then
    /// change its rules.
    pub fn from_toml(name: &str, text: &str) -> Result<Self> {
        let file: ProfileFile = toml::from_str(text).map_err(|e| Error::Config {
            name: name.to_string(),
            reason: e.to_string(),
        })?;
        let base = file.base.as_deref().unwrap_or("generic");
        let mut profile = Profile::builtin(base).ok_or_else(|| Error::Config {
            name: name.to_string(),
            reason: format!(
                "the base profile `{base}` does not exist; use one of: {}",
                Profile::builtin_names().join(", ")
            ),
        })?;
        if let Some(n) = file.name {
            profile.name = n;
        }
        for (ext, severity) in file.severity {
            profile.severity.set(&ext, severity);
        }
        profile.ignore.extend(file.ignore);
        if let Some(prefixes) = file.strip_prefixes {
            profile.strip_prefixes = prefixes.iter().map(|p| p.to_lowercase()).collect();
        }
        if let Some(v) = file.loose_files_win {
            profile.loose_files_win = v;
        }
        if let Some(v) = file.expand_archives {
            profile.expand_archives = v;
        }
        if let Some(v) = file.read_plugins {
            profile.read_plugins = v;
        }
        Ok(profile)
    }

    /// The options for the build of manifests with this profile.
    ///
    /// `extra_ignore` holds more globs from the user. When `default_ignores`
    /// is false, the default ignore list is not used.
    pub fn build_options(
        &self,
        extra_ignore: &[String],
        default_ignores: bool,
    ) -> Result<BuildOptions> {
        let base = if default_ignores {
            IgnoreRules::default()
        } else {
            IgnoreRules::none()
        };
        let mut all = self.ignore.clone();
        all.extend(extra_ignore.iter().cloned());
        Ok(BuildOptions {
            ignore: base.with(&all)?,
            strip_prefixes: self.strip_prefixes.clone(),
            expand_nested: self.expand_archives,
            read_plugins: self.read_plugins,
            ..BuildOptions::default()
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    name: Option<String>,
    base: Option<String>,
    #[serde(default)]
    severity: BTreeMap<String, Severity>,
    #[serde(default)]
    ignore: Vec<String>,
    strip_prefixes: Option<Vec<String>>,
    loose_files_win: Option<bool>,
    expand_archives: Option<bool>,
    read_plugins: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_profile_uses_the_defaults() {
        let p = Profile::generic();
        assert!(!p.loose_files_win);
        assert!(p.strip_prefixes.is_empty());
        assert_eq!(p.severity.of("a.pex"), Severity::Critical);
    }

    #[cfg(feature = "bethesda")]
    #[test]
    fn bethesda_profile_strips_data_and_reads_plugins() {
        let p = Profile::builtin("Skyrim").unwrap();
        assert_eq!(p.name, "bethesda");
        assert!(p.loose_files_win);
        assert!(p.read_plugins);
        assert_eq!(p.strip_prefixes, ["data"]);
        assert_eq!(p.severity.of("meshes/a.hkx"), Severity::High);
    }

    #[test]
    fn toml_profile_changes_a_base() {
        let p = Profile::from_toml(
            "mine.toml",
            r#"
name = "my-game"
ignore = ["*.psd"]
strip_prefixes = ["Content"]
loose_files_win = true

[severity]
pak = "critical"
"#,
        )
        .unwrap();
        assert_eq!(p.name, "my-game");
        assert_eq!(p.severity.of("a.pak"), Severity::Critical);
        assert_eq!(p.strip_prefixes, ["content"]);
        assert!(p.loose_files_win);
        let options = p.build_options(&[], true).unwrap();
        assert!(options.ignore.matches("art/a.psd"));
        assert!(options.ignore.matches("readme.txt"));
    }

    #[test]
    fn build_options_can_drop_the_default_ignores() {
        let options = Profile::generic()
            .build_options(&["*.bak".into()], false)
            .unwrap();
        assert!(!options.ignore.matches("readme.txt"));
        assert!(options.ignore.matches("a.bak"));
    }

    #[test]
    fn bad_profiles_are_errors() {
        assert!(Profile::from_toml("x", "base = \"nope\"").is_err());
        assert!(Profile::from_toml("x", "unknown = 1").is_err());
        assert!(Profile::from_toml("x", "[severity]\npak = \"huge\"").is_err());
        assert!(Profile::builtin("nope").is_none());
    }
}

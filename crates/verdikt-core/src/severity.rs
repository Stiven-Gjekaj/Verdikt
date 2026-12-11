//! The severity of a conflict, from the extension of the file.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

/// How much damage a conflict can do. The order is `Low < Medium < High <
/// Critical`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Visual or audio only: textures, sounds.
    #[default]
    Low,
    /// Geometry and files with an extension that the rules do not know.
    Medium,
    /// Settings and shaders.
    High,
    /// Game logic: scripts, plugins, and native libraries.
    Critical,
}

impl Severity {
    /// All the levels, from low to critical.
    pub const ALL: [Severity; 4] = [
        Severity::Low,
        Severity::Medium,
        Severity::High,
        Severity::Critical,
    ];

    /// The lowercase name of the level.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
            Severity::Critical => "critical",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Severity {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "low" => Ok(Severity::Low),
            "medium" => Ok(Severity::Medium),
            "high" => Ok(Severity::High),
            "critical" => Ok(Severity::Critical),
            other => Err(format!(
                "unknown severity `{other}`: use low, medium, high, or critical"
            )),
        }
    }
}

/// The default rules: extension to severity.
const DEFAULT_RULES: &[(&str, Severity)] = &[
    // Game logic.
    ("lua", Severity::Critical),
    ("py", Severity::Critical),
    ("dll", Severity::Critical),
    ("so", Severity::Critical),
    ("dylib", Severity::Critical),
    ("esm", Severity::Critical),
    ("esp", Severity::Critical),
    ("esl", Severity::Critical),
    ("pex", Severity::Critical),
    ("psc", Severity::Critical),
    ("jar", Severity::Critical),
    ("class", Severity::Critical),
    // Settings.
    ("ini", Severity::High),
    ("cfg", Severity::High),
    ("json", Severity::High),
    ("xml", Severity::High),
    ("toml", Severity::High),
    ("yaml", Severity::High),
    ("yml", Severity::High),
    // Shaders.
    ("hlsl", Severity::High),
    ("glsl", Severity::High),
    ("fx", Severity::High),
    // Geometry and animation.
    ("nif", Severity::Medium),
    ("fbx", Severity::Medium),
    ("obj", Severity::Medium),
    ("mesh", Severity::Medium),
    ("hkx", Severity::Medium),
    // Archives that hold other files.
    ("bsa", Severity::Medium),
    ("ba2", Severity::Medium),
    // Textures.
    ("dds", Severity::Low),
    ("png", Severity::Low),
    ("jpg", Severity::Low),
    ("jpeg", Severity::Low),
    ("tga", Severity::Low),
    ("bmp", Severity::Low),
    // Audio.
    ("wav", Severity::Low),
    ("ogg", Severity::Low),
    ("mp3", Severity::Low),
    ("xwm", Severity::Low),
    ("fuz", Severity::Low),
];

/// A table that gives the severity of a path from its extension.
#[derive(Debug, Clone)]
pub struct SeverityRules {
    by_extension: BTreeMap<String, Severity>,
    fallback: Severity,
}

impl Default for SeverityRules {
    fn default() -> Self {
        SeverityRules {
            by_extension: DEFAULT_RULES
                .iter()
                .map(|(ext, sev)| (ext.to_string(), *sev))
                .collect(),
            fallback: Severity::Medium,
        }
    }
}

impl SeverityRules {
    /// Set the severity of one extension. The extension has no dot.
    pub fn set(&mut self, extension: &str, severity: Severity) {
        self.by_extension.insert(
            extension.trim_start_matches('.').to_ascii_lowercase(),
            severity,
        );
    }

    /// The severity of a path in normal form.
    pub fn of(&self, path: &str) -> Severity {
        crate::path::extension(path)
            .and_then(|ext| self.by_extension.get(ext).copied())
            .unwrap_or(self.fallback)
    }

    /// The rules as a list of extension and severity, in name order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Severity)> {
        self.by_extension.iter().map(|(k, v)| (k.as_str(), *v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_follow_the_table() {
        let rules = SeverityRules::default();
        assert_eq!(rules.of("scripts/main.lua"), Severity::Critical);
        assert_eq!(rules.of("skyui.esp"), Severity::Critical);
        assert_eq!(rules.of("config/game.ini"), Severity::High);
        assert_eq!(rules.of("shaders/water.hlsl"), Severity::High);
        assert_eq!(rules.of("meshes/rock.nif"), Severity::Medium);
        assert_eq!(rules.of("textures/rock.dds"), Severity::Low);
        assert_eq!(rules.of("sound/hit.wav"), Severity::Low);
    }

    #[test]
    fn unknown_and_missing_extensions_are_medium() {
        let rules = SeverityRules::default();
        assert_eq!(rules.of("data/thing.xyz"), Severity::Medium);
        assert_eq!(rules.of("data/noext"), Severity::Medium);
        assert_eq!(rules.of("data/.hidden"), Severity::Medium);
    }

    #[test]
    fn set_changes_one_rule() {
        let mut rules = SeverityRules::default();
        rules.set(".DDS", Severity::High);
        assert_eq!(rules.of("textures/rock.dds"), Severity::High);
        assert_eq!(rules.of("textures/rock.png"), Severity::Low);
    }

    #[test]
    fn order_and_parsing() {
        assert!(Severity::Low < Severity::Medium);
        assert!(Severity::High < Severity::Critical);
        assert_eq!("HIGH".parse::<Severity>(), Ok(Severity::High));
        assert!("huge".parse::<Severity>().is_err());
    }
}

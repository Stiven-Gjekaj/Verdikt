//! Conflict-graph data structures and the serializable `ConflictReport`.

use crate::manifest::ModManifest;
use serde::Serialize;
use std::collections::BTreeMap;

/// Conflict severity, ordered `Low < Medium < High < Critical`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    /// Uppercase label used in the terminal report.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Low => "LOW",
            Severity::Medium => "MEDIUM",
            Severity::High => "HIGH",
            Severity::Critical => "CRITICAL",
        }
    }

    /// Lowercase token used in graph exports.
    pub fn token(self) -> &'static str {
        match self {
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
            Severity::Critical => "critical",
        }
    }
}

/// One conflicting file within a mod pair.
#[derive(Debug, Clone, Serialize)]
pub struct ConflictFile {
    pub path: String,
    pub severity: Severity,
    /// Unified diff, populated only with `--deep` for text files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// All conflicting files shared between two mods (`mod_a < mod_b`).
#[derive(Debug, Clone, Serialize)]
pub struct ConflictEdge {
    pub mod_a: String,
    pub mod_b: String,
    /// Sorted by path.
    pub files: Vec<ConflictFile>,
    pub max_severity: Severity,
    pub severity_counts: BTreeMap<Severity, usize>,
    /// Equals `files.len()`.
    pub count: usize,
}

/// An identical file present in two mods (same path, same hash).
#[derive(Debug, Clone, Serialize)]
pub struct Redundancy {
    pub mod_a: String,
    pub mod_b: String,
    pub path: String,
}

/// The full analysis result, serialized directly to JSON.
#[derive(Debug, Clone, Serialize)]
pub struct ConflictReport {
    pub mods: Vec<ModManifest>,
    /// Sorted by `(mod_a, mod_b)` ascending.
    pub conflicts: Vec<ConflictEdge>,
    pub redundancies: Vec<Redundancy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_order: Option<Vec<String>>,
}

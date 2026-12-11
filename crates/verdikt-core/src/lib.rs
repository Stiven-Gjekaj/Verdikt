//! The engine of Verdikt.
//!
//! The engine reads game mods, compares their files, and finds the files that
//! two or more mods change. It does not change the mods.

pub mod analysis;
pub mod diff;
pub mod error;
pub mod hash;
pub mod ignore;
pub mod ingest;
pub mod ini;
pub mod manifest;
pub mod order;
pub mod patch;
pub mod path;
pub mod plugin;
pub mod profile;
pub mod registry;
pub mod report;
pub mod run;
pub mod severity;

pub use error::{Error, Result};
pub use hash::ContentHash;
pub use ingest::{ModSource, ingest, make_names_unique, read_files};
pub use manifest::{BuildOptions, FileEntry, Format, ModManifest};
pub use profile::Profile;
pub use registry::Registry;
pub use report::Report;
pub use run::{RunOptions, RunOutput, run};
pub use severity::{Severity, SeverityRules};

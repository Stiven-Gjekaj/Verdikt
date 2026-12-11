//! The manifest of a mod: the list of its files with their hashes.

use serde::Serialize;

/// The shape that the engine read a mod from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// A zip archive. This includes `.pak` files that use zip.
    Zip,
    /// A 7z archive.
    #[serde(rename = "7z")]
    SevenZ,
    /// A Bethesda Softworks Archive (Oblivion, Fallout 3, Skyrim).
    Bsa,
    /// A Bethesda Archive 2 (Fallout 4, Fallout 76, Starfield).
    Ba2,
    /// An unpacked folder.
    Folder,
}

impl Format {
    /// The name of the format for people.
    pub fn label(self) -> &'static str {
        match self {
            Format::Zip => "zip",
            Format::SevenZ => "7z",
            Format::Bsa => "BSA",
            Format::Ba2 => "BA2",
            Format::Folder => "folder",
        }
    }
}

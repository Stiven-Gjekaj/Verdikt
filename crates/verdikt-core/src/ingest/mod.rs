//! The readers for each mod format.

use crate::error::Result;
use crate::manifest::Format;
use std::io::Read;

pub(crate) mod ba2;
pub(crate) mod bsa;
mod bytes;

/// A receiver for the entries of a mod. Each reader of a format calls
/// `entry` one time for each file, in the order of the archive.
pub(crate) trait EntrySink {
    fn entry(&mut self, raw_path: &str, reader: &mut dyn Read) -> Result<()>;
}

/// Find the format of an archive from its first bytes.
pub fn detect(magic: &[u8]) -> Option<Format> {
    if magic.starts_with(b"PK\x03\x04") || magic.starts_with(b"PK\x05\x06") {
        Some(Format::Zip)
    } else if magic.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some(Format::SevenZ)
    } else if magic.starts_with(b"BSA\0") {
        Some(Format::Bsa)
    } else if magic.starts_with(b"BTDX") {
        Some(Format::Ba2)
    } else {
        None
    }
}

/// Read a BSA or BA2 archive that is inside a mod.
pub(crate) fn walk_nested<R: Read + std::io::Seek>(
    name: &str,
    reader: &mut R,
    sink: &mut dyn EntrySink,
) -> Result<()> {
    let mut magic = [0u8; 4];
    let n = reader
        .read(&mut magic)
        .map_err(|e| crate::Error::corrupt(name, e))?;
    match detect(&magic[..n]) {
        Some(Format::Bsa) => bsa::walk(name, reader, sink),
        Some(Format::Ba2) => ba2::walk(name, reader, sink),
        _ => Err(crate::Error::corrupt(
            name,
            "the file is not a BSA or BA2 archive",
        )),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::hash::ContentHash;

    /// A sink that keeps each raw path with the hash of its content.
    #[derive(Default)]
    pub(crate) struct Collect(pub Vec<(String, Vec<u8>)>);

    impl EntrySink for Collect {
        fn entry(&mut self, raw_path: &str, reader: &mut dyn Read) -> Result<()> {
            let mut data = Vec::new();
            reader.read_to_end(&mut data).unwrap();
            self.0.push((raw_path.to_string(), data));
            Ok(())
        }
    }

    impl Collect {
        pub(crate) fn get(&self, path: &str) -> Option<&[u8]> {
            self.0
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, d)| d.as_slice())
        }

        #[allow(dead_code)]
        pub(crate) fn hash(&self, path: &str) -> Option<ContentHash> {
            self.get(path).map(ContentHash::of)
        }
    }

    #[test]
    fn detects_each_format() {
        assert_eq!(detect(b"PK\x03\x04rest"), Some(Format::Zip));
        assert_eq!(detect(b"PK\x05\x06"), Some(Format::Zip));
        assert_eq!(
            detect(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C, 0, 4]),
            Some(Format::SevenZ)
        );
        assert_eq!(detect(b"BSA\0\x69\0\0\0"), Some(Format::Bsa));
        assert_eq!(detect(b"BTDX\x01\0\0\0"), Some(Format::Ba2));
        assert_eq!(detect(b"MZ\x90\0"), None);
        assert_eq!(detect(b""), None);
    }
}

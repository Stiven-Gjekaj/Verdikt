//! The SHA-256 content hash of a file.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::Read;

/// The SHA-256 hash of the uncompressed content of a file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentHash(pub [u8; 32]);

impl ContentHash {
    /// Hash a byte slice.
    pub fn of(bytes: &[u8]) -> Self {
        ContentHash(Sha256::digest(bytes).into())
    }

    /// Parse a hash from 64 hexadecimal characters.
    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.len() != 64 || !text.is_ascii() {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
        }
        Some(ContentHash(out))
    }

    /// The hash as 64 lowercase hexadecimal characters.
    pub fn to_hex(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in &self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentHash({self})")
    }
}

impl Serialize for ContentHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        ContentHash::from_hex(&text)
            .ok_or_else(|| serde::de::Error::custom("expected 64 hexadecimal characters"))
    }
}

/// Read a stream to its end. Return the number of bytes, the hash, and the
/// first `keep` bytes of the stream.
pub(crate) fn hash_stream<R: Read + ?Sized>(
    reader: &mut R,
    keep: usize,
) -> std::io::Result<(u64, ContentHash, Vec<u8>)> {
    let mut hasher = Sha256::new();
    let mut size = 0u64;
    let mut kept = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hasher.update(&buf[..n]);
        if kept.len() < keep {
            let room = keep - kept.len();
            kept.extend_from_slice(&buf[..n.min(room)]);
        }
        size += n as u64;
    }
    Ok((size, ContentHash(hasher.finalize().into()), kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let hash = ContentHash::of(b"verdikt");
        let text = hash.to_hex();
        assert_eq!(text.len(), 64);
        assert_eq!(ContentHash::from_hex(&text), Some(hash));
    }

    #[test]
    fn from_hex_rejects_bad_text() {
        assert_eq!(ContentHash::from_hex("abc"), None);
        assert_eq!(ContentHash::from_hex(&"zz".repeat(32)), None);
    }

    #[test]
    fn stream_hash_agrees_with_slice_hash() {
        let data = vec![7u8; 200_000];
        let (size, hash, kept) = hash_stream(&mut data.as_slice(), 10).unwrap();
        assert_eq!(size, 200_000);
        assert_eq!(hash, ContentHash::of(&data));
        assert_eq!(kept, vec![7u8; 10]);
    }

    #[test]
    fn json_form_is_hex_text() {
        let hash = ContentHash::of(b"");
        let json = serde_json::to_string(&hash).unwrap();
        assert_eq!(json, format!("\"{hash}\""));
        let back: ContentHash = serde_json::from_str(&json).unwrap();
        assert_eq!(back, hash);
    }
}

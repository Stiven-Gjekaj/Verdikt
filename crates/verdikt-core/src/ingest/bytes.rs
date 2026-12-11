//! Small helpers to read binary archive headers.

use std::io::Read;

/// A view of a byte slice that reads little-endian numbers.
pub(crate) struct Le<'a>(pub &'a [u8]);

impl Le<'_> {
    pub(crate) fn u16(&self, pos: usize) -> u16 {
        u16::from_le_bytes([self.0[pos], self.0[pos + 1]])
    }

    pub(crate) fn u32(&self, pos: usize) -> u32 {
        u32::from_le_bytes(self.0[pos..pos + 4].try_into().unwrap())
    }

    pub(crate) fn u64(&self, pos: usize) -> u64 {
        u64::from_le_bytes(self.0[pos..pos + 8].try_into().unwrap())
    }
}

/// Read exactly `len` bytes.
///
/// The function does not reserve `len` bytes at the start, so a corrupt
/// length in a header cannot make it ask for a large block of memory.
pub(crate) fn read_exact_vec<R: Read + ?Sized>(
    reader: &mut R,
    len: usize,
) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    reader.take(len as u64).read_to_end(&mut out)?;
    if out.len() != len {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the data ends too soon",
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers() {
        let b = [1u8, 0, 2, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0];
        let le = Le(&b);
        assert_eq!(le.u16(0), 1);
        assert_eq!(le.u32(2), 2);
        assert_eq!(le.u64(6), 3);
    }

    #[test]
    fn read_exact_vec_fails_on_short_data() {
        assert_eq!(read_exact_vec(&mut &b"abc"[..], 2).unwrap(), b"ab");
        assert!(read_exact_vec(&mut &b"abc"[..], 4).is_err());
    }
}

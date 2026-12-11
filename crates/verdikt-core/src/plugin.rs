//! The header of a Bethesda plugin (`.esp`, `.esm`, `.esl`).
//!
//! The engine reads only the `TES4` header record. It holds the flags of the
//! plugin and the list of its masters. A master must load before the plugin.

use serde::Serialize;

/// The facts that the engine reads from the header of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PluginInfo {
    /// The file name of the plugin, in lowercase.
    pub name: String,
    /// The file names of the masters, in lowercase, in the order of the header.
    pub masters: Vec<String>,
    /// The header has the master flag.
    pub is_master: bool,
    /// The header has the light flag (Skyrim Special Edition and later).
    pub is_light: bool,
}

const FLAG_MASTER: u32 = 0x0000_0001;
const FLAG_LIGHT: u32 = 0x0000_0200;

/// Read the header of a plugin from the first bytes of the file.
pub fn parse_header(file_name: &str, bytes: &[u8]) -> Result<PluginInfo, String> {
    if bytes.len() < 24 {
        return Err("the file is too short for a plugin header".into());
    }
    if &bytes[0..4] != b"TES4" {
        return Err(match &bytes[0..4] {
            b"TES3" => "Morrowind plugins are not supported".into(),
            _ => "the file does not start with a TES4 record".into(),
        });
    }
    let data_size = u32_at(bytes, 4) as usize;
    let flags = u32_at(bytes, 8);
    // Oblivion uses a header of 20 bytes. The later games use 24 bytes. The
    // first field of the data is always HEDR, so it shows the size.
    let header_size = if bytes.get(20..24) == Some(b"HEDR".as_slice()) {
        20
    } else if bytes.get(24..28) == Some(b"HEDR".as_slice()) {
        24
    } else {
        return Err("the header record has no HEDR field".into());
    };
    let end = header_size + data_size;
    if bytes.len() < end {
        return Err("the header record is longer than the data that the engine read".into());
    }

    let mut masters = Vec::new();
    let mut pos = header_size;
    let mut size_override: Option<usize> = None;
    while pos + 6 <= end {
        let kind = &bytes[pos..pos + 4];
        let small = u16::from_le_bytes([bytes[pos + 4], bytes[pos + 5]]) as usize;
        let size = size_override.take().unwrap_or(small);
        let start = pos + 6;
        let stop = start + size;
        if stop > end {
            return Err("a field of the header goes past the end of the record".into());
        }
        let data = &bytes[start..stop];
        match kind {
            b"XXXX" if data.len() == 4 => size_override = Some(u32_at(data, 0) as usize),
            b"MAST" => {
                let text = data.split(|b| *b == 0).next().unwrap_or(&[]);
                masters.push(latin1(text).to_lowercase());
            }
            _ => {}
        }
        pos = stop;
    }

    Ok(PluginInfo {
        name: file_name.to_lowercase(),
        masters,
        is_master: flags & FLAG_MASTER != 0 || file_name.to_lowercase().ends_with(".esm"),
        is_light: flags & FLAG_LIGHT != 0 || file_name.to_lowercase().ends_with(".esl"),
    })
}

fn u32_at(bytes: &[u8], pos: usize) -> u32 {
    u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
}

/// Plugin names use a Windows code page. Each byte maps to one character
/// here, which is correct for the ASCII names that almost all plugins use.
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn field(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = kind.to_vec();
        out.extend_from_slice(&(data.len() as u16).to_le_bytes());
        out.extend_from_slice(data);
        out
    }

    /// Build a plugin header with the given masters.
    pub(crate) fn plugin(masters: &[&str], flags: u32, header_size: usize) -> Vec<u8> {
        let mut data = field(b"HEDR", &[0u8; 12]);
        data.extend(field(b"CNAM", b"author\0"));
        for m in masters {
            let mut z = m.as_bytes().to_vec();
            z.push(0);
            data.extend(field(b"MAST", &z));
            data.extend(field(b"DATA", &[0u8; 8]));
        }
        let mut out = b"TES4".to_vec();
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.resize(header_size, 0);
        out.extend(data);
        out.extend_from_slice(b"GRUP");
        out
    }

    #[test]
    fn reads_masters_from_a_skyrim_header() {
        let bytes = plugin(&["Skyrim.esm", "Update.esm"], 0, 24);
        let info = parse_header("MyMod.esp", &bytes).unwrap();
        assert_eq!(info.name, "mymod.esp");
        assert_eq!(info.masters, ["skyrim.esm", "update.esm"]);
        assert!(!info.is_master);
        assert!(!info.is_light);
    }

    #[test]
    fn reads_an_oblivion_header() {
        let bytes = plugin(&["Oblivion.esm"], FLAG_MASTER, 20);
        let info = parse_header("a.esp", &bytes).unwrap();
        assert_eq!(info.masters, ["oblivion.esm"]);
        assert!(info.is_master);
    }

    #[test]
    fn reads_flags_and_extensions() {
        let light = parse_header("x.esp", &plugin(&[], FLAG_LIGHT, 24)).unwrap();
        assert!(light.is_light);
        let esm = parse_header("x.esm", &plugin(&[], 0, 24)).unwrap();
        assert!(esm.is_master);
    }

    #[test]
    fn rejects_other_data() {
        assert!(parse_header("x.esp", b"short").is_err());
        assert!(parse_header("x.esp", &[0u8; 64]).is_err());
        let mut tes3 = vec![0u8; 64];
        tes3[..4].copy_from_slice(b"TES3");
        assert!(
            parse_header("x.esp", &tes3)
                .unwrap_err()
                .contains("Morrowind")
        );
    }

    #[test]
    fn rejects_a_truncated_header() {
        let bytes = plugin(&["a.esm"], 0, 24);
        assert!(parse_header("x.esp", &bytes[..30]).is_err());
    }
}

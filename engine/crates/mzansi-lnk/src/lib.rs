//! Bounded parsing of Windows Shell Link (`.lnk`) files.
//!
//! Mzansi OS installer discovery scans Start Menu `.lnk` files created inside
//! an application prefix. Only the metadata needed for registration is
//! decoded (display name, relative path, working directory, arguments, icon
//! location). The parser validates the Shell Link header and every length
//! before reading, skips the optional ID list / LinkInfo blocks safely and
//! never allocates from untrusted sizes beyond the input length.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

use serde::Serialize;

/// Header size mandated by the Shell Link binary format.
const HEADER_SIZE: usize = 0x4C;
/// CLSID `00021401-0000-0000-C000-000000000046` in on-disk byte order.
const LINK_CLSID: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];

const FLAG_HAS_LINK_TARGET_ID_LIST: u32 = 0x0000_0001;
const FLAG_HAS_LINK_INFO: u32 = 0x0000_0002;
const FLAG_HAS_NAME: u32 = 0x0000_0004;
const FLAG_HAS_RELATIVE_PATH: u32 = 0x0000_0008;
const FLAG_HAS_WORKING_DIR: u32 = 0x0000_0010;
const FLAG_HAS_ARGUMENTS: u32 = 0x0000_0020;
const FLAG_HAS_ICON_LOCATION: u32 = 0x0000_0040;
const FLAG_IS_UNICODE: u32 = 0x0000_0080;

/// Errors returned while parsing a `.lnk` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LnkError {
    /// File is shorter than the 76-byte header.
    TooSmall,
    /// Header size field or CLSID does not match the Shell Link format.
    BadHeader,
    /// A length-prefixed block extends past the end of the file.
    Truncated(&'static str),
}

impl std::fmt::Display for LnkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooSmall => write!(f, "file is too small to be a shell link"),
            Self::BadHeader => write!(f, "not a Windows shell link (.lnk) file"),
            Self::Truncated(what) => write!(f, "truncated shell link structure: {what}"),
        }
    }
}

impl std::error::Error for LnkError {}

/// Metadata extracted from a `.lnk` file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LnkInfo {
    /// NAME_STRING (usually the installer-generated display name).
    pub name: String,
    /// RELATIVE_PATH string.
    pub relative_path: String,
    /// WORKING_DIR string.
    pub working_dir: String,
    /// COMMAND_LINE_ARGUMENTS string.
    pub arguments: String,
    /// ICON_LOCATION string.
    pub icon_location: String,
    /// Whether string data is stored as UTF-16LE.
    pub unicode: bool,
    /// Raw LinkFlags value.
    pub flags: u32,
    /// Whether a LinkTargetIDList block was present.
    pub has_id_list: bool,
    /// Whether a LinkInfo block was present.
    pub has_link_info: bool,
}

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_string(data: &[u8], cursor: &mut usize, unicode: bool) -> Result<String, LnkError> {
    let count = usize::from(u16_at(data, *cursor).ok_or(LnkError::Truncated("string count"))?);
    *cursor += 2;
    let byte_count = if unicode {
        count
            .checked_mul(2)
            .ok_or(LnkError::Truncated("string data"))?
    } else {
        count
    };
    let end = cursor
        .checked_add(byte_count)
        .ok_or(LnkError::Truncated("string data"))?;
    let bytes = data
        .get(*cursor..end)
        .ok_or(LnkError::Truncated("string data"))?;
    *cursor = end;
    let text = if unicode {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        bytes.iter().map(|&byte| char::from(byte)).collect()
    };
    Ok(text.trim_end_matches('\0').to_string())
}

/// Parse a `.lnk` file with strict bounds checking.
pub fn parse_lnk(data: &[u8]) -> Result<LnkInfo, LnkError> {
    if data.len() < HEADER_SIZE {
        return Err(LnkError::TooSmall);
    }
    if u32_at(data, 0) != Some(76) || data.get(4..20) != Some(LINK_CLSID.as_slice()) {
        return Err(LnkError::BadHeader);
    }
    let flags = u32_at(data, 0x14).ok_or(LnkError::BadHeader)?;
    let unicode = flags & FLAG_IS_UNICODE != 0;
    let mut cursor = HEADER_SIZE;

    let has_id_list = flags & FLAG_HAS_LINK_TARGET_ID_LIST != 0;
    if has_id_list {
        let size = usize::from(u16_at(data, cursor).ok_or(LnkError::Truncated("id list size"))?);
        cursor = cursor
            .checked_add(2)
            .and_then(|value| value.checked_add(size))
            .ok_or(LnkError::Truncated("id list"))?;
        if cursor > data.len() {
            return Err(LnkError::Truncated("id list"));
        }
    }
    let has_link_info = flags & FLAG_HAS_LINK_INFO != 0;
    if has_link_info {
        let size =
            usize::try_from(u32_at(data, cursor).ok_or(LnkError::Truncated("link info size"))?)
                .map_err(|_| LnkError::Truncated("link info"))?;
        if size < 4 {
            return Err(LnkError::Truncated("link info"));
        }
        cursor = cursor
            .checked_add(size)
            .ok_or(LnkError::Truncated("link info"))?;
        if cursor > data.len() {
            return Err(LnkError::Truncated("link info"));
        }
    }
    // Extra data (tracker, console, etc.) follows the string data; only the
    // strings are needed here, so parse them in format order and stop.
    let mut info = LnkInfo {
        unicode,
        flags,
        has_id_list,
        has_link_info,
        ..LnkInfo::default()
    };
    if flags & FLAG_HAS_NAME != 0 {
        info.name = read_string(data, &mut cursor, unicode)?;
    }
    if flags & FLAG_HAS_RELATIVE_PATH != 0 {
        info.relative_path = read_string(data, &mut cursor, unicode)?;
    }
    if flags & FLAG_HAS_WORKING_DIR != 0 {
        info.working_dir = read_string(data, &mut cursor, unicode)?;
    }
    if flags & FLAG_HAS_ARGUMENTS != 0 {
        info.arguments = read_string(data, &mut cursor, unicode)?;
    }
    if flags & FLAG_HAS_ICON_LOCATION != 0 {
        info.icon_location = read_string(data, &mut cursor, unicode)?;
    }
    Ok(info)
}

/// Whether a file name has the `.lnk` extension (case-insensitive).
pub fn is_lnk_name(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    fn build_lnk(_unicode: bool, strings: &[&str], flags: u32) -> Vec<u8> {
        let mut data = vec![0_u8; HEADER_SIZE];
        data[0..4].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        data[4..20].copy_from_slice(&LINK_CLSID);
        data[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        for text in strings {
            let units: Vec<u16> = text.encode_utf16().collect();
            data.extend_from_slice(&(units.len() as u16).to_le_bytes());
            for unit in units {
                data.extend_from_slice(&unit.to_le_bytes());
            }
        }
        data
    }

    #[test]
    fn parses_unicode_strings_and_flags() {
        let flags = FLAG_HAS_NAME
            | FLAG_HAS_RELATIVE_PATH
            | FLAG_HAS_WORKING_DIR
            | FLAG_HAS_ARGUMENTS
            | FLAG_HAS_ICON_LOCATION
            | FLAG_IS_UNICODE;
        let data = build_lnk(
            true,
            &[
                "Mzansi Demo App",
                "..\\App\\demo.exe",
                "C:\\App",
                "--silent",
                "C:\\App\\app.ico",
            ],
            flags,
        );
        let info = parse_lnk(&data).expect("valid lnk");
        assert!(info.unicode);
        assert!(!info.has_id_list);
        assert_eq!(info.name, "Mzansi Demo App");
        assert_eq!(info.relative_path, "..\\App\\demo.exe");
        assert_eq!(info.working_dir, "C:\\App");
        assert_eq!(info.arguments, "--silent");
        assert_eq!(info.icon_location, "C:\\App\\app.ico");
        assert!(is_lnk_name("Start Menu/Mzansi Demo.LNK"));
        assert!(!is_lnk_name("demo.exe"));
    }

    #[test]
    fn parses_ansi_strings_and_skips_idlist_and_linkinfo() {
        let mut data = vec![0_u8; HEADER_SIZE];
        let flags =
            FLAG_HAS_LINK_TARGET_ID_LIST | FLAG_HAS_LINK_INFO | FLAG_HAS_NAME | FLAG_HAS_ARGUMENTS;
        data[0..4].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        data[4..20].copy_from_slice(&LINK_CLSID);
        data[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        // ID list: 6 bytes of payload after the size field.
        data.extend_from_slice(&6_u16.to_le_bytes());
        data.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
        // LinkInfo: 12 bytes including its own size field.
        data.extend_from_slice(&12_u32.to_le_bytes());
        data.extend_from_slice(&[0_u8; 8]);
        // ANSI strings: name then arguments.
        data.extend_from_slice(&4_u16.to_le_bytes());
        data.extend_from_slice(b"Demo");
        data.extend_from_slice(&3_u16.to_le_bytes());
        data.extend_from_slice(b"/c\0");
        let info = parse_lnk(&data).expect("valid ansi lnk");
        assert!(!info.unicode);
        assert!(info.has_id_list && info.has_link_info);
        assert_eq!(info.name, "Demo");
        assert_eq!(info.arguments, "/c");
        assert!(info.relative_path.is_empty());
    }

    #[test]
    fn rejects_malformed_inputs_without_panicking() {
        assert_eq!(parse_lnk(&[]), Err(LnkError::TooSmall));
        let mut bad = build_lnk(true, &["Name"], FLAG_HAS_NAME | FLAG_IS_UNICODE);
        bad[4] ^= 0xff;
        assert_eq!(parse_lnk(&bad), Err(LnkError::BadHeader));
        let mut bad = build_lnk(true, &["Name"], FLAG_HAS_NAME | FLAG_IS_UNICODE);
        bad[0] = 0;
        assert_eq!(parse_lnk(&bad), Err(LnkError::BadHeader));
        // String count larger than remaining data.
        let mut bad = build_lnk(true, &["Name"], FLAG_HAS_NAME | FLAG_IS_UNICODE);
        bad[HEADER_SIZE..HEADER_SIZE + 2].copy_from_slice(&500_u16.to_le_bytes());
        assert!(matches!(parse_lnk(&bad), Err(LnkError::Truncated(_))));
        // ID list size out of range.
        let mut bad = build_lnk(
            true,
            &["Name"],
            FLAG_HAS_LINK_TARGET_ID_LIST | FLAG_HAS_NAME | FLAG_IS_UNICODE,
        );
        bad[HEADER_SIZE..HEADER_SIZE + 2].copy_from_slice(&60000_u16.to_le_bytes());
        assert!(matches!(parse_lnk(&bad), Err(LnkError::Truncated(_))));
        // Every prefix of a valid file fails cleanly, never panics.
        let full = build_lnk(
            true,
            &["Mzansi", "rel.exe"],
            FLAG_HAS_NAME | FLAG_HAS_RELATIVE_PATH | FLAG_IS_UNICODE,
        );
        for length in 0..full.len() {
            let result = std::panic::catch_unwind(|| parse_lnk(&full[..length]));
            assert!(result.is_ok(), "panicked at length {length}");
            if length < full.len() {
                assert!(
                    result.unwrap().is_err(),
                    "prefix {length} unexpectedly parsed"
                );
            }
        }
    }
}

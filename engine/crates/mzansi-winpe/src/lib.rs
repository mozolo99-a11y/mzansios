//! Bounded PE/COFF inspection used by the M4 installer pipeline.
//!
//! This crate is pure safe Rust with no external parsers. It never allocates
//! based on untrusted lengths, never indexes slices without checking bounds and
//! caps the number of sections it inspects. All errors are explicit; malformed
//! input produces `Err`, never a panic.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

use serde::Serialize;

/// Maximum number of section headers the PE specification allows.
pub const MAX_SECTIONS: usize = 96;
/// Maximum size of a PE header area we are willing to inspect.
const MAX_HEADER_SPAN: usize = 16 * 1024 * 1024;

/// Errors returned while parsing a PE image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeError {
    /// Input is shorter than the DOS header.
    TooSmall,
    /// The `MZ` DOS signature is missing.
    BadDosMagic,
    /// The `e_lfanew` pointer is outside the input or points to bad data.
    BadPeOffset(u32),
    /// The `PE\0\0` signature is missing at `e_lfanew`.
    BadPeSignature,
    /// A structure described by the headers extends past the end of the input.
    Truncated(&'static str),
    /// The COFF header declares an implausible number of sections.
    TooManySections(u16),
    /// The optional header magic is not PE32 (`0x10b`) or PE32+ (`0x20b`).
    UnsupportedOptionalMagic(u16),
    /// The optional header itself is truncated.
    TruncatedOptionalHeader,
    /// A section table entry is malformed.
    BadSectionTable,
}

impl std::fmt::Display for PeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooSmall => write!(f, "file is too small to be a PE image"),
            Self::BadDosMagic => write!(f, "missing MZ DOS signature"),
            Self::BadPeOffset(offset) => write!(f, "invalid PE header offset {offset:#x}"),
            Self::BadPeSignature => write!(f, "missing PE signature"),
            Self::Truncated(what) => write!(f, "truncated PE structure: {what}"),
            Self::TooManySections(count) => write!(f, "too many sections: {count}"),
            Self::UnsupportedOptionalMagic(magic) => {
                write!(f, "unsupported optional header magic {magic:#x}")
            }
            Self::TruncatedOptionalHeader => write!(f, "truncated optional header"),
            Self::BadSectionTable => write!(f, "malformed section table"),
        }
    }
}

impl std::error::Error for PeError {}

/// COFF machine / target architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Architecture {
    /// 32-bit x86 (`IMAGE_FILE_MACHINE_I386`).
    X86,
    /// 64-bit x86-64 (`IMAGE_FILE_MACHINE_AMD64`).
    X64,
    /// 64-bit ARM (`IMAGE_FILE_MACHINE_ARM64`).
    Arm64,
    /// 32-bit ARM (`IMAGE_FILE_MACHINE_ARMNT`).
    Arm,
    /// Itanium (legacy).
    Ia64,
    /// Unknown or unsupported machine value.
    Unknown(u16),
}

impl Architecture {
    /// Map a COFF machine value.
    pub const fn from_machine(machine: u16) -> Self {
        match machine {
            0x014c => Self::X86,
            0x8664 => Self::X64,
            0xaa64 => Self::Arm64,
            0x01c4 => Self::Arm,
            0x0200 => Self::Ia64,
            other => Self::Unknown(other),
        }
    }

    /// Stable lower-case identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::X86 => "x86",
            Self::X64 => "x64",
            Self::Arm64 => "arm64",
            Self::Arm => "arm",
            Self::Ia64 => "ia64",
            Self::Unknown(_) => "unknown",
        }
    }
}

/// PE subsystem (where the entry point runs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Subsystem {
    /// Native kernel-mode driver / subsystem.
    Native,
    /// Windows graphical application.
    WindowsGui,
    /// Windows console application.
    WindowsCui,
    /// Native Windows service.
    WindowsService,
    /// Any other subsystem value.
    Other(u16),
}

impl Subsystem {
    /// Map a subsystem value from the optional header.
    pub const fn from_raw(value: u16) -> Self {
        match value {
            1 => Self::Native,
            2 => Self::WindowsGui,
            3 => Self::WindowsCui,
            4 => Self::WindowsService,
            other => Self::Other(other),
        }
    }
}

/// One entry of the PE attribute certificate table (WIN_CERTIFICATE).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WinCertificate {
    /// Total entry length in bytes (including the 8-byte header).
    pub length: u32,
    /// WIN_CERT_REVISION value (`0x0100` legacy, `0x0200` current).
    pub revision: u16,
    /// WIN_CERT_TYPE value (`0x0001` X.509, `0x0002` PKCS#7 SignedData).
    pub certificate_type: u16,
    /// Whether this entry carries a PKCS#7 SignedData blob (Authenticode).
    pub is_pkcs7_signed_data: bool,
}

/// One section header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SectionInfo {
    /// Section name (up to 8 ASCII bytes).
    pub name: String,
    /// Virtual size in memory.
    pub virtual_size: u32,
    /// Size of the raw data in the file.
    pub raw_size: u32,
    /// Raw data file offset.
    pub raw_pointer: u32,
    /// Section characteristics bitmask.
    pub characteristics: u32,
}

/// Installer family guessed from bounded content markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstallerHint {
    /// NSIS (Nullsoft Scriptable Install System) marker found.
    Nsis,
    /// Inno Setup marker found.
    InnoSetup,
    /// InstallShield marker found.
    InstallShield,
    /// WiX Burn bundle marker found.
    WixBurn,
    /// Windows Installer database (OLE compound file with an MSI header).
    Msi,
    /// A PE image without a recognised installer marker.
    GenericPe,
    /// Not a PE or MSI file.
    Unknown,
}

/// Classification of an untrusted file before any execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileClassification {
    /// Installer family hint.
    pub installer_hint: InstallerHint,
    /// Parsed PE details when the file is a PE image.
    pub pe: Option<PeInfo>,
    /// Whether the file starts with the Microsoft Installer / OLE magic.
    pub is_ole_compound: bool,
}

/// Parsed details of a PE32/PE32+ image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PeInfo {
    /// COFF machine.
    pub machine: Architecture,
    /// Whether this is a DLL (IMAGE_FILE_DLL) rather than an executable.
    pub is_dll: bool,
    /// Whether this is a driver (IMAGE_FILE_SYSTEM).
    pub is_system: bool,
    /// Whether the optional header is PE32+ (64-bit).
    pub is_pe32_plus: bool,
    /// Entry point subsystem.
    pub subsystem: Subsystem,
    /// Whether a CLR runtime header data directory is present (.NET).
    pub has_clr_header: bool,
    /// Whether an Authenticode certificate table directory is present (not yet verified).
    pub has_certificate_table: bool,
    /// File offset and size of the attribute certificate table, when present.
    pub certificate_table: Option<(u32, u32)>,
    /// Section headers in table order.
    pub sections: Vec<SectionInfo>,
    /// COFF timestamp field.
    pub timestamp: u32,
    /// Optional header checksum field.
    pub checksum: u32,
    /// Size of the image when loaded into memory.
    pub size_of_image: u32,
    /// Preferred load address.
    pub image_base: u64,
    /// Entry point RVA.
    pub entry_point_rva: u32,
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u64(data: &[u8], offset: usize) -> Option<u64> {
    let bytes = data.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

/// Parse a PE image with strict bounds checks.
pub fn parse_pe(data: &[u8]) -> Result<PeInfo, PeError> {
    if data.len() < 64 {
        return Err(PeError::TooSmall);
    }
    if data.get(0..2) != Some(b"MZ") {
        return Err(PeError::BadDosMagic);
    }
    let pe_offset = read_u32(data, 0x3c).ok_or(PeError::TooSmall)?;
    let pe_offset_usize =
        usize::try_from(pe_offset).map_err(|_| PeError::BadPeOffset(pe_offset))?;
    if !(0x40..=MAX_HEADER_SPAN).contains(&pe_offset_usize) {
        return Err(PeError::BadPeOffset(pe_offset));
    }
    let pe_end = pe_offset_usize
        .checked_add(24)
        .ok_or(PeError::BadPeOffset(pe_offset))?;
    if pe_end > data.len() {
        return Err(PeError::BadPeOffset(pe_offset));
    }
    if data.get(pe_offset_usize..pe_offset_usize + 4) != Some(b"PE\0\0") {
        return Err(PeError::BadPeSignature);
    }

    let coff = pe_offset_usize + 4;
    let machine_raw = read_u16(data, coff).ok_or(PeError::BadPeSignature)?;
    let section_count = read_u16(data, coff + 2).ok_or(PeError::BadPeSignature)?;
    let timestamp = read_u32(data, coff + 4).ok_or(PeError::BadPeSignature)?;
    let optional_size = read_u16(data, coff + 16).ok_or(PeError::BadPeSignature)?;
    let characteristics = read_u16(data, coff + 18).ok_or(PeError::BadPeSignature)?;

    let section_count_usize = usize::from(section_count);
    if section_count_usize > MAX_SECTIONS {
        return Err(PeError::TooManySections(section_count));
    }
    let optional_offset = coff + 20;
    let optional_size_usize = usize::from(optional_size);
    let optional_end = optional_offset
        .checked_add(optional_size_usize)
        .ok_or(PeError::TruncatedOptionalHeader)?;
    if optional_size_usize < 2 || optional_end > data.len() {
        return Err(PeError::TruncatedOptionalHeader);
    }
    let magic = read_u16(data, optional_offset).ok_or(PeError::TruncatedOptionalHeader)?;
    let is_pe32_plus = match magic {
        0x10b => false,
        0x20b => true,
        other => return Err(PeError::UnsupportedOptionalMagic(other)),
    };
    let minimum_optional = if is_pe32_plus { 112 } else { 96 };
    if optional_size_usize < minimum_optional {
        return Err(PeError::TruncatedOptionalHeader);
    }

    let entry_point_rva =
        read_u32(data, optional_offset + 16).ok_or(PeError::TruncatedOptionalHeader)?;
    let image_base = if is_pe32_plus {
        read_u64(data, optional_offset + 24).ok_or(PeError::TruncatedOptionalHeader)?
    } else {
        u64::from(read_u32(data, optional_offset + 28).ok_or(PeError::TruncatedOptionalHeader)?)
    };
    let subsystem_raw =
        read_u16(data, optional_offset + 68).ok_or(PeError::TruncatedOptionalHeader)?;
    let size_of_image =
        read_u32(data, optional_offset + 56).ok_or(PeError::TruncatedOptionalHeader)?;
    let checksum = read_u32(data, optional_offset + 64).ok_or(PeError::TruncatedOptionalHeader)?;
    let number_of_rva_and_sizes =
        read_u32(data, optional_offset + if is_pe32_plus { 108 } else { 92 })
            .ok_or(PeError::TruncatedOptionalHeader)?;
    let directory_count = usize::try_from(number_of_rva_and_sizes)
        .unwrap_or(0)
        .min(16);
    let directory_offset = optional_offset + if is_pe32_plus { 112 } else { 96 };

    let mut has_clr_header = false;
    let mut certificate_table = None;
    for index in 0..directory_count {
        let entry = directory_offset + index * 8;
        if entry + 8 > optional_end {
            break;
        }
        let Some(virtual_address) = read_u32(data, entry) else {
            break;
        };
        let Some(size) = read_u32(data, entry + 4) else {
            break;
        };
        if virtual_address == 0 || size == 0 {
            continue;
        }
        match index {
            4 => {
                // Attribute certificate table: VirtualAddress is a file offset.
                certificate_table = Some((virtual_address, size));
            }
            14 => has_clr_header = true,
            _ => {}
        }
    }
    let has_certificate_table = certificate_table.is_some();

    let section_table = optional_end;
    let section_table_end = section_table
        .checked_add(
            section_count_usize
                .checked_mul(40)
                .ok_or(PeError::BadSectionTable)?,
        )
        .ok_or(PeError::BadSectionTable)?;
    if section_table_end > data.len() {
        return Err(PeError::Truncated("section table"));
    }
    let mut sections = Vec::with_capacity(section_count_usize);
    for index in 0..section_count_usize {
        let base = section_table + index * 40;
        let raw_name = data.get(base..base + 8).ok_or(PeError::BadSectionTable)?;
        let name_len = raw_name.iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&raw_name[..name_len]).into_owned();
        sections.push(SectionInfo {
            name,
            virtual_size: read_u32(data, base + 8).ok_or(PeError::BadSectionTable)?,
            raw_size: read_u32(data, base + 16).ok_or(PeError::BadSectionTable)?,
            raw_pointer: read_u32(data, base + 20).ok_or(PeError::BadSectionTable)?,
            characteristics: read_u32(data, base + 36).ok_or(PeError::BadSectionTable)?,
        });
    }

    Ok(PeInfo {
        machine: Architecture::from_machine(machine_raw),
        is_dll: characteristics & 0x2000 != 0,
        is_system: characteristics & 0x1000 != 0,
        is_pe32_plus,
        subsystem: Subsystem::from_raw(subsystem_raw),
        has_clr_header,
        has_certificate_table,
        certificate_table,
        sections,
        timestamp,
        checksum,
        size_of_image,
        image_base,
        entry_point_rva,
    })
}

/// Parse the WIN_CERTIFICATE entries of the attribute certificate table.
///
/// This only decodes the outer table structure (bounded, at most 32 entries);
/// the PKCS#7 payload is not parsed or cryptographically verified here.
pub fn parse_certificate_table(data: &[u8], pe: &PeInfo) -> Result<Vec<WinCertificate>, PeError> {
    let Some((offset, size)) = pe.certificate_table else {
        return Ok(Vec::new());
    };
    let start = usize::try_from(offset).map_err(|_| PeError::Truncated("certificate table"))?;
    let size = usize::try_from(size).map_err(|_| PeError::Truncated("certificate table"))?;
    if size == 0 {
        return Ok(Vec::new());
    }
    let end = start
        .checked_add(size)
        .ok_or(PeError::Truncated("certificate table"))?;
    let table = data
        .get(start..end)
        .ok_or(PeError::Truncated("certificate table"))?;
    let mut entries = Vec::new();
    let mut cursor = 0_usize;
    while cursor + 8 <= table.len() && entries.len() < 32 {
        let length = read_u32(table, cursor).ok_or(PeError::Truncated("certificate entry"))?;
        if length == 0 {
            break; // zero padding after the last entry
        }
        let length_usize =
            usize::try_from(length).map_err(|_| PeError::Truncated("certificate entry"))?;
        if length_usize < 8
            || cursor
                .checked_add(length_usize)
                .is_none_or(|entry_end| entry_end > table.len())
        {
            return Err(PeError::Truncated("certificate entry"));
        }
        let revision =
            read_u16(table, cursor + 4).ok_or(PeError::Truncated("certificate entry"))?;
        let certificate_type =
            read_u16(table, cursor + 6).ok_or(PeError::Truncated("certificate entry"))?;
        entries.push(WinCertificate {
            length,
            revision,
            certificate_type,
            is_pkcs7_signed_data: certificate_type == 0x0002,
        });
        // WIN_CERTIFICATE entries are padded to 8-byte boundaries.
        let advance = length_usize
            .checked_add(7)
            .map(|value| value & !7)
            .ok_or(PeError::Truncated("certificate entry"))?;
        cursor = cursor
            .checked_add(advance.max(8))
            .ok_or(PeError::Truncated("certificate entry"))?;
    }
    Ok(entries)
}

fn contains_ascii(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn contains_ascii_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|window| {
        window
            .iter()
            .zip(needle)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

/// Classify an untrusted file using bounded content inspection only. The file
/// is never executed and no parser is allowed to allocate based on file data.
pub fn classify_file(data: &[u8]) -> FileClassification {
    const OLE_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    let is_ole_compound = data.len() >= 8 && data[..8] == OLE_MAGIC;
    if is_ole_compound {
        // Windows Installer databases are OLE compound files; full MSI stream
        // validation is performed by the dedicated MSI inspector.
        return FileClassification {
            installer_hint: InstallerHint::Msi,
            pe: None,
            is_ole_compound,
        };
    }
    match parse_pe(data) {
        Ok(pe) => {
            let hint = if contains_ascii(data, b"Nullsoft.NSIS")
                || contains_ascii(data, b"NullsoftInst")
            {
                InstallerHint::Nsis
            } else if contains_ascii(data, b"Inno Setup")
                || contains_ascii_ignore_case(data, b"InnoSetup")
            {
                InstallerHint::InnoSetup
            } else if contains_ascii(data, b"InstallShield") {
                InstallerHint::InstallShield
            } else if contains_ascii(data, b".wixburn") || contains_ascii(data, b"WixBundle") {
                InstallerHint::WixBurn
            } else {
                InstallerHint::GenericPe
            };
            FileClassification {
                installer_hint: hint,
                pe: Some(pe),
                is_ole_compound,
            }
        }
        Err(_) => FileClassification {
            installer_hint: InstallerHint::Unknown,
            pe: None,
            is_ole_compound,
        },
    }
}

/// Build the summary fields expected by the compatibility and installer UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallerSummary {
    /// Installer family hint.
    pub installer_hint: InstallerHint,
    /// Architecture string (`x86`, `x64`, `arm64`, `unknown`) or `"any"` for MSI.
    pub architecture: String,
    /// Whether the installer is a 64-bit PE32+ image (MSI reports false).
    pub is_pe32_plus: bool,
    /// Whether the installer is a .NET/CLR image.
    pub requires_dotnet: bool,
    /// Whether an Authenticode certificate table is present (presence only).
    pub has_certificate_table: bool,
    /// File size in bytes.
    pub file_size: u64,
}

/// Produce a summary suitable for the installer inspection response.
pub fn summarize(data: &[u8]) -> InstallerSummary {
    let classification = classify_file(data);
    match classification.pe {
        Some(pe) => InstallerSummary {
            installer_hint: classification.installer_hint,
            architecture: pe.machine.as_str().to_string(),
            is_pe32_plus: pe.is_pe32_plus,
            requires_dotnet: pe.has_clr_header,
            has_certificate_table: pe.has_certificate_table,
            file_size: data.len() as u64,
        },
        None => InstallerSummary {
            installer_hint: classification.installer_hint,
            architecture: if classification.installer_hint == InstallerHint::Msi {
                "any".to_string()
            } else {
                "unknown".to_string()
            },
            is_pe32_plus: false,
            requires_dotnet: false,
            has_certificate_table: false,
            file_size: data.len() as u64,
        },
    }
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    fn build_pe(
        machine: u16,
        pe32_plus: bool,
        subsystem: u16,
        with_clr: bool,
        with_cert: bool,
        markers: &[u8],
    ) -> Vec<u8> {
        let pe_offset = 0x80_usize;
        let optional_size: usize = if pe32_plus { 240 } else { 224 };
        let section_count = 2_u16;
        let mut data = vec![0u8; pe_offset + 24 + optional_size + section_count as usize * 40];
        data[0..2].copy_from_slice(b"MZ");
        data[0x3c..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
        data[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
        let coff = pe_offset + 4;
        data[coff..coff + 2].copy_from_slice(&machine.to_le_bytes());
        data[coff + 2..coff + 4].copy_from_slice(&section_count.to_le_bytes());
        data[coff + 4..coff + 8].copy_from_slice(&0x6500_0001_u32.to_le_bytes());
        data[coff + 16..coff + 18].copy_from_slice(&(optional_size as u16).to_le_bytes());
        data[coff + 18..coff + 20].copy_from_slice(&0x0022_u16.to_le_bytes()); // EXECUTABLE_IMAGE | LARGE_ADDRESS_AWARE
        let opt = coff + 20;
        data[opt..opt + 2]
            .copy_from_slice(&(if pe32_plus { 0x20b_u16 } else { 0x10b_u16 }).to_le_bytes());
        data[opt + 16..opt + 20].copy_from_slice(&0x1000_u32.to_le_bytes());
        if pe32_plus {
            data[opt + 24..opt + 32].copy_from_slice(&0x1_4000_0000_u64.to_le_bytes());
        } else {
            data[opt + 28..opt + 32].copy_from_slice(&0x0040_0000_u32.to_le_bytes());
        }
        data[opt + 56..opt + 60].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
        data[opt + 64..opt + 68].copy_from_slice(&0xDEAD_BEEF_u32.to_le_bytes());
        data[opt + 68..opt + 70].copy_from_slice(&subsystem.to_le_bytes());
        let (num_dirs_off, dirs_off) = if pe32_plus { (108, 112) } else { (92, 96) };
        data[opt + num_dirs_off..opt + num_dirs_off + 4].copy_from_slice(&16_u32.to_le_bytes());
        if with_clr {
            let entry = opt + dirs_off + 14 * 8;
            data[entry..entry + 4].copy_from_slice(&0x4000_u32.to_le_bytes());
            data[entry + 4..entry + 8].copy_from_slice(&0x48_u32.to_le_bytes());
        }
        if with_cert {
            let entry = opt + dirs_off + 4 * 8;
            let cert_offset = (data.len() + 64) as u32;
            data[entry..entry + 4].copy_from_slice(&cert_offset.to_le_bytes());
            data[entry + 4..entry + 8].copy_from_slice(&128_u32.to_le_bytes());
        }
        let section_table = opt + optional_size;
        data[section_table..section_table + 5].copy_from_slice(b".text");
        data[section_table + 8..section_table + 12].copy_from_slice(&0x2000_u32.to_le_bytes());
        data[section_table + 16..section_table + 20].copy_from_slice(&0x400_u32.to_le_bytes());
        data[section_table + 20..section_table + 24].copy_from_slice(&0x400_u32.to_le_bytes());
        data[section_table + 36..section_table + 40]
            .copy_from_slice(&0x6000_0020_u32.to_le_bytes());
        let second = section_table + 40;
        data[second..second + 5].copy_from_slice(b".rsrc");
        data[second + 36..second + 40].copy_from_slice(&0x4000_0040_u32.to_le_bytes());
        data.extend_from_slice(markers);
        data
    }

    #[test]
    fn parses_pe32_plus_amd64_gui_installer() {
        let data = build_pe(0x8664, true, 2, false, true, b"NullsoftInst");
        let pe = parse_pe(&data).expect("valid PE");
        assert_eq!(pe.machine, Architecture::X64);
        assert_eq!(pe.machine.as_str(), "x64");
        assert!(pe.is_pe32_plus);
        assert!(!pe.is_dll);
        assert_eq!(pe.subsystem, Subsystem::WindowsGui);
        assert!(!pe.has_clr_header);
        assert!(pe.has_certificate_table);
        let (offset, size) = pe.certificate_table.expect("cert table");
        assert_eq!(size, 128);
        assert_eq!(offset as usize, data.len() - b"NullsoftInst".len() + 64);
        assert_eq!(pe.timestamp, 0x6500_0001);
        assert_eq!(pe.checksum, 0xDEAD_BEEF);
        assert_eq!(pe.size_of_image, 0x0001_0000);
        assert_eq!(pe.image_base, 0x1_4000_0000);
        assert_eq!(pe.entry_point_rva, 0x1000);
        assert_eq!(pe.sections.len(), 2);
        assert_eq!(pe.sections[0].name, ".text");
        assert_eq!(pe.sections[0].raw_size, 0x400);
        assert_eq!(pe.sections[1].name, ".rsrc");
        assert_eq!(pe.sections[1].characteristics, 0x4000_0040);

        let classification = classify_file(&data);
        assert_eq!(classification.installer_hint, InstallerHint::Nsis);
        let summary = summarize(&data);
        assert_eq!(summary.architecture, "x64");
        assert_eq!(summary.installer_hint, InstallerHint::Nsis);
        assert!(summary.is_pe32_plus);
        assert!(summary.has_certificate_table);
        assert_eq!(summary.file_size, data.len() as u64);
    }

    #[test]
    fn parses_pe32_x86_dotnet_console() {
        let data = build_pe(0x014c, false, 3, true, false, b"");
        let pe = parse_pe(&data).expect("valid PE32");
        assert_eq!(pe.machine, Architecture::X86);
        assert!(!pe.is_pe32_plus);
        assert_eq!(pe.subsystem, Subsystem::WindowsCui);
        assert!(pe.has_clr_header);
        assert!(!pe.has_certificate_table);
        assert_eq!(pe.image_base, 0x0040_0000);
        let summary = summarize(&data);
        assert!(summary.requires_dotnet);
        assert_eq!(summary.architecture, "x86");
        assert_eq!(
            classify_file(&data).installer_hint,
            InstallerHint::GenericPe
        );
    }

    #[test]
    fn detects_installer_markers_and_msi() {
        assert_eq!(
            classify_file(&build_pe(
                0x8664,
                true,
                2,
                false,
                false,
                b"Inno Setup Setup Data"
            ))
            .installer_hint,
            InstallerHint::InnoSetup
        );
        assert_eq!(
            classify_file(&build_pe(
                0x8664,
                true,
                2,
                false,
                false,
                b"InstallShield Setup Launcher"
            ))
            .installer_hint,
            InstallerHint::InstallShield
        );
        assert_eq!(
            classify_file(&build_pe(0x8664, true, 2, false, false, b".wixburn bundle"))
                .installer_hint,
            InstallerHint::WixBurn
        );

        let mut msi = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
        msi.extend_from_slice(b"\0\0\0\0msi payload");
        let classification = classify_file(&msi);
        assert_eq!(classification.installer_hint, InstallerHint::Msi);
        assert!(classification.is_ole_compound);
        assert!(classification.pe.is_none());
        let summary = summarize(&msi);
        assert_eq!(summary.architecture, "any");
        assert_eq!(summary.installer_hint, InstallerHint::Msi);

        let unknown = classify_file(b"plain text, not an installer");
        assert_eq!(unknown.installer_hint, InstallerHint::Unknown);
        assert!(!unknown.is_ole_compound);
        assert!(unknown.pe.is_none());
    }

    #[test]
    fn parses_attribute_certificate_table_entries() {
        let mut data = build_pe(0x8664, true, 2, false, true, b"");
        let pe = parse_pe(&data).expect("PE with certificate directory");
        let (offset, size) = pe.certificate_table.expect("certificate table");
        assert_eq!(offset as usize, data.len() + 64);
        assert_eq!(size, 128);
        data.extend_from_slice(&[0_u8; 64]); // reach the declared certificate offset
        let mut table = [0_u8; 128];
        // Entry 1: PKCS#7 SignedData, length 48, revision 0x0200, type 0x0002.
        table[0..4].copy_from_slice(&48_u32.to_le_bytes());
        table[4..6].copy_from_slice(&0x0200_u16.to_le_bytes());
        table[6..8].copy_from_slice(&0x0002_u16.to_le_bytes());
        // Entry 2 at offset 48: X.509, length 16, revision 0x0100, type 0x0001.
        table[48..52].copy_from_slice(&16_u32.to_le_bytes());
        table[52..54].copy_from_slice(&0x0100_u16.to_le_bytes());
        table[54..56].copy_from_slice(&0x0001_u16.to_le_bytes());
        data.extend_from_slice(&table);
        let entries = parse_certificate_table(&data, &pe).expect("certificate entries");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].length, 48);
        assert_eq!(entries[0].revision, 0x0200);
        assert!(entries[0].is_pkcs7_signed_data);
        assert_eq!(entries[1].length, 16);
        assert!(!entries[1].is_pkcs7_signed_data);

        // A truncated certificate table or malformed entry length fails cleanly.
        let short = &data[..data.len() - 16];
        assert!(matches!(
            parse_certificate_table(short, &pe),
            Err(PeError::Truncated(_))
        ));
        let mut bad = data.clone();
        let table_start = offset as usize;
        bad[table_start..table_start + 4].copy_from_slice(&4_u32.to_le_bytes());
        assert!(matches!(
            parse_certificate_table(&bad, &pe),
            Err(PeError::Truncated(_))
        ));

        // Signed-less images return an empty list.
        let unsigned = build_pe(0x8664, true, 2, false, false, b"");
        let unsigned_pe = parse_pe(&unsigned).unwrap();
        assert!(
            parse_certificate_table(&unsigned, &unsigned_pe)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn rejects_malformed_headers_without_panicking() {
        assert_eq!(parse_pe(&[]), Err(PeError::TooSmall));
        assert_eq!(
            parse_pe(b"not a pe file at all, definitely too small"),
            Err(PeError::TooSmall)
        );
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        data[0] = b'X';
        assert_eq!(parse_pe(&data), Err(PeError::BadDosMagic));
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        data[0x3c..0x40].copy_from_slice(&0x7fff_fff0_u32.to_le_bytes());
        assert!(matches!(parse_pe(&data), Err(PeError::BadPeOffset(_))));
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        data[0x3c..0x40].copy_from_slice(&0x10_u32.to_le_bytes());
        assert!(matches!(parse_pe(&data), Err(PeError::BadPeOffset(_))));
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        data[0x80] = b'X';
        assert_eq!(parse_pe(&data), Err(PeError::BadPeSignature));
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        let coff = 0x84;
        data[coff + 2..coff + 4].copy_from_slice(&500_u16.to_le_bytes());
        assert_eq!(parse_pe(&data), Err(PeError::TooManySections(500)));
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        let opt = coff + 20;
        data[opt..opt + 2].copy_from_slice(&0x999_u16.to_le_bytes());
        assert_eq!(
            parse_pe(&data),
            Err(PeError::UnsupportedOptionalMagic(0x999))
        );
        let mut data = build_pe(0x8664, true, 2, false, false, b"");
        data[coff + 16..coff + 18].copy_from_slice(&0_u16.to_le_bytes());
        assert_eq!(parse_pe(&data), Err(PeError::TruncatedOptionalHeader));
    }

    #[test]
    fn every_truncation_prefix_fails_cleanly() {
        let full = build_pe(0x8664, true, 2, true, true, b"NullsoftInst");
        // The headers end at 0x80 (DOS stub/PE offset) + 24 + 240 (PE32+ optional) + 2*40 (sections).
        let header_end = 0x80 + 24 + 240 + 2 * 40;
        for length in 0..full.len() {
            let result = std::panic::catch_unwind(|| parse_pe(&full[..length]));
            assert!(
                result.is_ok(),
                "parser panicked at truncation length {length}"
            );
            if length < header_end {
                assert!(
                    result.unwrap().is_err(),
                    "truncated image at {length} unexpectedly parsed"
                );
            }
        }
        // Headers alone (without section data or overlay) are still a valid header parse.
        assert!(parse_pe(&full[..header_end]).is_ok());
        // Single-byte corruptions must never panic either.
        for index in 0..full.len().min(1024) {
            let mut mutated = full.clone();
            mutated[index] ^= 0xff;
            let _ = classify_file(&mutated);
        }
    }
}

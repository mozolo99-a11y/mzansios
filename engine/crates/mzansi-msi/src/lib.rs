//! Bounded Windows Installer (MSI) database inspection.
//!
//! An MSI package is an OLE compound file (CFBF) containing database streams
//! and a `\x05SummaryInformation` property set. This crate reads just enough of
//! the container, with strict bounds and cycle protection, to classify a file
//! as an MSI package and extract its summary metadata (product/publisher
//! strings, template/platform and revision). It never executes anything and
//! never trusts lengths from the file.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

use std::collections::HashSet;

use serde::Serialize;

const OLE_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const FREESECT: u32 = 0xFFFF_FFFF;
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const MAX_DIR_ENTRIES: usize = 16_384;
const MAX_CHAIN_SECTORS: usize = 1 << 20;

/// Errors returned by the MSI inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MsiError {
    /// File is too small or lacks the OLE signature.
    NotOle,
    /// The compound file header is malformed.
    BadHeader(&'static str),
    /// A sector chain is corrupt, out of bounds or cyclic.
    BadChain(&'static str),
    /// A directory entry is malformed.
    BadDirectory,
    /// The requested stream does not exist.
    StreamNotFound,
    /// The summary information stream is malformed.
    BadSummary(&'static str),
}

impl std::fmt::Display for MsiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotOle => write!(f, "not an OLE compound file"),
            Self::BadHeader(what) => write!(f, "malformed compound file header: {what}"),
            Self::BadChain(what) => write!(f, "corrupt sector chain: {what}"),
            Self::BadDirectory => write!(f, "malformed directory entry"),
            Self::StreamNotFound => write!(f, "stream not found"),
            Self::BadSummary(what) => write!(f, "malformed summary information: {what}"),
        }
    }
}

impl std::error::Error for MsiError {}

/// Summary metadata extracted from `\x05SummaryInformation`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MsiSummary {
    /// Document title (product name for MSI packages).
    pub title: String,
    /// Subject.
    pub subject: String,
    /// Author / manufacturer.
    pub author: String,
    /// Keywords.
    pub keywords: String,
    /// Template (often platform + language, for example `x64;1033`).
    pub template: String,
    /// Revision number (package code for MSI).
    pub revision: String,
    /// Last saved by / application name.
    pub last_saved_by: String,
    /// Creating application name when recorded.
    pub app_name: String,
}

/// Result of inspecting a compound file as a potential MSI package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MsiInfo {
    /// Whether the container looks like a Windows Installer database.
    pub is_msi: bool,
    /// Stream names found in the root storage.
    pub streams: Vec<String>,
    /// Summary metadata when the summary stream exists and parses.
    pub summary: MsiSummary,
    /// Best product display name: for MSI databases the summary title is often
    /// the generic "Installation Database" and the subject holds the product.
    pub product_name: String,
    /// Architecture hint derived from the template (`x64`, `x86`, `arm64`, `any`).
    pub architecture: String,
}

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn u64_at(data: &[u8], offset: usize) -> Option<u64> {
    let bytes = data.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

struct CompoundFile<'a> {
    data: &'a [u8],
    sector_size: usize,
    mini_sector_size: usize,
    mini_cutoff: usize,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    entries: Vec<DirEntry>,
}

#[derive(Debug, Clone)]
struct DirEntry {
    name: String,
    kind: u8,
    start_sector: u32,
    size: u64,
}

impl<'a> CompoundFile<'a> {
    fn parse(data: &'a [u8]) -> Result<Self, MsiError> {
        if data.len() < 512 || data.get(..8) != Some(OLE_MAGIC.as_slice()) {
            return Err(MsiError::NotOle);
        }
        if u16_at(data, 0x1c) != Some(0xFFFE) {
            return Err(MsiError::BadHeader("byte order"));
        }
        let major = u16_at(data, 0x1a).ok_or(MsiError::BadHeader("version"))?;
        let sector_shift = u16_at(data, 0x1e).ok_or(MsiError::BadHeader("sector shift"))?;
        let mini_shift = u16_at(data, 0x20).ok_or(MsiError::BadHeader("mini sector shift"))?;
        let sector_size = 1usize
            .checked_shl(u32::from(sector_shift))
            .ok_or(MsiError::BadHeader("sector size"))?;
        let mini_sector_size = 1usize
            .checked_shl(u32::from(mini_shift))
            .ok_or(MsiError::BadHeader("mini sector size"))?;
        if !(512..=65536).contains(&sector_size) || major != 3 && major != 4 {
            return Err(MsiError::BadHeader("unsupported sector size or version"));
        }
        let num_fat_sectors = u32_at(data, 0x2c).ok_or(MsiError::BadHeader("fat count"))?;
        let first_dir_sector = u32_at(data, 0x30).ok_or(MsiError::BadHeader("directory sector"))?;
        let mini_cutoff = u32_at(data, 0x38).ok_or(MsiError::BadHeader("mini cutoff"))? as usize;
        let first_mini_fat_sector = u32_at(data, 0x3c).ok_or(MsiError::BadHeader("mini fat"))?;
        let num_mini_fat_sectors =
            u32_at(data, 0x40).ok_or(MsiError::BadHeader("mini fat count"))?;
        let first_difat_sector = u32_at(data, 0x44).ok_or(MsiError::BadHeader("difat"))?;
        let num_difat_sectors = u32_at(data, 0x48).ok_or(MsiError::BadHeader("difat count"))?;

        // Collect FAT sector locations from the 109 header DIFAT slots and the DIFAT chain.
        let mut fat_sectors: Vec<u32> = Vec::new();
        for index in 0..109 {
            let value = u32_at(data, 0x4c + index * 4).ok_or(MsiError::BadHeader("difat entry"))?;
            if value == FREESECT || value == ENDOFCHAIN {
                break;
            }
            fat_sectors.push(value);
        }
        let mut difat_sector = first_difat_sector;
        let mut difat_seen = HashSet::new();
        let max_difat = usize::try_from(num_difat_sectors)
            .unwrap_or(0)
            .min(MAX_CHAIN_SECTORS);
        for _ in 0..max_difat {
            if difat_sector == ENDOFCHAIN || difat_sector == FREESECT {
                break;
            }
            if !difat_seen.insert(difat_sector) {
                return Err(MsiError::BadChain("difat loop"));
            }
            let start = Self::sector_offset(difat_sector, sector_size)
                .ok_or(MsiError::BadChain("difat sector out of range"))?;
            let slots = sector_size / 4 - 1;
            for index in 0..slots {
                let value =
                    u32_at(data, start + index * 4).ok_or(MsiError::BadChain("difat entry"))?;
                if value != FREESECT && value != ENDOFCHAIN {
                    fat_sectors.push(value);
                }
            }
            difat_sector =
                u32_at(data, start + slots * 4).ok_or(MsiError::BadChain("difat next"))?;
        }
        let fat_sector_count = usize::try_from(num_fat_sectors)
            .unwrap_or(0)
            .min(fat_sectors.len());
        if fat_sector_count == 0 {
            return Err(MsiError::BadHeader("no FAT sectors"));
        }
        let mut fat: Vec<u32> = Vec::with_capacity(fat_sector_count * (sector_size / 4));
        for &sector in fat_sectors.iter().take(fat_sector_count) {
            let start = Self::sector_offset(sector, sector_size)
                .ok_or(MsiError::BadChain("fat sector out of range"))?;
            let end = start
                .checked_add(sector_size)
                .ok_or(MsiError::BadChain("fat sector overflow"))?;
            let bytes = data
                .get(start..end)
                .ok_or(MsiError::BadChain("fat sector truncated"))?;
            for chunk in bytes.chunks_exact(4) {
                fat.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
        }

        let dir_bytes =
            Self::read_chain(data, &fat, first_dir_sector, sector_size, None, "directory")?;
        if dir_bytes.len() % 128 != 0 {
            return Err(MsiError::BadDirectory);
        }
        let mut entries = Vec::new();
        for chunk in dir_bytes.chunks_exact(128).take(MAX_DIR_ENTRIES) {
            let name_len = u16_at(chunk, 0x40).unwrap_or(0) as usize;
            let kind = chunk.get(0x42).copied().unwrap_or(0);
            if kind == 0 || !(2..=64).contains(&name_len) {
                entries.push(DirEntry {
                    name: String::new(),
                    kind,
                    start_sector: 0,
                    size: 0,
                });
                continue;
            }
            let mut units = Vec::with_capacity(name_len / 2);
            for pair in chunk[..name_len.min(64)].chunks_exact(2) {
                let unit = u16::from_le_bytes([pair[0], pair[1]]);
                if unit != 0 {
                    units.push(unit);
                }
            }
            let name = String::from_utf16_lossy(&units);
            entries.push(DirEntry {
                name,
                kind,
                start_sector: u32_at(chunk, 0x74).unwrap_or(ENDOFCHAIN),
                size: u64_at(chunk, 0x78).unwrap_or(0),
            });
        }

        let mut mini_fat = Vec::new();
        let mini_fat_count = usize::try_from(num_mini_fat_sectors)
            .unwrap_or(0)
            .min(MAX_CHAIN_SECTORS);
        let mut mini_sector = first_mini_fat_sector;
        let mut seen_mini = HashSet::new();
        for _ in 0..mini_fat_count {
            if mini_sector == ENDOFCHAIN || mini_sector == FREESECT {
                break;
            }
            if !seen_mini.insert(mini_sector) {
                return Err(MsiError::BadChain("mini fat loop"));
            }
            let start = Self::sector_offset(mini_sector, sector_size)
                .ok_or(MsiError::BadChain("mini fat sector out of range"))?;
            let end = start
                .checked_add(sector_size)
                .ok_or(MsiError::BadChain("mini fat overflow"))?;
            let bytes = data
                .get(start..end)
                .ok_or(MsiError::BadChain("mini fat truncated"))?;
            for chunk in bytes.chunks_exact(4) {
                mini_fat.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
            mini_sector = fat
                .get(usize::try_from(mini_sector).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(ENDOFCHAIN);
        }

        Ok(Self {
            data,
            sector_size,
            mini_sector_size,
            mini_cutoff,
            fat,
            mini_fat,
            entries,
        })
    }

    fn sector_offset(sector: u32, sector_size: usize) -> Option<usize> {
        let index = usize::try_from(sector).ok()?;
        index.checked_add(1)?.checked_mul(sector_size)
    }

    fn read_chain(
        data: &[u8],
        fat: &[u32],
        start: u32,
        sector_size: usize,
        expected_size: Option<usize>,
        what: &'static str,
    ) -> Result<Vec<u8>, MsiError> {
        let mut out = Vec::new();
        let mut sector = start;
        let mut seen = HashSet::new();
        let max_sectors = expected_size
            .map_or(MAX_CHAIN_SECTORS, |size| {
                size.div_ceil(sector_size).saturating_add(1)
            })
            .min(MAX_CHAIN_SECTORS);
        while sector != ENDOFCHAIN && sector != FREESECT && out.len() / sector_size < max_sectors {
            if !seen.insert(sector) {
                return Err(MsiError::BadChain(what));
            }
            let start_offset =
                Self::sector_offset(sector, sector_size).ok_or(MsiError::BadChain(what))?;
            let end_offset = start_offset
                .checked_add(sector_size)
                .ok_or(MsiError::BadChain(what))?;
            let bytes = data
                .get(start_offset..end_offset)
                .ok_or(MsiError::BadChain(what))?;
            out.extend_from_slice(bytes);
            let next = fat
                .get(usize::try_from(sector).unwrap_or(usize::MAX))
                .copied()
                .ok_or(MsiError::BadChain(what))?;
            sector = next;
        }
        if let Some(size) = expected_size {
            if out.len() < size {
                return Err(MsiError::BadChain(what));
            }
            out.truncate(size);
        }
        Ok(out)
    }

    /// Read a stream by name. MSI databases store all streams directly in the
    /// root storage; the flat directory listing is scanned (bounded by
    /// `MAX_DIR_ENTRIES`) instead of walking the red-black sibling tree.
    fn read_stream(&self, name: &str) -> Result<Option<Vec<u8>>, MsiError> {
        let Some(root) = self.entries.iter().find(|entry| entry.kind == 5) else {
            return Err(MsiError::BadDirectory);
        };
        let Some(entry) = self
            .entries
            .iter()
            .find(|entry| entry.kind == 2 && entry.name == name)
        else {
            return Ok(None);
        };
        let size =
            usize::try_from(entry.size).map_err(|_| MsiError::BadChain("stream too large"))?;
        if size > self.data.len().saturating_mul(4).max(1 << 20) {
            return Err(MsiError::BadChain("declared stream size exceeds file"));
        }
        if size < self.mini_cutoff && !self.mini_fat.is_empty() {
            let root_data = Self::read_chain(
                self.data,
                &self.fat,
                root.start_sector,
                self.sector_size,
                Some(usize::try_from(root.size).unwrap_or(0)),
                "mini stream container",
            )?;
            let mut out = Vec::with_capacity(size);
            let mut sector = entry.start_sector;
            let mut seen = HashSet::new();
            while sector != ENDOFCHAIN && sector != FREESECT && out.len() < size {
                if !seen.insert(sector) {
                    return Err(MsiError::BadChain("mini stream loop"));
                }
                let start = usize::try_from(sector)
                    .ok()
                    .and_then(|s| s.checked_mul(self.mini_sector_size))
                    .ok_or(MsiError::BadChain("mini sector"))?;
                let end = start
                    .checked_add(self.mini_sector_size)
                    .ok_or(MsiError::BadChain("mini sector"))?;
                let bytes = root_data
                    .get(start..end)
                    .ok_or(MsiError::BadChain("mini sector out of range"))?;
                out.extend_from_slice(bytes);
                sector = self
                    .mini_fat
                    .get(usize::try_from(sector).unwrap_or(usize::MAX))
                    .copied()
                    .ok_or(MsiError::BadChain("mini fat"))?;
            }
            if out.len() < size {
                return Err(MsiError::BadChain("mini stream truncated"));
            }
            out.truncate(size);
            return Ok(Some(out));
        }
        let bytes = Self::read_chain(
            self.data,
            &self.fat,
            entry.start_sector,
            self.sector_size,
            Some(size),
            "stream",
        )?;
        Ok(Some(bytes))
    }
}

fn decode_lpstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn decode_lpwstr(bytes: &[u8]) -> String {
    let mut units = Vec::new();
    for pair in bytes.chunks_exact(2) {
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    String::from_utf16_lossy(&units)
}

/// Parse the `\x05SummaryInformation` property set stream (bounded).
fn parse_summary(data: &[u8]) -> Result<MsiSummary, MsiError> {
    if data.len() < 48 || u16_at(data, 0) != Some(0xFFFE) {
        return Err(MsiError::BadSummary("header"));
    }
    let set_count = u32_at(data, 24).ok_or(MsiError::BadSummary("set count"))?;
    if set_count == 0 {
        return Err(MsiError::BadSummary("no property sets"));
    }
    let section_offset =
        usize::try_from(u32_at(data, 44).ok_or(MsiError::BadSummary("section offset"))?)
            .map_err(|_| MsiError::BadSummary("section offset"))?;
    let section = data
        .get(section_offset..)
        .ok_or(MsiError::BadSummary("section out of range"))?;
    let size = usize::try_from(u32_at(section, 0).ok_or(MsiError::BadSummary("section size"))?)
        .map_err(|_| MsiError::BadSummary("section size"))?;
    if size < 8 || size > section.len() {
        return Err(MsiError::BadSummary("section size out of range"));
    }
    let section = &section[..size];
    let count = u32_at(section, 4).ok_or(MsiError::BadSummary("property count"))?;
    let mut summary = MsiSummary::default();
    let mut index = 0_usize;
    while index < usize::try_from(count).unwrap_or(0).min(256) {
        let entry = 8 + index * 8;
        let Some(id) = u32_at(section, entry) else {
            break;
        };
        let Some(offset) = u32_at(section, entry + 4) else {
            break;
        };
        index += 1;
        let Some(offset) = usize::try_from(offset).ok() else {
            continue;
        };
        let Some(value) = section.get(offset..) else {
            continue;
        };
        let Some(vtype) = u32_at(value, 0) else {
            continue;
        };
        let text = match vtype {
            // VT_LPSTR
            30 => {
                let len = usize::try_from(u32_at(value, 4).unwrap_or(0))
                    .unwrap_or(0)
                    .min(value.len().saturating_sub(8));
                decode_lpstr(&value[8..8 + len])
            }
            // VT_LPWSTR
            31 => {
                let chars = usize::try_from(u32_at(value, 4).unwrap_or(0))
                    .unwrap_or(0)
                    .min(value.len().saturating_sub(8) / 2);
                decode_lpwstr(&value[8..8 + chars * 2])
            }
            // VT_I4 / VT_UI4
            3 | 19 => u32_at(value, 4).map(|v| v.to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        if text.is_empty() {
            continue;
        }
        match id {
            2 => summary.title = text,
            3 => summary.subject = text,
            4 => summary.author = text,
            5 => summary.keywords = text,
            7 => summary.template = text,
            8 => summary.last_saved_by = text,
            9 => summary.revision = text,
            18 => summary.app_name = text,
            _ => {}
        }
    }
    Ok(summary)
}

fn architecture_from_template(template: &str) -> String {
    let lower = template.to_ascii_lowercase();
    if lower.contains("x64") || lower.contains("amd64") || lower.contains("intel64") {
        "x64".to_string()
    } else if lower.contains("arm64") {
        "arm64".to_string()
    } else if lower.contains("intel") || lower.contains("x86") {
        "x86".to_string()
    } else {
        "any".to_string()
    }
}

/// Inspect a file as a potential MSI package.
pub fn parse_msi(data: &[u8]) -> Result<MsiInfo, MsiError> {
    let compound = CompoundFile::parse(data)?;
    let streams: Vec<String> = compound
        .entries
        .iter()
        .filter(|entry| entry.kind == 2 && !entry.name.is_empty())
        .map(|entry| entry.name.clone())
        .collect();
    let summary = match compound.read_stream("\u{5}SummaryInformation")? {
        Some(bytes) => parse_summary(&bytes).unwrap_or_default(),
        None => MsiSummary::default(),
    };
    // A Windows Installer database is identified by its database streams
    // (`!_StringPool`/`_Tables`, when exposed by the writer) or by a SummaryInformation
    // stream whose template carries a platform/language pair and whose revision is a
    // package-code GUID with an installer creator/title signature.
    let has_database_streams = streams.iter().any(|name| {
        name == "!_StringPool"
            || name.ends_with("_StringPool")
            || name == "!_StringData"
            || name == "_Tables"
            || name == "!_Tables"
    });
    let looks_like_installer_summary = summary.template.contains(';')
        && summary.revision.starts_with('{')
        && summary.revision.ends_with('}')
        && (summary.title.eq_ignore_ascii_case("Installation Database")
            || summary.app_name.to_ascii_lowercase().contains("installer")
            || summary.app_name.to_ascii_lowercase().contains("msitools")
            || summary.keywords.to_ascii_lowercase().contains("installer"));
    let is_msi = has_database_streams || looks_like_installer_summary;
    let product_name = if summary.title.eq_ignore_ascii_case("Installation Database")
        && !summary.subject.is_empty()
    {
        summary.subject.clone()
    } else {
        summary.title.clone()
    };
    let architecture = architecture_from_template(&summary.template);
    Ok(MsiInfo {
        is_msi,
        streams,
        summary,
        product_name,
        architecture,
    })
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    const SECTOR: usize = 512;
    const FATSECT: u32 = 0xFFFF_FFFD;

    fn lpstr(text: &str) -> Vec<u8> {
        let mut bytes = vec![30, 0, 0, 0];
        let data = text.as_bytes();
        bytes.extend_from_slice(&((data.len() + 1) as u32).to_le_bytes());
        bytes.extend_from_slice(data);
        bytes.push(0);
        while !bytes.len().is_multiple_of(4) {
            bytes.push(0);
        }
        bytes
    }

    fn build_summary_stream() -> Vec<u8> {
        // Header + one section with Title(2), Author(4), Template(7), Revision(9).
        let properties: Vec<(u32, Vec<u8>)> = vec![
            (2, lpstr("Mzansi Test App")),
            (4, lpstr("Mzansi Labs")),
            (7, lpstr("x64;1033")),
            (9, lpstr("{11111111-2222-3333-4444-555555555555}")),
        ];
        let count = properties.len() as u32;
        let mut section = Vec::new();
        section.extend_from_slice(&0_u32.to_le_bytes()); // size placeholder
        section.extend_from_slice(&count.to_le_bytes());
        let mut offset = 8 + properties.len() * 8;
        for (id, value) in &properties {
            section.extend_from_slice(&id.to_le_bytes());
            section.extend_from_slice(&(offset as u32).to_le_bytes());
            offset += value.len();
        }
        for (_, value) in &properties {
            section.extend_from_slice(value);
        }
        let size = section.len() as u32;
        section[0..4].copy_from_slice(&size.to_le_bytes());
        let mut stream = vec![0_u8; 48];
        stream[0..2].copy_from_slice(&0xFFFE_u16.to_le_bytes());
        stream[24..28].copy_from_slice(&1_u32.to_le_bytes());
        stream[28..44].copy_from_slice(&[1_u8; 16]); // FMTID placeholder
        stream[44..48].copy_from_slice(&48_u32.to_le_bytes());
        stream.extend_from_slice(&section);
        stream
    }

    /// Minimal CFBF writer: header, FAT, directory and stream sectors.
    fn build_cfbf(streams: &[(&str, Vec<u8>)], mini_streams: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut dir_entries: Vec<[u8; 128]> = Vec::new();
        let make_entry = |name: &str, kind: u8, start: u32, size: u64, child: u32| -> [u8; 128] {
            let mut entry = [0_u8; 128];
            let units: Vec<u16> = name.encode_utf16().collect();
            for (index, unit) in units.iter().take(31).enumerate() {
                entry[index * 2..index * 2 + 2].copy_from_slice(&unit.to_le_bytes());
            }
            entry[0x40..0x42].copy_from_slice(&(((units.len() + 1) * 2) as u16).to_le_bytes());
            entry[0x42] = kind;
            entry[0x43] = 1;
            entry[0x44..0x48].copy_from_slice(&u32::MAX.to_le_bytes());
            entry[0x48..0x4c].copy_from_slice(&u32::MAX.to_le_bytes());
            entry[0x4c..0x50].copy_from_slice(&child.to_le_bytes());
            entry[0x74..0x78].copy_from_slice(&start.to_le_bytes());
            entry[0x78..0x80].copy_from_slice(&size.to_le_bytes());
            entry
        };

        // Regular streams (>= 4096 bytes) are stored directly in FAT chains.
        let mut next_sector: u32;
        let mut stream_data_sectors: Vec<Vec<[u8; SECTOR]>> = Vec::new();
        for (_, content) in streams {
            let chunks: Vec<[u8; SECTOR]> = content
                .chunks(SECTOR)
                .map(|chunk| {
                    let mut sector = [0_u8; SECTOR];
                    sector[..chunk.len()].copy_from_slice(chunk);
                    sector
                })
                .collect();
            stream_data_sectors.push(chunks);
        }
        // Layout: 0=FAT, 1=directory, 2.. = mini stream container, then regular streams.
        let dir_sector_count = ((streams.len() + mini_streams.len() + 2).div_ceil(4)).max(1) as u32;
        let mini_container_start: u32 = 1 + dir_sector_count;
        // Mini stream container: all small streams packed contiguously in 64-byte
        // mini sectors, padded to whole 512-byte sectors.
        let mut mini_container_bytes: Vec<u8> = Vec::new();
        for (_, content) in mini_streams {
            mini_container_bytes.extend_from_slice(content);
            while !mini_container_bytes.len().is_multiple_of(64) {
                mini_container_bytes.push(0);
            }
        }
        while !mini_container_bytes.len().is_multiple_of(SECTOR) {
            mini_container_bytes.push(0);
        }
        let mini_container_count = (mini_container_bytes.len() / SECTOR) as u32;
        next_sector = mini_container_start + mini_container_count;

        dir_entries.push(make_entry(
            "Root Entry",
            5,
            if mini_container_count > 0 {
                mini_container_start
            } else {
                ENDOFCHAIN
            },
            mini_container_bytes.len() as u64,
            if streams.is_empty() && mini_streams.is_empty() {
                0xFFFF_FFFF
            } else {
                1
            },
        ));

        // Regular streams
        for ((name, content), chunks) in streams.iter().zip(stream_data_sectors.iter()) {
            let start = if chunks.is_empty() {
                ENDOFCHAIN
            } else {
                next_sector
            };
            next_sector += chunks.len() as u32;
            dir_entries.push(make_entry(
                name,
                2,
                start,
                content.len() as u64,
                0xFFFF_FFFF,
            ));
        }
        // Mini streams stored in the mini stream container, tracked in a mini FAT (sector after regular data).
        let mini_fat_sector = next_sector;
        next_sector += 1;
        let mut mini_fat: Vec<u32> = Vec::new();
        let mut mini_sector_index: u32 = 0;
        for (name, content) in mini_streams {
            let start = mini_sector_index;
            let count = content.len().div_ceil(64).max(1) as u32;
            for index in 0..count {
                mini_fat.push(if index + 1 < count {
                    mini_sector_index + 1
                } else {
                    ENDOFCHAIN
                });
                mini_sector_index += 1;
            }
            dir_entries.push(make_entry(
                name,
                2,
                start,
                content.len() as u64,
                0xFFFF_FFFF,
            ));
        }
        let total_sectors = next_sector as usize;
        // Build FAT entries for fixed regions.
        let mut full_fat: Vec<u32> = vec![FREESECT; total_sectors];
        full_fat[0] = FATSECT;
        for s in 1..=dir_sector_count {
            full_fat[s as usize] = if s < dir_sector_count {
                s + 1
            } else {
                ENDOFCHAIN
            };
        }
        for i in 0..mini_container_count {
            let s = mini_container_start + i;
            full_fat[s as usize] = if i + 1 < mini_container_count {
                s + 1
            } else {
                ENDOFCHAIN
            };
        }
        // Regular stream chains and the mini FAT sector.
        let mut cursor = mini_container_start + mini_container_count;
        for chunks in &stream_data_sectors {
            for index in 0..chunks.len() {
                full_fat[cursor as usize] = if index + 1 < chunks.len() {
                    cursor + 1
                } else {
                    ENDOFCHAIN
                };
                cursor += 1;
            }
        }
        if mini_fat_sector < total_sectors as u32 {
            full_fat[mini_fat_sector as usize] = ENDOFCHAIN;
        }

        // Header sector (sector -1) + data sectors.
        let mut out = vec![0_u8; SECTOR];
        out[..8].copy_from_slice(&OLE_MAGIC);
        out[0x18..0x1a].copy_from_slice(&0x3E_u16.to_le_bytes());
        out[0x1a..0x1c].copy_from_slice(&3_u16.to_le_bytes());
        out[0x1c..0x1e].copy_from_slice(&0xFFFE_u16.to_le_bytes());
        out[0x1e..0x20].copy_from_slice(&9_u16.to_le_bytes());
        out[0x20..0x22].copy_from_slice(&6_u16.to_le_bytes());
        out[0x2c..0x30].copy_from_slice(&1_u32.to_le_bytes());
        out[0x30..0x34].copy_from_slice(&1_u32.to_le_bytes());
        out[0x38..0x3c].copy_from_slice(&4096_u32.to_le_bytes());
        out[0x3c..0x40].copy_from_slice(&mini_fat_sector.to_le_bytes());
        out[0x40..0x44].copy_from_slice(&1_u32.to_le_bytes());
        out[0x44..0x48].copy_from_slice(&ENDOFCHAIN.to_le_bytes());
        out[0x48..0x4c].copy_from_slice(&0_u32.to_le_bytes());
        for index in 0..109 {
            let value = if index == 0 { 0_u32 } else { FREESECT };
            out[0x4c + index * 4..0x50 + index * 4].copy_from_slice(&value.to_le_bytes());
        }
        // Sector 0: FAT
        let mut fat_sector = vec![0_u8; SECTOR];
        for (index, value) in full_fat.iter().enumerate() {
            if index * 4 + 4 <= SECTOR {
                fat_sector[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        out.extend_from_slice(&fat_sector);
        // Directory sectors
        let mut dir_bytes = vec![0_u8; dir_sector_count as usize * SECTOR];
        for (index, entry) in dir_entries.iter().enumerate() {
            let start = index * 128;
            dir_bytes[start..start + 128].copy_from_slice(entry);
        }
        out.extend_from_slice(&dir_bytes);
        for chunk in mini_container_bytes.chunks(SECTOR) {
            out.extend_from_slice(chunk);
        }
        for chunks in &stream_data_sectors {
            for sector in chunks {
                out.extend_from_slice(sector);
            }
        }
        let mut mini_fat_bytes = vec![0_u8; SECTOR];
        for (index, value) in mini_fat.iter().enumerate() {
            if index * 4 + 4 <= SECTOR {
                mini_fat_bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        out.extend_from_slice(&mini_fat_bytes);
        let _ = next_sector;
        out
    }

    #[test]
    fn parses_msi_streams_and_summary_metadata() {
        let summary = build_summary_stream();
        let data = build_cfbf(
            &[
                ("!_StringPool", vec![0_u8; 5000]),
                ("_Tables", vec![1_u8; 600]),
            ],
            &[("\u{5}SummaryInformation", summary.clone())],
        );
        let info = parse_msi(&data).expect("valid compound file");
        assert!(info.is_msi);
        assert!(info.streams.iter().any(|name| name == "!_StringPool"));
        assert!(info.streams.iter().any(|name| name == "_Tables"));
        assert!(
            info.streams
                .iter()
                .any(|name| name == "\u{5}SummaryInformation")
        );
        assert_eq!(info.summary.title, "Mzansi Test App");
        assert_eq!(info.summary.author, "Mzansi Labs");
        assert_eq!(info.summary.template, "x64;1033");
        assert_eq!(
            info.summary.revision,
            "{11111111-2222-3333-4444-555555555555}"
        );
        assert_eq!(info.architecture, "x64");
    }

    #[test]
    fn regular_stream_summary_and_architectures() {
        let summary = build_summary_stream();
        let data = build_cfbf(
            &[("!_StringData", vec![0_u8; 5000])],
            &[("\u{5}SummaryInformation", summary)],
        );
        let info = parse_msi(&data).expect("valid compound file");
        assert!(info.is_msi);
        assert_eq!(info.summary.title, "Mzansi Test App");
        assert_eq!(architecture_from_template("Intel;1033"), "x86");
        assert_eq!(architecture_from_template("Arm64;1033"), "arm64");
        assert_eq!(architecture_from_template(""), "any");
    }

    #[test]
    fn compound_file_without_msi_streams_is_not_an_msi() {
        let data = build_cfbf(&[("WordDocument", vec![7_u8; 5000])], &[]);
        let info = parse_msi(&data).expect("valid compound file");
        assert!(!info.is_msi);
        assert!(info.summary.title.is_empty());
    }

    #[test]
    fn rejects_non_ole_and_corrupt_inputs() {
        assert_eq!(parse_msi(b"not an ole file"), Err(MsiError::NotOle));
        let mut data = build_cfbf(&[("!_StringPool", vec![0_u8; 5000])], &[]);
        data[0x30..0x34].copy_from_slice(&0x00FF_FFFF_u32.to_le_bytes()); // directory sector out of range
        assert!(matches!(
            parse_msi(&data),
            Err(MsiError::BadChain(_) | MsiError::BadDirectory)
        ));
        // Header truncated to every prefix must fail cleanly, never panic.
        let valid = build_cfbf(&[("!_StringPool", vec![0_u8; 5000])], &[]);
        for length in (0..valid.len()).step_by(97) {
            let result = std::panic::catch_unwind(|| parse_msi(&valid[..length]));
            assert!(result.is_ok(), "parser panicked at length {length}");
        }
    }
}

//! Aggregated installer inspection for the M4 EXE/MSI flow.
//!
//! Combines the bounded PE, MSI and compatibility inspectors into one report
//! suitable for the installer summary UI and the future `mzansi-appd`
//! `Inspect` method. The file is only read and parsed; nothing is executed.
//! Signature reporting is deliberately honest: Authenticode cryptographic
//! verification is not implemented yet, so an installer with a certificate
//! table is reported as `certificate-present-unverified`, never as verified.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

use std::path::Path;

use mzansi_compat::{
    CompatDatabase, CompatEntry, Lookup, Rating, installer_type_from_name, lookup,
};
use mzansi_msi::parse_msi;
use mzansi_winpe::{InstallerHint, classify_file, parse_certificate_table};
use serde::Serialize;
use sha2::{Digest, Sha256};

/// Signature state reported by inspection (no cryptographic verification yet).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignatureState {
    /// No certificate table is present.
    Unsigned,
    /// A certificate table is present but has not been cryptographically verified.
    CertificatePresentUnverified,
}

/// Signature summary for an inspected file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SignatureSummary {
    /// Overall state.
    pub state: SignatureState,
    /// Number of WIN_CERTIFICATE entries in the certificate table.
    pub certificate_entries: usize,
    /// Number of entries carrying PKCS#7 SignedData.
    pub pkcs7_entries: usize,
    /// Always false until Authenticode verification is implemented.
    pub cryptographically_verified: bool,
}

/// Compatibility verdict for an inspected installer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompatibilityVerdict {
    /// `tested` only when an entry with this exact hash, host and type exists.
    pub status: String,
    /// Rating identifier when tested.
    pub rating: Option<String>,
    /// Matched entry when tested.
    pub entry: Option<CompatEntry>,
}

/// Complete inspection report for one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InspectionReport {
    /// Base file name.
    pub file_name: String,
    /// File size in bytes.
    pub file_size: u64,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    /// `exe`, `msi` or `unknown`.
    pub kind: String,
    /// Installer family hint.
    pub installer_hint: InstallerHint,
    /// Detected architecture (`x86`, `x64`, `arm64`, `any`, `unknown`).
    pub architecture: String,
    /// Whether the image is PE32+ (64-bit).
    pub is_pe32_plus: bool,
    /// Whether the image declares a CLR header (.NET).
    pub requires_dotnet: bool,
    /// Signature state summary.
    pub signature: SignatureSummary,
    /// Family-specific metadata (MSI summary or PE details).
    pub metadata: serde_json::Value,
    /// Compatibility verdict.
    pub compatibility: CompatibilityVerdict,
    /// Human-readable notes shown in the installer UI.
    pub notes: Vec<String>,
}

/// Compute the lowercase hex SHA-256 of a byte slice.
pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut output = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn untested_verdict() -> CompatibilityVerdict {
    CompatibilityVerdict {
        status: "untested".to_string(),
        rating: None,
        entry: None,
    }
}

/// Inspect an in-memory installer file.
pub fn inspect_bytes(
    data: &[u8],
    file_name: &str,
    host_architecture: &str,
    runtime_id: &str,
    database: Option<&CompatDatabase>,
) -> InspectionReport {
    let base_name = Path::new(file_name).file_name().map_or_else(
        || file_name.to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let sha256 = sha256_hex(data);
    let mut notes = Vec::new();

    let classification = classify_file(data);
    let msi = if classification.is_ole_compound {
        parse_msi(data).ok()
    } else {
        None
    };

    let (kind, installer_hint, architecture, is_pe32_plus, requires_dotnet, signature, metadata) =
        if let Some(pe) = &classification.pe {
            let certificates = parse_certificate_table(data, pe).unwrap_or_default();
            let pkcs7_entries = certificates
                .iter()
                .filter(|entry| entry.is_pkcs7_signed_data)
                .count();
            let state = if pe.has_certificate_table && !certificates.is_empty() {
                SignatureState::CertificatePresentUnverified
            } else {
                SignatureState::Unsigned
            };
            if state == SignatureState::CertificatePresentUnverified {
                notes.push("An Authenticode certificate table is present but cryptographic verification is not implemented; the publisher is not shown as verified.".to_string());
            } else {
                notes.push("The installer is not digitally signed. Unsigned installers are allowed only after explicit user consent.".to_string());
            }
            if pe.has_clr_header {
                notes.push("The image declares a .NET/CLR runtime header; it may need a Wine Mono component.".to_string());
            }
            let signature = SignatureSummary {
                state,
                certificate_entries: certificates.len(),
                pkcs7_entries,
                cryptographically_verified: false,
            };
            let metadata = serde_json::json!({
                "machine": format!("{:?}", pe.machine),
                "subsystem": format!("{:?}", pe.subsystem),
                "sections": pe.sections.len(),
                "entry_point_rva": pe.entry_point_rva,
                "size_of_image": pe.size_of_image,
                "has_clr_header": pe.has_clr_header,
                "has_certificate_table": pe.has_certificate_table,
                "certificates": certificates,
            });
            (
                "exe".to_string(),
                classification.installer_hint,
                pe.machine.as_str().to_string(),
                pe.is_pe32_plus,
                pe.has_clr_header,
                signature,
                metadata,
            )
        } else if let Some(msi_info) = msi {
            if msi_info.is_msi {
                notes.push("Windows Installer database detected; installation runs through Wine msiexec inside the sandbox.".to_string());
                let metadata = serde_json::json!({
                    "product_name": msi_info.product_name,
                    "summary": msi_info.summary,
                    "streams": msi_info.streams,
                });
                (
                    "msi".to_string(),
                    InstallerHint::Msi,
                    msi_info.architecture.clone(),
                    false,
                    false,
                    SignatureSummary {
                        state: SignatureState::Unsigned,
                        certificate_entries: 0,
                        pkcs7_entries: 0,
                        cryptographically_verified: false,
                    },
                    metadata,
                )
            } else {
                notes.push("OLE compound file is not a Windows Installer database.".to_string());
                (
                    "unknown".to_string(),
                    InstallerHint::Unknown,
                    "unknown".to_string(),
                    false,
                    false,
                    SignatureSummary {
                        state: SignatureState::Unsigned,
                        certificate_entries: 0,
                        pkcs7_entries: 0,
                        cryptographically_verified: false,
                    },
                    serde_json::json!({ "streams": msi_info.streams }),
                )
            }
        } else {
            notes
                .push("The file is not a PE executable or Windows Installer database.".to_string());
            (
                "unknown".to_string(),
                InstallerHint::Unknown,
                "unknown".to_string(),
                false,
                false,
                SignatureSummary {
                    state: SignatureState::Unsigned,
                    certificate_entries: 0,
                    pkcs7_entries: 0,
                    cryptographically_verified: false,
                },
                serde_json::Value::Null,
            )
        };

    let compatibility = if kind == "exe" || kind == "msi" {
        match database {
            Some(db) => match lookup(db, host_architecture, &kind, &sha256, runtime_id) {
                Lookup::Tested(entry) if entry.rating != Rating::Untested => CompatibilityVerdict {
                    status: "tested".to_string(),
                    rating: Some(entry.rating.as_str().to_string()),
                    entry: Some(*entry),
                },
                _ => untested_verdict(),
            },
            None => untested_verdict(),
        }
    } else {
        untested_verdict()
    };
    if compatibility.status == "untested" && (kind == "exe" || kind == "msi") {
        notes.push("No recorded compatibility test matches this exact installer file, host architecture and runtime; it is shown as untested.".to_string());
    }
    // The file name extension is only a hint; content detection decides the kind.
    if kind != "unknown"
        && installer_type_from_name(&base_name).is_some_and(|extension| extension != kind)
    {
        notes.push("The file name extension does not match the detected content type.".to_string());
    }

    InspectionReport {
        file_name: base_name,
        file_size: u64::try_from(data.len()).unwrap_or(u64::MAX),
        sha256,
        kind,
        installer_hint,
        architecture,
        is_pe32_plus,
        requires_dotnet,
        signature,
        metadata,
        compatibility,
        notes,
    }
}

/// Inspect a file from disk.
pub fn inspect_path(
    path: &Path,
    host_architecture: &str,
    runtime_id: &str,
    database: Option<&CompatDatabase>,
) -> std::io::Result<InspectionReport> {
    let data = std::fs::read(path)?;
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    Ok(inspect_bytes(
        &data,
        &name,
        host_architecture,
        runtime_id,
        database,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn unknown_files_are_reported_as_unknown_without_compatibility() {
        let report = inspect_bytes(
            b"plain text, not an installer",
            "notes.txt",
            "amd64",
            "wine-10.0-amd64",
            None,
        );
        assert_eq!(report.kind, "unknown");
        assert_eq!(report.installer_hint, InstallerHint::Unknown);
        assert_eq!(report.architecture, "unknown");
        assert_eq!(report.compatibility.status, "untested");
        assert_eq!(report.signature.state, SignatureState::Unsigned);
        assert_eq!(report.sha256.len(), 64);
        assert_eq!(report.file_name, "notes.txt");
        assert_eq!(report.file_size, 28);
    }
}

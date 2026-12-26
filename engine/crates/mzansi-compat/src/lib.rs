//! Compatibility database for Windows applications (schema 1).
//!
//! A compatibility entry gets a non-`untested` rating only when it carries a
//! recorded test date, a concrete installer SHA-256, the host architecture it
//! was tested on and an evidence reference. Lookups require an exact installer
//! hash, host architecture and installer type match; anything else is reported
//! as untested/unsupported instead of being presented as compatible.

#![forbid(unsafe_code)]
#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::doc_markdown
)]

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Supported host architectures for compatibility claims.
pub const HOST_ARCHITECTURES: [&str; 2] = ["amd64", "arm64"];
/// Supported installer types.
pub const INSTALLER_TYPES: [&str; 3] = ["exe", "msi", "any"];
/// Wine compatibility ratings, best to worst, plus explicit non-ratings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rating {
    /// Runs flawlessly with no notable issues.
    Platinum,
    /// Runs well with minor issues that do not affect normal use.
    Gold,
    /// Runs with some issues that have workarounds.
    Silver,
    /// Runs with significant issues.
    Bronze,
    /// Confirmed not to work in the tested configuration.
    Unsupported,
    /// No recorded test exists; never presented as compatible.
    Untested,
}

impl Rating {
    /// Stable lower-case identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Platinum => "platinum",
            Self::Gold => "gold",
            Self::Silver => "silver",
            Self::Bronze => "bronze",
            Self::Unsupported => "unsupported",
            Self::Untested => "untested",
        }
    }

    /// Whether this rating represents a tested outcome.
    pub const fn is_tested(self) -> bool {
        !matches!(self, Self::Untested)
    }
}

/// One compatibility record. Every field has an explicit meaning; unknown
/// values are rejected during validation rather than guessed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompatEntry {
    /// Application display name.
    pub application_name: String,
    /// Publisher as observed in the installer metadata.
    pub publisher: String,
    /// Application/installer version.
    pub version: String,
    /// Application architecture (`x86`, `x64`, `arm64`, `any`).
    pub architecture: String,
    /// Installer type (`exe`, `msi` or `any`).
    pub installer_type: String,
    /// Wine version used for the test.
    pub wine_version: String,
    /// Runtime identifier from the signed runtime catalogue.
    pub runtime_id: String,
    /// Supporting components used (for example `wine-mono`).
    #[serde(default)]
    pub required_components: Vec<String>,
    /// Known problems observed during testing.
    #[serde(default)]
    pub known_problems: Vec<String>,
    /// Whether a real test was recorded.
    pub tested: bool,
    /// Compatibility rating (a non-untested rating requires a recorded test).
    pub rating: Rating,
    /// Installation instructions or notes.
    #[serde(default)]
    pub installation_instructions: String,
    /// Test date (YYYY-MM-DD) when tested.
    #[serde(default)]
    pub test_date: String,
    /// Host architecture the test ran on (`amd64` or `arm64`).
    pub host_architecture: String,
    /// SHA-256 of the exact installer file that was tested (64 lowercase hex).
    pub installer_sha256: String,
    /// Evidence reference (recording, log bundle or test report id).
    #[serde(default)]
    pub evidence: String,
}

/// Signed database document (signature is detached over the JSON bytes; the
/// package and its detached signature are distributed by the signed repository).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompatDatabase {
    /// Schema version (currently 1).
    pub schema: u32,
    /// Generation date (YYYY-MM-DD).
    pub generated_at: String,
    /// Compatibility entries.
    pub entries: Vec<CompatEntry>,
}

/// Canonical lowercase installer type derived from a file name.
pub fn installer_type_from_name(name: &str) -> Option<&'static str> {
    let extension = std::path::Path::new(name)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    match extension.as_str() {
        "exe" => Some("exe"),
        "msi" => Some("msi"),
        _ => None,
    }
}

fn is_hex_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

/// Validate database structure and the honesty rules for ratings.
pub fn validate_database(database: &CompatDatabase) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if database.schema != 1 {
        errors.push(format!("unsupported schema version {}", database.schema));
    }
    if !is_iso_date(&database.generated_at) {
        errors.push("generated_at must be a YYYY-MM-DD date".to_string());
    }
    let mut seen = BTreeSet::new();
    for (index, entry) in database.entries.iter().enumerate() {
        let label = format!("entry[{index}] ({})", entry.application_name);
        if entry.application_name.trim().is_empty() {
            errors.push(format!("{label}: application_name is empty"));
        }
        if entry.installer_type != "any"
            && !INSTALLER_TYPES.contains(&entry.installer_type.as_str())
        {
            errors.push(format!(
                "{label}: invalid installer_type '{}'",
                entry.installer_type
            ));
        }
        if !HOST_ARCHITECTURES.contains(&entry.host_architecture.as_str()) {
            errors.push(format!(
                "{label}: invalid host_architecture '{}'",
                entry.host_architecture
            ));
        }
        if !is_hex_sha256(&entry.installer_sha256) {
            errors.push(format!(
                "{label}: installer_sha256 must be 64 lowercase hex characters"
            ));
        }
        if entry.rating.is_tested() {
            if !entry.tested {
                errors.push(format!(
                    "{label}: rating {} requires tested=true",
                    entry.rating.as_str()
                ));
            }
            if !is_iso_date(&entry.test_date) {
                errors.push(format!(
                    "{label}: rating {} requires a YYYY-MM-DD test_date",
                    entry.rating.as_str()
                ));
            }
            if entry.evidence.trim().is_empty() {
                errors.push(format!(
                    "{label}: rating {} requires an evidence reference",
                    entry.rating.as_str()
                ));
            }
            if entry.wine_version.trim().is_empty() || entry.runtime_id.trim().is_empty() {
                errors.push(format!(
                    "{label}: tested entries must name the wine_version and runtime_id"
                ));
            }
        } else if entry.tested {
            errors.push(format!(
                "{label}: tested=true is inconsistent with rating untested"
            ));
        }
        // Lookup keys must be unique so results are deterministic.
        let key = (
            entry.installer_type.clone(),
            entry.host_architecture.clone(),
            entry.installer_sha256.clone(),
            entry.runtime_id.clone(),
        );
        if !seen.insert(key) {
            errors.push(format!(
                "{label}: duplicate compatibility entry for the same installer, host and runtime"
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Parse and validate a database JSON document.
pub fn parse_database(json: &[u8]) -> Result<CompatDatabase, Vec<String>> {
    let database: CompatDatabase =
        serde_json::from_slice(json).map_err(|error| vec![format!("invalid JSON: {error}")])?;
    validate_database(&database)?;
    Ok(database)
}

/// Result of a compatibility lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// A tested entry matches the exact installer hash, host and installer type.
    Tested(Box<CompatEntry>),
    /// No tested entry matches; the application must be shown as untested.
    Untested,
}

/// Look up a tested compatibility entry by exact installer hash and host facts.
pub fn lookup(
    database: &CompatDatabase,
    host_architecture: &str,
    installer_type: &str,
    installer_sha256: &str,
    runtime_id: &str,
) -> Lookup {
    let hash = installer_sha256.to_ascii_lowercase();
    for entry in &database.entries {
        let type_matches = entry.installer_type == "any" || entry.installer_type == installer_type;
        if entry.tested
            && entry.rating.is_tested()
            && entry.host_architecture == host_architecture
            && type_matches
            && entry.installer_sha256 == hash
            && (runtime_id.is_empty() || entry.runtime_id == runtime_id)
        {
            return Lookup::Tested(Box::new(entry.clone()));
        }
    }
    Lookup::Untested
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(character: char) -> String {
        std::iter::repeat_n(character, 64).collect()
    }

    fn tested_entry() -> CompatEntry {
        CompatEntry {
            application_name: "Mzansi Demo App".to_string(),
            publisher: "Mzansi OS Test Fixtures".to_string(),
            version: "1.0.0".to_string(),
            architecture: "x86".to_string(),
            installer_type: "exe".to_string(),
            wine_version: "10.0".to_string(),
            runtime_id: "wine-10.0-amd64".to_string(),
            required_components: Vec::new(),
            known_problems: Vec::new(),
            tested: true,
            rating: Rating::Gold,
            installation_instructions: "Run the installer, then launch from Mzansi Start."
                .to_string(),
            test_date: "2026-12-26".to_string(),
            host_architecture: "amd64".to_string(),
            installer_sha256: sha('a'),
            evidence: "docs/testing/evidence/m4/demo".to_string(),
        }
    }

    fn database(entries: Vec<CompatEntry>) -> CompatDatabase {
        CompatDatabase {
            schema: 1,
            generated_at: "2026-12-26".to_string(),
            entries,
        }
    }

    #[test]
    fn valid_database_passes_validation() {
        assert!(validate_database(&database(vec![tested_entry()])).is_ok());
    }

    #[test]
    fn ratings_require_evidence_date_and_hash() {
        let mut entry = tested_entry();
        entry.evidence.clear();
        assert!(validate_database(&database(vec![entry.clone()])).is_err());
        let mut entry = tested_entry();
        entry.test_date = "26/12/2026".to_string();
        assert!(validate_database(&database(vec![entry])).is_err());
        let mut entry = tested_entry();
        entry.installer_sha256 = "abc123".to_string();
        assert!(validate_database(&database(vec![entry])).is_err());
        let mut entry = tested_entry();
        entry.tested = false;
        assert!(validate_database(&database(vec![entry.clone()])).is_err());
        // Marking as untested without a test is valid.
        entry.rating = Rating::Untested;
        assert!(validate_database(&database(vec![entry])).is_ok());
        let mut entry = tested_entry();
        entry.tested = false;
        entry.rating = Rating::Untested;
        entry.evidence.clear();
        entry.test_date.clear();
        assert!(validate_database(&database(vec![entry])).is_ok());
        let mut entry = tested_entry();
        entry.host_architecture = "x86".to_string();
        assert!(validate_database(&database(vec![entry])).is_err());
    }

    #[test]
    fn duplicate_entries_are_rejected() {
        let entries = vec![tested_entry(), tested_entry()];
        let errors = validate_database(&database(entries)).expect_err("duplicates");
        assert!(errors.iter().any(|error| error.contains("duplicate")));
    }

    #[test]
    fn lookup_requires_exact_hash_host_and_type() {
        let db = database(vec![tested_entry()]);
        let hit = lookup(&db, "amd64", "exe", &sha('a'), "wine-10.0-amd64");
        assert!(
            matches!(hit, Lookup::Tested(entry) if entry.application_name == "Mzansi Demo App")
        );
        // Different hash (tampered or other build), wrong host, wrong installer type: untested.
        assert_eq!(lookup(&db, "amd64", "exe", &sha('b'), ""), Lookup::Untested);
        assert_eq!(lookup(&db, "arm64", "exe", &sha('a'), ""), Lookup::Untested);
        assert_eq!(lookup(&db, "amd64", "msi", &sha('a'), ""), Lookup::Untested);
        // Different runtime id does not match an entry pinned to another runtime.
        assert_eq!(
            lookup(&db, "amd64", "exe", &sha('a'), "wine-11.0-amd64"),
            Lookup::Untested
        );
        // Case-insensitive hex matching.
        assert!(matches!(
            lookup(&db, "amd64", "exe", &sha('A'), ""),
            Lookup::Tested(_)
        ));
    }

    #[test]
    fn untested_entries_are_never_returned_as_compatible() {
        let mut entry = tested_entry();
        entry.tested = false;
        entry.rating = Rating::Untested;
        entry.evidence.clear();
        entry.test_date.clear();
        let db = database(vec![entry]);
        assert!(validate_database(&db).is_ok());
        assert_eq!(lookup(&db, "amd64", "exe", &sha('a'), ""), Lookup::Untested);
    }

    #[test]
    fn parsing_rejects_unknown_fields_and_bad_json() {
        let json = br#"{"schema":1,"generated_at":"2026-12-26","entries":[],"extra":true}"#;
        assert!(parse_database(json).is_err());
        assert!(parse_database(b"{not json").is_err());
        let ok = br#"{"schema":1,"generated_at":"2026-12-26","entries":[]}"#;
        assert!(parse_database(ok).is_ok());
        assert_eq!(installer_type_from_name("Setup.EXE"), Some("exe"));
        assert_eq!(installer_type_from_name("demo.msi"), Some("msi"));
        assert_eq!(installer_type_from_name("notes.txt"), None);
    }
}

//! Aggregated inspection tests against the real in-project fixtures.

use mzansi_compat::{CompatDatabase, CompatEntry, Rating};
use mzansi_inspect::{CompatibilityVerdict, SignatureState, inspect_bytes};

fn fixture(name: &str) -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/m4/dist")
        .join(name);
    std::fs::read(path).ok()
}

fn database_for(sha256: &str, rating: Rating) -> CompatDatabase {
    CompatDatabase {
        schema: 1,
        generated_at: "2026-12-26".to_string(),
        entries: vec![CompatEntry {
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
            rating,
            installation_instructions: String::new(),
            test_date: "2026-12-26".to_string(),
            host_architecture: "amd64".to_string(),
            installer_sha256: sha256.to_string(),
            evidence: "docs/testing/evidence/m4/spike-notes.md".to_string(),
        }],
    }
}

#[test]
fn nsis_exe_fixture_is_inspected_as_untested_unsigned_x86_nsis() {
    let Some(data) = fixture("mzansi-demo-setup.exe") else {
        return;
    };
    let report = inspect_bytes(
        &data,
        "mzansi-demo-setup.exe",
        "amd64",
        "wine-10.0-amd64",
        None,
    );
    assert_eq!(report.kind, "exe");
    assert_eq!(report.installer_hint, mzansi_winpe::InstallerHint::Nsis);
    assert_eq!(report.architecture, "x86");
    assert!(!report.is_pe32_plus);
    assert!(!report.requires_dotnet);
    assert_eq!(report.signature.state, SignatureState::Unsigned);
    assert!(!report.signature.cryptographically_verified);
    assert_eq!(report.compatibility.status, "untested");
    assert_eq!(report.sha256, mzansi_inspect::sha256_hex(&data));
    assert!(
        report
            .notes
            .iter()
            .any(|note| note.contains("not digitally signed"))
    );
    assert!(report.notes.iter().any(|note| note.contains("untested")));
}

#[test]
fn compatibility_only_matches_exact_hash_host_and_runtime() {
    let Some(data) = fixture("mzansi-demo-setup.exe") else {
        return;
    };
    let sha = mzansi_inspect::sha256_hex(&data);
    let db = database_for(&sha, Rating::Gold);
    let report = inspect_bytes(
        &data,
        "mzansi-demo-setup.exe",
        "amd64",
        "wine-10.0-amd64",
        Some(&db),
    );
    assert_eq!(report.compatibility.status, "tested");
    assert_eq!(report.compatibility.rating.as_deref(), Some("gold"));
    assert!(matches!(
        report.compatibility,
        CompatibilityVerdict { status: _, .. }
    ));
    assert!(report.compatibility.entry.is_some());

    // Wrong host architecture or runtime never inherits the rating.
    let arm = inspect_bytes(
        &data,
        "mzansi-demo-setup.exe",
        "arm64",
        "wine-10.0-amd64",
        Some(&db),
    );
    assert_eq!(arm.compatibility.status, "untested");
    let other_runtime = inspect_bytes(
        &data,
        "mzansi-demo-setup.exe",
        "amd64",
        "wine-11.0-amd64",
        Some(&db),
    );
    assert_eq!(other_runtime.compatibility.status, "untested");
    // A database entry for a different hash must not match.
    let other_hash = database_for(&"0".repeat(64), Rating::Gold);
    let mismatch = inspect_bytes(
        &data,
        "mzansi-demo-setup.exe",
        "amd64",
        "wine-10.0-amd64",
        Some(&other_hash),
    );
    assert_eq!(mismatch.compatibility.status, "untested");
    // An extension that contradicts the content is flagged.
    let renamed = inspect_bytes(&data, "renamed.msi", "amd64", "wine-10.0-amd64", None);
    assert_eq!(renamed.kind, "exe");
    assert!(
        renamed
            .notes
            .iter()
            .any(|note| note.contains("does not match"))
    );
}

#[test]
fn wix_msi_fixture_is_inspected_with_metadata() {
    let Some(data) = fixture("mzansi-demo.msi") else {
        return;
    };
    let report = inspect_bytes(&data, "mzansi-demo.msi", "amd64", "wine-10.0-amd64", None);
    assert_eq!(report.kind, "msi");
    assert_eq!(report.installer_hint, mzansi_winpe::InstallerHint::Msi);
    assert_eq!(report.metadata["product_name"], "Mzansi Demo MSI");
    assert_eq!(
        report.metadata["summary"]["author"],
        "Mzansi OS Test Fixtures"
    );
    assert_eq!(report.metadata["summary"]["template"], "Intel;1033");
    assert_eq!(report.compatibility.status, "untested");
    assert_eq!(report.signature.state, SignatureState::Unsigned);
}

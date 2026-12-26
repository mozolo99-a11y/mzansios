//! Integration tests against the real in-project M4 fixtures built with
//! NSIS (makensis) and WiX (wixl); see scripts/build/m4-fixtures.sh.

use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> Option<Vec<u8>> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/m4/dist")
        .join(name);
    fs::read(path).ok()
}

#[test]
fn real_wix_msi_fixture_is_classified_with_metadata() {
    let Some(data) = fixture("mzansi-demo.msi") else {
        eprintln!("fixtures/m4/dist/mzansi-demo.msi not built; run scripts/build/m4-fixtures.sh");
        return;
    };
    let info = mzansi_msi::parse_msi(&data).expect("fixture must parse as an OLE compound file");
    assert!(
        info.is_msi,
        "wixl-built fixture must be classified as an MSI database"
    );
    assert_eq!(info.summary.author, "Mzansi OS Test Fixtures");
    assert_eq!(info.summary.template, "Intel;1033");
    assert!(info.summary.revision.starts_with('{') && info.summary.revision.ends_with('}'));
    assert_eq!(info.product_name, "Mzansi Demo MSI");
    assert_eq!(info.architecture, "x86");
    // MSI table and archive stream names are stored with the MSI name
    // encoding, so the raw OLE directory names are not plain text. The
    // summary stream name is plain and must be present; the container has
    // several encoded streams besides it.
    assert!(info.streams.len() >= 3, "streams: {:?}", info.streams);
    assert!(
        info.streams
            .iter()
            .any(|name| name == "\u{5}SummaryInformation")
    );
}

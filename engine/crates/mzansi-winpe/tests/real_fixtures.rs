//! Integration tests against the real in-project M4 NSIS fixture built with
//! makensis; see scripts/build/m4-fixtures.sh.

use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> Option<Vec<u8>> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/m4/dist")
        .join(name);
    fs::read(path).ok()
}

#[test]
fn real_nsis_exe_fixture_is_a_pe32_gui_installer() {
    let Some(data) = fixture("mzansi-demo-setup.exe") else {
        eprintln!(
            "fixtures/m4/dist/mzansi-demo-setup.exe not built; run scripts/build/m4-fixtures.sh"
        );
        return;
    };
    let pe = mzansi_winpe::parse_pe(&data).expect("NSIS fixture must be a valid PE image");
    assert_eq!(pe.machine, mzansi_winpe::Architecture::X86);
    assert!(!pe.is_pe32_plus);
    assert!(!pe.is_dll);
    assert_eq!(pe.subsystem, mzansi_winpe::Subsystem::WindowsGui);
    assert!(!pe.sections.is_empty());
    // The in-project fixture is unsigned: no Authenticode certificate table.
    assert!(!pe.has_certificate_table);
    // NSIS executes its script from a custom `.ndata` section; the installer
    // family hint must identify NSIS content.
    let classification = mzansi_winpe::classify_file(&data);
    assert_eq!(
        classification.installer_hint,
        mzansi_winpe::InstallerHint::Nsis
    );
    let summary = mzansi_winpe::summarize(&data);
    assert_eq!(summary.architecture, "x86");
    assert!(!summary.is_pe32_plus);
    assert!(!summary.has_certificate_table);
    assert!(!summary.requires_dotnet);
}

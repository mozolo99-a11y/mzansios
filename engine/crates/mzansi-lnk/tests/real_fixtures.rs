//! Integration test against the real Start Menu `.lnk` created by the
//! in-project NSIS installer under Wine 10 (captured as a fixture).

use std::fs;
use std::path::Path;

#[test]
fn real_wine_nsis_start_menu_shortcut_parses() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/m4/dist/mzansi-demo.lnk");
    let Ok(data) = fs::read(&path) else {
        eprintln!("fixtures/m4/dist/mzansi-demo.lnk not present; skipping");
        return;
    };
    let info = mzansi_lnk::parse_lnk(&data).expect("Wine-generated .lnk must parse");
    assert!(info.unicode);
    assert!(info.has_id_list && info.has_link_info);
    assert!(
        info.working_dir.to_ascii_lowercase().contains("mzansidemo"),
        "working_dir: {:?}",
        info.working_dir
    );
    assert!(
        info.relative_path.is_empty(),
        "flags in fixture have no RELATIVE_PATH"
    );
}

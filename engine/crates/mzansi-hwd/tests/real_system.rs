//! Smoke test against the real host roots: collection must never panic and
//! must report the running machine's basic facts.

use mzansi_hwd::inventory::{Roots, collect_inventory, profile_from_inventory};

#[test]
fn collects_real_system_without_panicking() {
    let roots = Roots::system_default();
    let inventory = collect_inventory(&roots);
    assert_eq!(inventory.schema, 1);
    assert!(!inventory.hostname.is_empty());
    assert!(!inventory.architecture.is_empty());
    assert!(!inventory.generated_at.is_empty());
    assert!(
        inventory.cpu.logical_cpus >= 1,
        "expected at least one logical CPU"
    );
    assert!(inventory.memory.total_bytes > 0, "expected non-zero memory");
    assert!(
        ["enabled", "disabled", "unsupported"].contains(&inventory.firmware.secure_boot.as_str()),
        "unexpected secure boot state: {}",
        inventory.firmware.secure_boot
    );
    let profile = profile_from_inventory(&roots, &inventory);
    assert!(["virtual-machine", "physical", "unknown"].contains(&profile.virtualization.as_str()));
    let json = serde_json::to_string(&inventory).expect("inventory serialises");
    assert!(json.contains("\"schema\":1"));
}

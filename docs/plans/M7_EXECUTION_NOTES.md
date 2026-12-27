# M7 (Security and Release Preparation, AMD64 1.0.0) — execution notes

**Status (2026-12-27):** M7 has started at the project owner's direction. **G7 is NOT met and no 1.0.0 release candidate or tag may be created.** The implementation plan explicitly orders gates: M7.5 requires G4/G6 release-blocking criteria to pass and M7.1 requires closing high security findings. Today **G4, G5 and G6 are all unmet**, `M1-Q1` is open, and physical AMD64/USB validation and production key custody do not exist in this environment. Work therefore proceeds on the M7 items that can be advanced honestly while keeping those blockers visible.

## What exists / was done in the first M7 pass

| WP | State | What was done | Remaining for G7 |
| --- | --- | --- | --- |
| M7.1 Security audit | **Started** | Initial audit report `docs/testing/M7_SECURITY_AUDIT.md`; threat-model table; static baseline checks in `docs/testing/evidence/m7/security-checks.txt` (SUID/SGID inventory, world-writable scan, secret scan, AppArmor compile, firewall defaults, license counts, key location). **Fixed A-1 (Medium):** Windows app folder grants now reject hidden directories/credentials under home (`mzansi-appd/src/service.rs` + D-Bus test, `cargo test -p mzansi-appd` passes). | Open High residual findings H-1 (`mzansi-pkgd` broad AppArmor/caps) and H-2 (`mzansi-recd` broad AppArmor/caps/network), Medium M-1 (non-interactive polkit), M-3 (no CVE scan). Need child-profile/capability remediation or formally accepted architectural mitigation, interactive polkit validation, and dependency vulnerability scan. |
| M7.2 Production signing | **Not started (blocked on key ceremony)** | ADR-0007 defines offline root, role-separated subkeys, channels and clean-keyring verification. Development key is clearly non-production: `/home/mzansi/.config/mzansi/dev-gnupg` (mode 700, outside repo/rootfs) with empty passphrase — must never be used for release. | Key ceremony in an offline/HSM environment, revocation/rotation runbooks, signed production repositories, clean-keyring verification. Cannot be improvised on the builder. |
| M7.3 CI / reproducibility / performance | **Baseline only** | Existing automation: `scripts/build/run-m1-pipeline.sh`, `verify_artifacts.py`, `tests/unit` (Python), Rust `cargo test/fmt/clippy`, VM tests (`tests/vm`), QEMU boot matrix timings (75.77/71.21/78.26 s on `2433f4d1…`). | One-command CI entry point running lint/unit/integration/image/VM checks; clean-from-empty rebuild + reproducibility comparison (`M1-Q1`); final benchmarks vs baseline with fixed VM/physical profiles; release-blocking defect triage. |
| M7.4 Legal / compliance / docs | **Started (inventory)** | Audited SBOM/license coverage on the current ISO rootfs: 1,189 installed packages; 1,174 Ubuntu packages ship `/usr/share/doc/<pkg>/copyright`; 15 Mzansi-built packages have no copyright file; repo has no `LICENSE`; SBOM entries remain `NOASSERTION`. Existing docs: ADR-0007, `docs/foundation/LICENSE_INVENTORY.md`, M3/M4/M5 recovery developer docs, user/build docs from earlier milestones. | Select project license (D10), add copyright/license files to all Mzansi packages, map package licences to SPDX in the SBOM, third-party notices, trademark review, complete user/install/recovery/hardware/release docs, compliance sign-off. |
| M7.5 Release candidate + validation | **Blocked** | — | Requires G4 EXE/MSI acceptance re-run on final candidate (licensed real third-party apps + interactive wizard), full install/recovery matrix incl. Btrfs/LUKS2/BIOS/recovery ISO (G6), physical AMD64 reference hardware (UEFI SB on/off, BIOS, graphics/network/USB/suspend/audio), USB write/boot test, tagged RC. |
| M7.6 Release + publication | **Blocked** | — | Signed 1.0.0 artifacts, clean-environment verification, stable channel publication, release notes, provenance archive. Not to be started before G7 passes. |

## Ordering and blockers

1. **Gate precedence:** M4/G4, M5/G5, M6/G6 and M1-Q1 remain open and are prerequisites for a G7 release candidate. Starting M7 does not close or skip them.
2. **Security remediation:** H-1/H-2 require design work (child profiles/capability reduction or architecture change) and regression testing of package/recovery flows; M-1 requires interactive polkit validation; M-3 requires a vulnerability scanner/CVE data source on the builder.
3. **Key custody:** production signing needs an offline machine or HSM and a recorded ceremony; no production key material may be generated on this builder or stored in the repo/ISO.
4. **Hardware validation:** no physical AMD64 reference machine, USB media or suspend/audio/graphics test rig is available here; QEMU results cannot substitute.
5. **Licensing:** D10 (project source/asset license) is a project-owner decision; G7 compliance sign-off cannot be claimed without it.

## Immediate next M7 steps (feasible here)

1. Save CI entry-point script that runs the existing unit/Rust/clippy/format/image-tool/verify checks and records results (M7.3 groundwork), without claiming clean rebuild/reproducibility.
2. Rebuild the ISO after the A-1 fix and re-run M6 install/boot + M5/M4 engine regression as feasible; keep evidence tied to the new ISO hash.
3. Design and implement AppArmor child-profile/capability reduction for `pkgd`/`recd` or record a formal accepted-risk decision; close M-1 and M-3 before any RC claim.
4. Prepare the license/notice scaffolding (copyright headers/COPYING per Mzansi package, third-party notice generation from `/usr/share/doc/*/copyright`) once the owner selects D10.

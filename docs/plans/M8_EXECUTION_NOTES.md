# M8 (ARM64) — execution notes

**Status (2026-12-27):** M8 has started at the project owner's direction with **cross-build/emulation mechanics only**. **G8 is NOT met.** The plan gates M8 behind G7 and ARM64 build/hardware resources; G7 and G4/G5/G6 remain unmet, no ARM64 rootfs/ISO/package set exists, and no physical ARM64 hardware is available here. No ARM64 release or support claim is made.

## What exists today

| Item | Location / evidence | State |
| --- | --- | --- |
| ARM64 mechanics tooling on x86_64 WSL | `docs/testing/evidence/m8/environment.txt` | `aarch64-linux-gnu-gcc` 15.2, `qemu-user`/binfmt 10.2.1 (`qemu-aarch64`; explicit `-L /usr/aarch64-linux-gnu`), `qemu-system-aarch64` 10.2.1, `qemu-efi-aarch64` 2025.11 (`QEMU_EFI.fd`) + AAVMF Secure Boot firmware, rustup 1.93.1 under `/opt` with `aarch64-unknown-linux-gnu` std |
| Rust engine ARM64 cross-build | `docs/testing/evidence/m8/aarch64-cross-build.log`, `aarch64-release-binaries.txt` | **PASS** — 9 release ELF binaries (`mzansi`, `mzansi-appd`, `mzansi-apps`, `mzansi-hwd`, `mzansi-launch`, `mzansi-pkgd`, `mzansi-recd`, `mzansi-recovery`, `mzansi-secd`) built for `aarch64-unknown-linux-gnu` (4m15s); test binaries built exit 0 |
| Rust workspace tests on ARM64 via qemu-user | `docs/testing/evidence/m8/aarch64-workspace-tests.log`, `aarch64-test-summary.log` | **PASS** — 101 passed, 0 failed, 1 ignored across 47 suites (qemu-aarch64 runner); x86-fixture `mzansi-appd` D-Bus integration test is `cfg(target_arch = "x86_64")`; new unit test `architecture_gating_is_keyed_by_host_architecture` verifies x86/x64 refusal on arm64 and arm64 support only for `arm64`/`any` |
| Native x86_64 regression | `docs/testing/evidence/m8/native-workspace-tests.log` | 102 passed, 0 failed, 1 ignored; fmt + clippy clean |
| AAVMF firmware under QEMU `virt` | `docs/testing/evidence/m8/aavmf-qemu-virt-serial.txt` | Firmware boots under TCG to `BdsDxe: No bootable option or device was found.` — **no bootable ARM64 image exists yet** |
| ARM64 rootfs/ISO/packages/desktop/installer | — | **Not started.** Qt/KF6 desktop apps, packaging, Calamares/recovery, signed ARM64 local repo and ISO build profile are amd64-only today |
| ARM64 hardware validation | — | **Blocked:** no physical ARM64 devices/UEFI hardware available |

## Work packages and gaps

- **M8.1 ARM64 build environment:** mechanics tooling + Rust cross-build/tests done on x86_64 host. Still needed: ARM64 sysroot/rootfs (e.g. `debootstrap --arch=arm64` from `ports.ubuntu.com` with qemu-user, or a native ARM64 builder), ARM64 package builds for the C++/QML desktop apps and packaging, signed ARM64 local repository, clean-build records.
- **M8.2 Generic UEFI ARM64 image:** ARM64 rootfs with Plasma/services/apps, UEFI boot chain (AAVMF Secure Boot, `BOOTAA64.EFI`/GRUB `arm64-efi`), installer/recovery images, QEMU `virt` smoke tests (TCG acceptable for mechanics only).
- **M8.3 Hardware enablement:** device classes, firmware from approved sources, physical boot/storage/GPU/Wi-Fi/Bluetooth/audio/USB/suspend validation, device profiles.
- **M8.4 Full feature validation on ARM64:** desktop, Start/Settings/Explorer/App Installer, engine services live, installer (EXT4/Btrfs/LUKS2), recovery, updates; document KVM/TCG constraints.
- **M8.5 Wine/compat research:** started at the gating level — `mzansi-appd` reports `arm64` and refuses `x86`/`x64` applications and incompatible runtimes (`default_runtime_id = null` with only an amd64 runtime). Still needed: ARM64 Windows binary fixtures, ARM64 Wine runtime (or documented absence), time-boxed x86/x64 translation evaluation, arch-keyed compat DB entries, Software Centre arch filtering.
- **M8.6 Security/performance/SBOM/licensing/signing/ARM64 release:** not started (no ARM64 artifacts; G7 prerequisites unmet).

## Immediate next steps (feasible on this builder)

1. Bootstrap a minimal ARM64 Ubuntu 26.04 sysroot/rootfs (debootstrap + qemu-user) on ext4 to verify ARM64 userland mechanics and begin building Mzansi ARM64 packages.
2. Cross-build the Qt/KF6 desktop apps against that ARM64 sysroot (or chroot), then assemble an ARM64 package set and signed local repository.
3. Create an ARM64 ISO profile (GRUB `arm64-efi`, AAVMF/AAVMF Secure Boot firmware) and attempt first QEMU `virt` boot smoke test (TCG mechanics only).
4. Add ARM64 Windows fixtures / runtime-absence tests and arch-keyed compatibility DB behaviour (M8.5).
5. Physical ARM64 hardware recruitment for M8.3/M8.4/M8.6; no G8 claim until a separate clean ARM64 build, QEMU+physical validation, signed artifacts and reports exist.

## Risks

- TCG/user-mode emulation is slow and not a substitute for physical ARM64 validation.
- Qt 6/KF6 ARM64 dev packages and cross-building complexity; desktop apps currently only build natively for amd64.
- Hardware diversity (GPU/Wi-Fi/Bluetooth/suspend) needs physical devices; none available.
- Wine on ARM64: amd64/x86 Windows binaries are not supported without a tested translation layer; the compat DB must remain architecture-keyed with no cross-arch rating reuse.

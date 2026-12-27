# M8 (ARM64) — execution notes

**Status (2026-12-27):** M8 has started at the project owner's direction with **cross-build/emulation mechanics and first ARM64 .deb packages only**. **G8 is NOT met.** The plan gates M8 behind G7 and ARM64 build/hardware resources; G7 and G4/G5/G6 remain unmet, no ARM64 ISO exists, no Mzansi ARM64 system has been booted, and no physical ARM64 hardware is available here. No ARM64 release or support claim is made.

## What exists today

| Item | Location / evidence | State |
| --- | --- | --- |
| ARM64 mechanics tooling on x86_64 WSL | `docs/testing/evidence/m8/environment.txt` | `aarch64-linux-gnu-gcc` 15.2, `qemu-user`/binfmt 10.2.1 (`qemu-aarch64`; explicit `-L /usr/aarch64-linux-gnu`), `qemu-system-aarch64` 10.2.1, `qemu-efi-aarch64` 2025.11 (`QEMU_EFI.fd`) + AAVMF Secure Boot firmware, rustup 1.93.1 under `/opt` with `aarch64-unknown-linux-gnu` std |
| Rust engine ARM64 cross-build | `docs/testing/evidence/m8/aarch64-cross-build.log`, `aarch64-release-binaries.txt` | **PASS** — 9 release ELF binaries (`mzansi`, `mzansi-appd`, `mzansi-apps`, `mzansi-hwd`, `mzansi-launch`, `mzansi-pkgd`, `mzansi-recd`, `mzansi-recovery`, `mzansi-secd`) built for `aarch64-unknown-linux-gnu` (4m15s); test binaries built exit 0 |
| Rust workspace tests on ARM64 via qemu-user | `docs/testing/evidence/m8/aarch64-workspace-tests.log`, `aarch64-test-summary.log` | **PASS** — 101 passed, 0 failed, 1 ignored across 47 suites (qemu-aarch64 runner); x86-fixture `mzansi-appd` D-Bus integration test is `cfg(target_arch = "x86_64")`; new unit test `architecture_gating_is_keyed_by_host_architecture` verifies x86/x64 refusal on arm64 and arm64 support only for `arm64`/`any` |
| Native x86_64 regression | `docs/testing/evidence/m8/native-workspace-tests.log` | 102 passed, 0 failed, 1 ignored; fmt + clippy clean |
| AAVMF firmware under QEMU `virt` | `docs/testing/evidence/m8/aavmf-qemu-virt-serial.txt` | Firmware boots under TCG to `BdsDxe: No bootable option or device was found.` — **no bootable ARM64 image exists yet** |
| ARM64 rootfs (qemu-user chroot) | `docs/testing/evidence/m8/arm64-debootstrap*.log`, `arm64-first-packages.txt` | **Bootstrapped** — debootstrap `--arch=arm64 --foreign --variant=minbase --components=main,universe resolute` from `ports.ubuntu.com` into `/home/mzansi/mzansi-build/m8/rootfs` (Ubuntu 26.04 LTS, `uname -m` = `aarch64`, `dpkg --print-architecture` = `arm64`); `debhelper` 13.31 + `dpkg-dev` installed inside via apt under qemu-user |
| First ARM64 packages built in ARM64 chroot | `docs/testing/evidence/m8/arm64-engine-build.log`, `arm64-theme-build.log`, `arm64-first-packages.txt`, `*.changes`/`*.buildinfo` | **Built (mechanics)** — `mzansi-engine` arm64 debs (`mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd`, `mzansi-cli`, `mzansi-appd`, `mzansi-recd`, all `0.1.0_arm64`) built with `dpkg-buildpackage -us -uc -b -d` inside ARM64 chroot using cross-built aarch64 release binaries via new opt-in `MZANSI_PREBUILT_RELEASE_DIR` in `packaging/mzansi-engine/debian/rules`; arm64-computed `Depends` (libc6 >= 2.39, libgcc-s1 >= 4.2); payload ELFs are `ARM aarch64`; `/usr/bin/mzansi` from `mzansi-cli_0.1.0_arm64.deb` runs in chroot → `mzansi 0.1.0`. `mzansi-theme_0.1.0_all.deb` also built in ARM64 chroot (host-rendered branding). Built `.deb`s remain under `/home/mzansi/mzansi-build/m8/rootfs/tmp/mzansi-build/` |
| All six desktop Qt/KF6 apps built for ARM64 inside ARM64 chroot | `docs/testing/evidence/m8/arm64-start-package.txt`, `arm64-qml-apps.txt`, `arm64-explorer-package.txt`, `arm64-*-build.log`, `mzansi-*_0.1.0_arm64.{changes,buildinfo}` | **Built from source (mechanics)** — `mzansi-start`, `mzansi-settings`, `mzansi-app-installer`, `mzansi-recovery`, `mzansi-hardware`, `mzansi-explorer` compiled with CMake/Ninja inside ARM64 chroot under qemu-user (Qt6 + LayerShellQt + KF6 6.24 dev packages installed from ports.ubuntu.com); payload executables are ARM aarch64, `Architecture: arm64`, arm64-computed `Depends`. 13 ARM64 `.deb`s total in `/home/mzansi/mzansi-build/m8/rootfs/tmp/mzansi-build/`. Still not built for arm64: `mzansi-calamares`/`mzansi-release`/`mzansi-testpkg` (arch all) |
| M8.5 Wine/compat research notes | `docs/testing/M8_WINE_COMPAT_RESEARCH.md` | **Started (gating only)** — architecture gating verified (`arm64` accepts only `arm64`/`any`; x86/x64 refused; `default_runtime_id = null` with only `wine-10.0-amd64` runtime; compat DB requires `host_architecture` match so no cross-arch reuse). No ARM64 Windows fixtures, no ARM64 Wine runtime (`mzansi-wine-runtime` is `Architecture: amd64`), no x86/x64 translation evaluation |
| Native amd64 rebuild after M8 packaging changes | `docs/testing/evidence/m8/native-amd64-rebuild.txt`, `native-amd64-rebuild-verify.json` | **PASS (build only)** — `run-m1-pipeline.sh --reuse-rootfs --install-packages` exit 0 (759.3 s) with modified `debian/rules` (cargo path) and `dev-repo.sh` target-exclude fix (`3a4ebd3`); new ISO `1db12d07…` (commit `3a4ebd3`, 1,189 pkgs, 2,357,800,960 bytes), `verify_artifacts.py` exit 0. VM install/boot regression has not yet been re-run on this ISO (last VM-verified ISO: `f90bbee6…`) |
| ARM64 ISO / installer / recovery / signed ARM64 repo | — | **Not started.** ARM64 ISO build profile (GRUB `arm64-efi`/AAVMF Secure Boot), installer/recovery images, ARM64 local repo signing and QEMU `virt` boot tests are not done |
| ARM64 hardware validation | — | **Blocked:** no physical ARM64 devices/UEFI hardware available |

## Work packages and gaps

- **M8.1 ARM64 build environment:** mechanics tooling, Rust cross-build/tests, ARM64 Ubuntu 26.04 rootfs via debootstrap + qemu-user chroot, first six arm64 `mzansi-engine` debs and `mzansi-theme` built inside the ARM64 chroot. Still needed: native ARM64 Rust compile (or accepted documented cross-build), ARM64 package builds for the Qt/KF6 C++/QML desktop apps and remaining packaging, signed ARM64 local repository, clean-build records.
- **M8.2 Generic UEFI ARM64 image:** ARM64 rootfs with Plasma/services/apps, UEFI boot chain (AAVMF Secure Boot, `BOOTAA64.EFI`/GRUB `arm64-efi`), installer/recovery images, QEMU `virt` smoke tests (TCG acceptable for mechanics only).
- **M8.3 Hardware enablement:** device classes, firmware from approved sources, physical boot/storage/GPU/Wi-Fi/Bluetooth/audio/USB/suspend validation, device profiles.
- **M8.4 Full feature validation on ARM64:** desktop, Start/Settings/Explorer/App Installer, engine services live, installer (EXT4/Btrfs/LUKS2), recovery, updates; document KVM/TCG constraints.
- **M8.5 Wine/compat research:** started at the gating level — `mzansi-appd` reports `arm64` and refuses `x86`/`x64` applications and incompatible runtimes (`default_runtime_id = null` with only an amd64 runtime). Still needed: ARM64 Windows binary fixtures, ARM64 Wine runtime (or documented absence), time-boxed x86/x64 translation evaluation, arch-keyed compat DB entries, Software Centre arch filtering.
- **M8.6 Security/performance/SBOM/licensing/signing/ARM64 release:** not started (no ARM64 artifacts; G7 prerequisites unmet).

## Immediate next steps (feasible on this builder)

1. ~~Bootstrap a minimal ARM64 Ubuntu 26.04 sysroot/rootfs (debootstrap + qemu-user) and begin building Mzansi ARM64 packages.~~ **Done (mechanics):** ARM64 rootfs bootstrapped; six arm64 engine debs + theme built inside the ARM64 chroot.
2. ~~Install ARM64 Qt6/KF6 dev packages and build all desktop apps for arm64.~~ **Done (mechanics):** all six desktop apps compiled from source inside the ARM64 chroot; 13 ARM64 `.deb`s total.
3. Build remaining arch-all packages in the ARM64 chroot (`mzansi-calamares`, `mzansi-release` with ARM64 dev keyring, `mzansi-testpkg`), then assemble an ARM64 package set + signed local repository (non-production dev key first; production signing blocked by M7.2).
4. Create an ARM64 ISO profile (GRUB `arm64-efi`, AAVMF/AAVMF Secure Boot firmware) and attempt first QEMU `virt` boot smoke test (TCG mechanics only).
5. Add ARM64 Windows fixtures / runtime-absence tests and arch-keyed compatibility DB tests (M8.5, see `docs/testing/M8_WINE_COMPAT_RESEARCH.md`).
6. ~~Re-run the native amd64 pipeline to verify packaging changes.~~ **Done (build):** pipeline exit 0 on new ISO `1db12d07…` (commit `3a4ebd3`); `verify_artifacts.py` exit 0. Still pending: re-run M6 install/boot + M5/M4/M3 VM regressions on `1db12d07…`.
7. Physical ARM64 hardware recruitment for M8.3/M8.4/M8.6; no G8 claim until a separate clean ARM64 build, QEMU+physical validation, signed artifacts and reports exist.

## Risks

- TCG/user-mode emulation is slow and not a substitute for physical ARM64 validation.
- Qt 6/KF6 ARM64 dev packages and cross-building complexity; desktop apps currently only build natively for amd64.
- Hardware diversity (GPU/Wi-Fi/Bluetooth/suspend) needs physical devices; none available.
- Wine on ARM64: amd64/x86 Windows binaries are not supported without a tested translation layer; the compat DB must remain architecture-keyed with no cross-arch rating reuse.

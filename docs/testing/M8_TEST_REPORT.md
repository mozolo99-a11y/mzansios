# M8 ARM64 Test Report (initial mechanics only)

**Date:** 2026-12-27  
**Status:** M8 has started at the project owner's direction with **emulation/cross-build mechanics only**. **G8 is NOT met.** G7 (and G4/G5/G6) remain unmet, no ARM64 rootfs/ISO/package set exists, no ARM64 desktop or installer has been booted, and no physical ARM64 hardware has been validated. Nothing here is an ARM64 release or compatibility claim.

## 1. Environment prepared on the x86_64 WSL builder

| Item | Value |
| --- | --- |
| Builder host | WSL2 Ubuntu 26.04, `x86_64` (Linux 6.18.58.1-microsoft-standard-WSL2) |
| Cross toolchain | `aarch64-linux-gnu-gcc` 15.2.0 (Ubuntu 15.2.0-16ubuntu1) + `g++-aarch64-linux-gnu`, `libc6-dev-arm64-cross` |
| User-mode emulation | `qemu-user` / `qemu-user-binfmt` 10.2.1; binfmt `qemu-aarch64` registered (interpreter `/usr/bin/qemu-aarch64`, flags `POF`); explicit runs use `qemu-aarch64 -L /usr/aarch64-linux-gnu` because the binfmt registration does not set an ARM64 library prefix |
| System emulation | `qemu-system-aarch64` 10.2.1 |
| ARM64 UEFI firmware | `qemu-efi-aarch64` 2025.11-3ubuntu7.4: `/usr/share/qemu-efi-aarch64/QEMU_EFI.fd` (unified) and `/usr/share/AAVMF/AAVMF_CODE.secboot.fd`, `AAVMF_VARS.fd` |
| Rust | rustup toolchain `1.93.1` installed under `/opt/rustup` + `/opt/cargo` (matches `engine/rust-toolchain.toml`) with `aarch64-unknown-linux-gnu` standard library; host toolchain `x86_64-unknown-linux-gnu` |

Evidence: `docs/testing/evidence/m8/environment.txt`.

## 2. Results

### 2.1 Rust system engine cross-build for ARM64 — PASS (mechanics)

Command (host x86_64, target `aarch64-unknown-linux-gnu`, linker `aarch64-linux-gnu-gcc`):

- `cargo build --workspace --release --target aarch64-unknown-linux-gnu` → **exit 0** (4m15s), 9 release binaries produced as `ELF 64-bit LSB pie executable, ARM aarch64`:
  `mzansi`, `mzansi-appd`, `mzansi-apps`, `mzansi-hwd`, `mzansi-launch`, `mzansi-pkgd`, `mzansi-recd`, `mzansi-recovery`, `mzansi-secd`.
- `cargo test --workspace --no-run --target aarch64-unknown-linux-gnu` → **exit 0**.
- Evidence: `docs/testing/evidence/m8/aarch64-cross-build.log`, `aarch64-release-binaries.txt` (sizes + SHA-256).

### 2.2 Rust workspace tests executed as ARM64 under qemu-user — PASS with one test-fixture exclusion

- `cargo test --workspace --no-fail-fast --target aarch64-unknown-linux-gnu` with `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -L /usr/aarch64-linux-gnu"` → **exit 0: 101 passed, 0 failed, 1 ignored across 47 test-result suites.**
- **Architecture gating finding (M8.5-relevant):** the first run failed exactly one test — `mzansi-appd` `tests/dbus_service.rs::install_launch_isolate_and_uninstall_round_trip_over_dbus`. The failure was at the runtime catalogue assertion: the test fixture hardcodes an `amd64` Wine runtime (`wine-10.0-amd64`) and x86 Windows demo fixtures, while `mzansi-appd` reports `host_architecture = "arm64"` on aarch64 and therefore correctly exposes **no compatible default runtime** (`default_runtime_id = null`). `architecture_supported("arm64", "x86"|"x64")` is `false` by design, so x86 Windows apps are never claimed on ARM64 without a tested translation layer.
- Disposition: the x86-fixture D-Bus integration test is now `#![cfg(target_arch = "x86_64")]` (fixture-specific, no ARM64 Wine runtime or ARM64 Windows fixture exists yet), and a host-architecture-agnostic unit test `architecture_gating_is_keyed_by_host_architecture` was added to `mzansi-appd/src/service.rs` covering amd64/arm64/x86/x64/any/unsupported-host combinations. Both x86_64 and aarch64 test runs pass afterwards.
- Native x86_64 regression after the test change: `cargo test --workspace` → **102 passed, 0 failed, 1 ignored**; `cargo fmt --all --check` clean; `cargo clippy -p mzansi-appd --all-targets -- -D warnings` clean.
- Evidence: `docs/testing/evidence/m8/aarch64-test-summary.log`, `aarch64-workspace-tests.log`, `native-workspace-tests.log`.

### 2.3 ARM64 UEFI firmware under QEMU `virt` — firmware reachable, no bootable image yet

- `qemu-system-aarch64 -machine virt -cpu cortex-a57 -m 1024 -bios /usr/share/qemu-efi-aarch64/QEMU_EFI.fd -nographic` (35 s, captured serial) printed:
  `UEFI firmware (version 2025.11-3ubuntu7.4 ...)` then `BdsDxe: No bootable option or device was found. BdsDxe: Press any key to enter the Boot Manager Menu.`
- This only proves the AAVMF/EDK2 firmware runs under TCG emulation. There is **no Mzansi OS ARM64 ISO or rootfs to boot**.
- Evidence: `docs/testing/evidence/m8/aavmf-qemu-virt-serial.txt`.

## 3. What is NOT done (G8 gaps)

| WP | State | Missing |
| --- | --- | --- |
| M8.1 ARM64 build environment | Partially prepared | Host is x86_64 with cross-tools/qemu-user; needs an ARM64 sysroot/rootfs (debootstrap `arm64` from ports.ubuntu.com or ARM64 builder), ARM64 package builds for Qt/KF6 C++ apps and packaging, signed ARM64 local repo, clean build records |
| M8.2 Generic UEFI ARM64 image | Not started | No ARM64 rootfs/ISO, boot chain (`EFI/BOOT/BOOTAA64.EFI`/GRUB aa64/AAVMF Secure Boot), installer/recovery for arm64, QEMU `virt` boot |
| M8.3 Hardware enablement | Blocked | No ARM64 hardware; no device profiles, firmware policy, physical boot/storage/GPU/Wi-Fi/BT/audio/USB/suspend validation |
| M8.4 Full feature validation on ARM64 | Not started | No ARM64 desktop/Start/Settings/Explorer/App Installer, engine services live, installer/recovery/update tests |
| M8.5 Wine/compat research | Started (gating verified) | Engine architecture gating verified (x86/x64 refused on arm64; amd64/arm64 records separate); no ARM64 Windows binaries, no Wine ARM64 runtime package, no x86/x64 translation evaluation, compat DB/Software Centre arch handling not implemented |
| M8.6 Security/performance/SBOM/signing/release | Not started | No ARM64 artifacts to scan/sign/benchmark; G8 unmet |

## 4. Risks and constraints

- QEMU TCG/user-mode results are mechanics only and cannot substitute for native ARM64 hardware validation; full desktop under TCG is very slow.
- Building Qt 6/KF6 desktop apps for ARM64 requires an ARM64 sysroot/rootfs with KF6/Qt6 dev packages; the current WSL host only has amd64 dev libraries.
- Physical ARM64 devices (e.g. UEFI laptops/boards with working GPU/Wi-Fi/Bluetooth) are unavailable in this environment; G8 requires validated physical device classes.
- ARM64 is a separate release: no cross-architecture rating reuse; x86/x64 Windows applications are explicitly unsupported on ARM64 unless a translation path is evaluated and tested.
- Gate ordering: the plan requires G7 before ARM64 release; M8 mechanics work does not close M7 or G4/G5/G6.

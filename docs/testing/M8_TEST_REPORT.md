# M8 ARM64 Test Report (initial mechanics only)

**Date:** 2026-12-27  
**Status:** M8 has started at the project owner's direction with **emulation/cross-build mechanics, 13 ARM64 `.deb` packages (engine, theme and all six Qt/KF6 desktop apps) compiled inside an ARM64 chroot**, plus a PASS QEMU live-boot matrix on the rebuilt amd64 ISO `1db12d07…`. **G8 is NOT met.** G7 (and G4/G5/G6) remain unmet; a minimal ARM64 Ubuntu 26.04 rootfs exists on the x86_64 builder under qemu-user, but there is no ARM64 ISO, no ARM64 package repository, no booted ARM64 Mzansi system, no ARM64 desktop/installer/recovery runtime validation, and no physical ARM64 hardware. Nothing here is an ARM64 release or compatibility claim.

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

### 2.4 ARM64 rootfs bootstrap and first ARM64 packages (qemu-user chroot) — PASS (mechanics)

- `debootstrap --arch=arm64 --foreign --variant=minbase --components=main,universe resolute /home/mzansi/mzansi-build/m8/rootfs http://ports.ubuntu.com/ubuntu-ports` → exit 0; second stage run inside the rootfs with the static `qemu-aarch64` binary copied to `/usr/bin/qemu-aarch64` (binfmt interpreter resolves inside the chroot) → `Base system installed successfully.`
- Verified inside chroot: `uname -m` → `aarch64`; `dpkg --print-architecture` → `arm64`; `/etc/os-release` → Ubuntu 26.04 LTS; rootfs ≈ 235 MiB before tooling.
- Installed `debhelper` 13.31 + `dpkg-dev` in the ARM64 chroot via `apt-get` from `ports.ubuntu.com` under qemu-user (exit 0) to run packaging there.
- **`mzansi-engine` for arm64:** the cross-built aarch64 release binaries were packaged inside the ARM64 chroot (`dpkg-buildpackage -us -uc -b -d`, using the opt-in `MZANSI_PREBUILT_RELEASE_DIR` path added to `packaging/mzansi-engine/debian/rules`; `-d` used because cargo/rustc/gcc are not installed in the ARM64 rootfs) → **exit 0**, six packages built:
  - `mzansi-hwd_0.1.0_arm64.deb`, `mzansi-secd_0.1.0_arm64.deb`, `mzansi-pkgd_0.1.0_arm64.deb`, `mzansi-cli_0.1.0_arm64.deb`, `mzansi-appd_0.1.0_arm64.deb`, `mzansi-recd_0.1.0_arm64.deb`.
  - Control metadata reports `Architecture: arm64` and arm64-computed shared-library dependencies (e.g. `libc6 (>= 2.39), libgcc-s1 (>= 4.2)`).
  - Extracted payload ELFs are `ELF 64-bit LSB pie executable, ARM aarch64`.
  - `/usr/bin/mzansi` extracted from `mzansi-cli_0.1.0_arm64.deb` executed inside the ARM64 chroot prints `mzansi 0.1.0` (`uname -m` → `aarch64` in the same chroot).
- **`mzansi-theme` for arm64 build environment:** staged with host-rendered branding and built inside the ARM64 chroot → `mzansi-theme_0.1.0_all.deb` (Architecture: all, Depends: fonts-dejavu-core).
- **Caveats:** this is cross-compiled binaries packaged by ARM64 dpkg/debhelper under qemu-user emulation, **not** a native ARM64 Rust compile and not an installed/booted ARM64 system. `mzansi-appd` has no ARM64 Wine runtime; the other desktop Qt/KF6 apps are not built for ARM64 yet; no ARM64 repository/ISO/signatures exist. Normal `debian/rules` builds without `MZANSI_PREBUILT_RELEASE_DIR` still call `cargo build` as before (non-prebuilt branch confirmed by the expected `cargo: not found` inside the toolchain-less ARM64 chroot; native amd64 rebuild still required to re-verify packaging in the next ISO).
- Evidence: `docs/testing/evidence/m8/arm64-debootstrap.log`, `arm64-debootstrap-stage2.log`, `arm64-chroot-apt-*.log`, `arm64-engine-build.log`, `arm64-theme-build.log`, `arm64-first-packages.txt`, `mzansi-engine_0.1.0_arm64.{changes,buildinfo}`, `mzansi-theme_0.1.0_arm64.{changes,buildinfo}`. Built `.deb` files remain under `/home/mzansi/mzansi-build/m8/rootfs/tmp/mzansi-build/` on the builder (SHA-256 recorded in `arm64-first-packages.txt`).

### 2.5 First compiled Qt/C++/QML desktop package for ARM64 — `mzansi-start` PASS (mechanics)

- Inside the ARM64 chroot (Ubuntu 26.04 arm64, `uname -m` = `aarch64`), installed ARM64 build dependencies from `ports.ubuntu.com`: `build-essential 12.12ubuntu2`, `cmake 4.2.3-2ubuntu2`, `ninja-build 1.13.2-1`, `qt6-base-dev 6.10.2+dfsg-7`, `qt6-declarative-dev 6.10.2+dfsg-3`, `liblayershellqtinterface-dev 6.6.4-0ubuntu1` (227 packages configured under qemu-user, exit 0).
- Staged `packaging/mzansi-start` + `desktop/mzansi-start` and ran `dpkg-buildpackage -us -uc -b` inside the ARM64 chroot (CMake + Ninja compiled the C++/QML application under qemu-user TCG) → **exit 0**.
- Result: `mzansi-start_0.1.0_arm64.deb` (58,046 bytes; SHA-256 `cd019a6e6546507084c2d635eb31fb7d0d854be05edb9a4e83e4a4b3610972f9`), `Architecture: arm64`, arm64 Qt/KF/LayerShellQt `Depends` (`libqt6core6t64 (>= 6.10.2)`, `libqt6quick6 (>= 6.6.0)`, `liblayershellqtinterface6 (>= 6.1.0)`, QML modules, `konsole`, `fonts-noto-core`).
- Payload `/usr/bin/mzansi-start` is `ELF 64-bit LSB pie executable, ARM aarch64`; payload also contains the desktop file and `org.mzansi.start` Plasma applet files.
- **This is the first Mzansi C++/Qt GUI package compiled from source inside an ARM64 userspace** — but still under qemu-user emulation (not native hardware) and not installed/booted in an ARM64 system. Remaining desktop apps: `mzansi-settings`, `mzansi-app-installer`, `mzansi-recovery`, `mzansi-hardware` need only the same Qt6 deps (not yet built); `mzansi-explorer` additionally needs KF6 `libkf6kio-dev`, `libkf6solid-dev`, `libkf6baloo-dev` (not yet installed).
- Evidence: `docs/testing/evidence/m8/arm64-start-build.log`, `arm64-start-package.txt`, `mzansi-start_0.1.0_arm64.{changes,buildinfo}`. Built `.deb` remains under `/home/mzansi/mzansi-build/m8/rootfs/tmp/mzansi-build/`.

### 2.6 All six Mzansi desktop Qt/KF6 apps built for ARM64 inside the ARM64 chroot — PASS (mechanics)

After `mzansi-start` (section 2.5), the remaining desktop apps were compiled from source with `dpkg-buildpackage -us -uc -b` inside the ARM64 chroot (qemu-user TCG):

| Package | Size | SHA-256 | Notes |
| --- | --- | --- | --- |
| `mzansi-settings_0.1.0_arm64.deb` | 97,464 B | `71e30ca9b3e2301ce401b4eacead339ec192ba43a3162bb8c845a09a28648c5b` | Qt6 Quick/QML; Depends `systemsettings`, Qt 6.10.2, QML modules |
| `mzansi-app-installer_0.1.0_arm64.deb` | 29,858 B | `df99cb770f7087b615a5389cadf80a6fe2e785a51307b1e3c9753fda2600208e` | Depends `mzansi-appd`, Qt6 DBus/Quick/QML |
| `mzansi-recovery_0.1.0_arm64.deb` | 27,024 B | `efe0452d11a0b7f17d98b4f376af27b243d95807ca37aecbfa4e9723bce43f70` | `/usr/bin/mzansi-recovery-manager`; Depends `mzansi-recd` |
| `mzansi-hardware_0.1.0_arm64.deb` | 19,624 B | `895c3ee1877847b70f44f146f7d3bdfb50115f7507c989f7feb3b5472b395912` | `/usr/bin/mzansi-hardware-manager`; Depends `mzansi-hwd` |
| `mzansi-explorer_0.1.0_arm64.deb` | 85,992 B | `378f0fa13255c86538a2f2829ccf2274646d113fe40c89d37e68fd2149662d1e` | KF6: Depends `libkf6kiocore6`, `libkf6kiofilewidgets6`, `libkf6kiogui6`, `libkf6baloo6`, `libkf6coreaddons6`, `kio6`, Qt 6.10.2 |

- All payload executables are `ELF 64-bit LSB pie executable, ARM aarch64` with `Architecture: arm64` control metadata and arm64-computed dependencies.
- For `mzansi-explorer`, ARM64 KF6 dev packages were installed in the ARM64 chroot from `ports.ubuntu.com`: `libkf6kio-dev`, `libkf6solid-dev`, `libkf6baloo-dev` (KF 6.24.0-0ubuntu1; 209 packages).
- Together with `mzansi-start_0.1.0_arm64.deb` (section 2.5), the 13 `.deb` files currently in `/home/mzansi/mzansi-build/m8/rootfs/tmp/mzansi-build/` are: six engine debs, `mzansi-theme` (all), and all six desktop apps. Still not built for arm64: `mzansi-calamares` (arch all), `mzansi-release` (arch all), `mzansi-testpkg`; `mzansi-wine-runtime` is intentionally `Architecture: amd64` only.
- **Caveats:** everything is compiled under qemu-user emulation on an x86_64 host, not native ARM64 hardware, and none of these packages has been installed/booted in an ARM64 system yet; no ARM64 repository or ISO exists.
- Evidence: `docs/testing/evidence/m8/arm64-qml-apps.txt`, `arm64-explorer-package.txt`, `arm64-<app>-build.log`, `arm64-explorer-build.log`, `arm64-kf6-dev-apt.log`, `mzansi-*_0.1.0_arm64.{changes,buildinfo}`.

### 2.7 Native amd64 pipeline rebuild after the M8 packaging changes — PASS (build/artifact verification only)

- `scripts/build/dev-repo.sh` previously copied the whole `engine/` directory including host build artefacts (`engine/target`, 3.4 GiB after local cargo tests); fixed to exclude `./target` and `./.cargo` when staging `mzansi-engine` (`3a4ebd3`).
- Full native amd64 pipeline `run-m1-pipeline.sh --reuse-rootfs --install-packages` completed **exit 0** (759.3 s) with the modified `packaging/mzansi-engine/debian/rules` (normal cargo build path, `MZANSI_PREBUILT_RELEASE_DIR` unset) and rebuilt all Mzansi packages.
- New ISO: `Mzansi-OS-0.1.0-dev.20261227-amd64.iso`, SHA-256 `1db12d078cb44abf11ae50da6a03c44838689bcad6643aa6a1319559b5026be2`, source commit `3a4ebd340e27918d975e1ea5cef89ac90e7aeec2`, 1,189 packages, 2,357,800,960 bytes; `verify_artifacts.py` exit 0.
- **VM status:** QEMU live-boot matrix now passes on `1db12d07…` (section 2.8); full M6 install/boot and M5.1/M4/M3 VM regressions have **not** been re-run on `1db12d07…` yet (last full VM-verified ISO remains `f90bbee6…`).
- Evidence: `docs/testing/evidence/m8/native-amd64-rebuild.txt`, `native-amd64-rebuild-verify.json`.

### 2.8 QEMU VM boot matrix on the rebuilt ISO `1db12d07…` — PASS

`tests/vm/run-m1-boot-tests.sh` booted the new ISO under QEMU/KVM (3 GiB RAM, 2 vCPU) in all three firmware modes; each run reached the live Plasma desktop and passed the in-VM self-test marker with zero failed checks:

| Mode | Result | Boot/self-test time |
| --- | --- | --- |
| UEFI Secure Boot (`uefi-sb`) | **PASS** | 69.31 s |
| UEFI without Secure Boot (`uefi`) | **PASS** | 65.69 s |
| BIOS (`bios`) | **PASS** | 78.73 s |

- UEFI Secure Boot screenshot shows the live Plasma Wayland desktop with the Proudly South African wallpaper, transparent official logo icons (Dolphin, Konsole, Mzansi Explorer, Mzansi Settings, Mzansi Start, System Settings) and the default taskbar.
- Evidence: `docs/testing/evidence/m8/vm-boot-1db12d07/` (`boot-matrix.log`, per-mode `result.json`, `selftest.txt`, `screenshot.png`).
- Still pending on `1db12d07…`: M6.2 Calamares install + installed-system boot replay and M5.1/M4/M3 live regression suites (previous full pass on `f90bbee6…`).

## 3. What is NOT done (G8 gaps)

| WP | State | Missing |
| --- | --- | --- |
| M8.1 ARM64 build environment | Mostly prepared (emulation) | Host is x86_64 with cross-tools/qemu-user; ARM64 Ubuntu 26.04 rootfs via debootstrap + qemu-user chroot; 13 ARM64 `.deb`s built inside the ARM64 chroot — six `mzansi-engine` debs (cross-built binaries packaged with ARM64 dpkg/debhelper), `mzansi-theme`, and all six desktop apps (`mzansi-start`, `mzansi-settings`, `mzansi-app-installer`, `mzansi-recovery`, `mzansi-hardware`, `mzansi-explorer` with KF6 dev packages) compiled from source inside the ARM64 chroot. Still missing: native ARM64 Rust toolchain build (cross-build path documented), `mzansi-calamares`/`mzansi-release`/`mzansi-testpkg` for arm64, signed ARM64 local repo, ARM64 ISO |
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

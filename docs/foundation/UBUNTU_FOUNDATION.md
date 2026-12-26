# Ubuntu Foundation

**Status:** Baseline selected for planning; validation update (2026-12-26): Ubuntu 26.04 LTS at snapshot `20261224T000000Z` booted a Plasma 6 Wayland live image under UEFI Secure Boot, UEFI and BIOS in QEMU, and the M2 desktop-foundation image with Mzansi Start passes the boot matrix and interactive desktop test. See [M1 Test Report](../testing/M1_TEST_REPORT.md) and [M2 Test Report](../testing/M2_TEST_REPORT.md); the clean-from-empty rebuild qualification `M1-Q1` remains open.  
**Decision record:** [ADR-0001](../adr/0001-ubuntu-2604-lts-base.md)

## 1. Base decision

Mzansi OS uses **Ubuntu 26.04 LTS ("Resolute Raccoon")** as its foundation for the first production target, **AMD64**. Ubuntu 26.04 LTS was available in the inspected WSL2 environment and its archive provides the required Plasma 6, Calamares, Wine 10, Qt 6, KF6, Rust and image-building packages.

Ubuntu's own `distro-info` data recorded on 2026-12-25 lists Ubuntu 26.04 LTS as released 2026-04-23, with standard support to 2031-05-29 and ESM to 2036-04-23. The project must still confirm Canonical's current support policy and lifecycle terms before locking its release-support commitments.

The base release is not re-evaluated per Mzansi feature. Moving to a later Ubuntu LTS is a planned distribution rebase with its own integration and regression cycle.

## 2. Foundation components

Mzansi OS preserves Ubuntu's core platform rather than replacing it.

| Layer | Component | Mzansi policy |
| --- | --- | --- |
| Kernel | Ubuntu Linux kernel | Use Ubuntu's kernel packages. Do not build or maintain a custom kernel. |
| Init and services | `systemd` | Use for system and user services, timers, journal and sandboxing. |
| Bootloader | GRUB 2 | Ubuntu-signed chain for UEFI Secure Boot; GRUB with BIOS support on AMD64 where practical. |
| Live environment | `casper` / Ubuntu live-boot mechanisms | Used to boot installer and recovery media. |
| Networking | NetworkManager | Use existing D-Bus API; configure through KDE/plasma-nm and Mzansi setup flows. |
| Audio/video | PipeWire (and WirePlumber as packaged) | Use existing services; no parallel audio stack. |
| Bluetooth | BlueZ | Use existing D-Bus API and KDE integration. |
| IPC | D-Bus | System and session buses; typed, versioned Mzansi interfaces. |
| Device management | udev, UDisks2, UPower, libinput | Use existing services; never duplicate device handling without a documented gap. |
| Package management | APT, dpkg | Ubuntu archive plus signed Mzansi APT repositories. |
| Application delivery | Flatpak | Supported through Software Centre; remote/curation policy is an open decision. |
| Mandatory access control | AppArmor | Kernel-enforced profiles for Mzansi services and Wine applications where validated. |
| Firewall | UFW / netfilter | Default-deny inbound posture; exposed status and policy through Mzansi Security Centre. |
| Disk encryption | LUKS2 | Installer-supported full-disk encryption; unlock via initramfs. |
| Filesystems | EXT4 and Btrfs | Installer-supported; Btrfs provides root subvolumes and snapshot integration. |
| Printers / firmware | CUPS, fwupd | Reuse existing stacks; present them in the Mzansi desktop. |
| Firmware updates | fwupd | Delegate to fwupd; do not reimplement flashing logic. |

## 3. Package baseline observed in the archive

Probed on 2026-12-25 in Ubuntu 26.04 LTS WSL2 after `apt-get update`. See [Environment Assessment](../project/ENVIRONMENT_ASSESSMENT.md) for the full table and caveats. Candidate versions are not validation results.

| Component | Candidate version |
| --- | --- |
| KDE Plasma desktop/workspace | `4:6.6.7-0ubuntu0.1` |
| SDDM | `0.21.0+git20250502.4fe234b-2ubuntu3` |
| Qt 6 base / declarative | `6.10.2+dfsg-7` / `6.10.2+dfsg-3` |
| KDE Frameworks 6 Config | `6.24.0-0ubuntu1` |
| Calamares | `3.3.14-0ubuntu25.26.04.1` |
| `live-build` | `3.0~a57-1ubuntu54` |
| Wine / Wine64 | `10.0~repack-12ubuntu1` |
| QEMU x86 + tools | `1:10.2.1+ds-1ubuntu3.4` |
| OVMF | `2025.11-3ubuntu7.4` |
| Rust / Cargo | `1.93.1ubuntu1` |
| Flatpak / Bubblewrap | `1.16.6-1` / `0.11.1-1ubuntu0.3` |
| AppArmor userspace | `5.0.2-0ubuntu1~26.04.1` |
| UFW | `0.36.2-9build1` |
| fwupd | `2.1.6-3ubuntu4~26.04.1` |
| Btrfs progs / cryptsetup initramfs | `6.17.1-1build1` / `2:2.8.4-1ubuntu4` |

## 4. Secure Boot and boot chain policy

1. The initial Secure Boot chain uses **Canonical-signed `shim`, GRUB and Ubuntu kernel packages**, unmodified. This allows the first AMD64 ISO and installed system to boot with Secure Boot enabled without waiting for a new Microsoft UEFI CA submission.
2. Mzansi branding on the boot path is applied through configuration and presentation layers: GRUB configuration/theme (validated not to break the signed chain), Plymouth theme, SDDM theme and Plasma defaults. Signed EFI binaries are not patched.
3. A custom Mzansi-signed shim/GRUB chain is a separate future work item requiring key custody, enrollment and Microsoft UEFI CA submission. Until then, do not describe the boot chain as "Mzansi-signed".
4. Secure Boot must never be disabled automatically. Development/test signing keys and MOK enrollment are isolated from production keys.
5. ISO verification includes OVMF with Secure Boot enabled (using the Secure Boot firmware/variable images and trust configuration shipped by Ubuntu's OVMF packages), OVMF with Secure Boot disabled, and legacy BIOS boot on AMD64.

## 5. Package policy

- **Archive first.** Prefer unmodified Ubuntu packages from the pinned archive snapshot. Add Mzansi packages only for branding, desktop components, services, applications, installer configuration and Wine integration.
- **Minimal delta.** Do not remove or replace critical Ubuntu packages without a written reason and regression testing. Every modified, replaced, removed or additional package is recorded in `docs/foundation/PACKAGE_CHANGES.md` from Milestone 1 onward.
- **Manifest is authoritative.** Image package seeds live in version-controlled package lists. The build emits a full manifest and SBOM from the built image, not from assumptions.
- **No accidental removals.** Meta-package removals (`ubuntu-desktop`, etc.) require an explicit dependency analysis. The package seed is defined directly rather than relying on a blanket desktop meta-package.
- **Snapd is not a Mzansi requirement.** Mzansi uses APT, Flatpak and its own signed repository. Whether `snapd` is present is decided by dependency testing; it is not removed silently if required by a selected package.
- **Archive pinning.** Stable and release builds resolve packages from a timestamp-pinned Ubuntu archive snapshot (or a mirrored, signed equivalent). Development builds may use current archive pockets but record the exact versions resolved. Network availability of a public snapshot service must be verified in Milestone 1.
- **No proprietary payloads.** Microsoft DLLs, fonts, system files and Windows applications are not redistributed. Wine components and supporting packages must come from signed Mzansi packages with reviewed licenses.
- **Multiple repositories, distinct trust.** Ubuntu archive suites (`resolute`, `resolute-updates`, `resolute-security`) remain Canonical-controlled. Mzansi suites are controlled by Mzansi archive keys. Mzansi never signs or claims to vouch for packages it did not build.

## 6. Mzansi repository suites and channels

The full signing and channel design is in [ADR-0007](../adr/0007-release-signing-and-channels.md). In summary:

- Mzansi packages are published in separate suites for **stable**, **beta**, **developer** and **security** channels.
- The security suite is enabled for all installations and is separate from optional pre-release channels.
- A release-key package installs only public key material and APT source definitions. Private signing keys never enter the repository or image.

## 7. Validation gates before the foundation is "locked"

These were Milestone 1 obligations. The M1 test report records the evidence and the one open qualification (`M1-Q1`, clean-from-empty rebuild rerun):

| Gate | What must be proven | Evidence |
| --- | --- | --- |
| F1 | Chosen archive snapshot is reachable and resolves the full package seed | pinned snapshot URL + resolved manifest |
| F2 | ISO assembler produces a hybrid BIOS/UEFI bootable ISO on 26.04 | clean build log + `xorriso`/isohybrid inspection |
| F3 | QEMU boots UEFI (Secure Boot on/off) and BIOS to a Plasma 6 Wayland live session | serial log, screenshot, failed-unit check |
| F4 | Live session uses a non-root user, brings up virtio networking and enumerates virtual audio | in-guest test script output |
| F5 | Offline/local Mzansi test repository is consumed with verified signatures only | `apt-get update` log and signed `InRelease` verification |
| F6 | KVM acceleration is confirmed or explicitly rejected in favour of TCG | QEMU invocation/`-accel` log and timing |
| F7 | Package delta, license inventory seed and SBOM/manifest are generated | `PACKAGE_CHANGES.md`, manifest, SBOM file |

If an optional component such as `live-build` fails a gate, the fallback must preserve the same policy: documented, scripted, reproducible Linux build automation in version control, not a one-off manual remaster.

## 8. Explicit non-goals

- No custom kernel or out-of-tree kernel required for core functionality.
- No new package manager, init system, audio server, firewall engine or firmware flasher.
- No replacement of systemd, NetworkManager, PipeWire, BlueZ, UFW or fwupd with bespoke Mzansi reimplementations.
- No ARM64 support claims in the AMD64 release.

# License Inventory (Seed)

**Status:** M1 seed. Not a legal clearance. The full package-level license audit is a Milestone 7 gate (G7).

**Last updated:** 2026-12-26

The M1 build emits `sbom.spdx.json` from the installed dpkg database. Every package is
listed with its exact version, architecture and package URL. License fields in that
machine-generated SBOM are deliberately `NOASSERTION` until each package's
`/usr/share/doc/<package>/copyright` is reviewed and mapped to an SPDX expression.

The final M1 development image contained **1045 installed packages**; its SBOM had 1046
entries (the ISO plus 1045 packages): [`sbom.spdx.json`](../testing/evidence/m1/sbom.spdx.json).
The M2 desktop-foundation image adds the Mzansi-built `mzansi-start` package (1046 installed
packages); its current SBOM is collected under [`evidence/m2/`](../testing/evidence/m2/)
when present.

## 1. Mzansi-original material

| Material | Location | Status |
| --- | --- | --- |
| Rust `mzansi-core` crate | `engine/crates/mzansi-core` | Original work. Project source license is open decision D10 and has not been selected. Do not publish as open source until resolved. |
| C++/QML toolchain smoke project | `desktop/toolchain-smoke` | Original work; test/tooling only. License pending D10. |
| Mzansi Start application, embedded toolbar icons and Plasma applet | `desktop/mzansi-start` | Original C++/QML work and original icons. The applet uses KDE Plasma QML modules and `Plasma5Support.DataSource`; the app uses Qt 6 and LayerShellQt. Project license pending D10. |
| Branding artwork (logos, wallpapers, boot backgrounds) | `branding/` | Original artwork authored for Mzansi OS. Asset license pending D10; no third-party artwork, fonts or icons are embedded. |
| `mzansi-release`, `mzansi-theme` packaging and theme configuration | `packaging/` | Original work. License pending D10. |
| Build/test automation | `scripts/`, `tools/`, `tests/`, `image/` | Original work. License pending D10. |

The branding wordmark uses the DejaVu Sans font family at render time. The font files are
not embedded in the SVG artwork; DejaVu fonts are distributed under the permissive
DejaVu Fonts license and are installed from Ubuntu packages (`fonts-dejavu-core`).

## 2. Major upstream components expected in the M1 image

This seed identifies the main components and known upstream license families. It must be
verified against the exact installed versions and copyright files during the G7 audit.

| Component | M1 package(s) / source | Upstream license family (to verify per package) | Redistribution notes |
| --- | --- | --- | --- |
| Linux kernel | `linux-image-*` from Ubuntu snapshot | GPL-2.0-only with SPDX identifiers; firmware has separate vendor licenses | Source available from Ubuntu archive/Canonical; firmware redistribution terms vary by vendor and are shipped by Ubuntu. |
| systemd | Ubuntu archive | LGPL-2.1-or-later | Unmodified Ubuntu package. |
| KDE Plasma 6 / KDE Frameworks 6 / KDE applications (Dolphin, Konsole, System Settings, etc.) | Ubuntu archive | Predominantly GPL-2.0-or-later, GPL-3.0-or-later, LGPL-2.1-or-later and BSD-style licenses, per package | Source available from Ubuntu/KDE; Mzansi does not modify these binaries. Preserve copyright notices and source offers where required. |
| Qt 6 | Ubuntu archive | LGPL-3.0-only with Qt Company exceptions and/or GPL-3.0; some modules have other licenses | Dynamic linking via Ubuntu packages; verify LGPL relinking/source obligations and Qt trademarks. Qt Quick and Qt DBus are used by `mzansi-start`. |
| LayerShellQt | Ubuntu archive (`liblayershellqtinterface6`) | LGPL-2.1-only or LGPL-3.0-only or LicenseRef-KDE-Accepted-LGPL (verify package copyright) | Dynamically linked by `mzansi-start` for Wayland layer-shell placement. |
| Plasma 5 Support QML / DataSource | Ubuntu archive (`qml6-module-org-kde-plasma-plasma5support`, `plasma-workspace`) | LGPL-2.1-or-later / GPL-2.0-or-later components (verify) | Used by the small `org.mzansi.start` Plasma applet to run the fixed `mzansi-start` command. Mzansi does not modify these libraries. |
| Mesa / graphics stack | Ubuntu archive | MIT-style and other permissive licenses, plus vendor components | Verify per package; no proprietary GPU drivers are added in M1. |
| NetworkManager | Ubuntu archive | GPL-2.0-or-later and LGPL-2.1-or-later components | Unmodified Ubuntu package. |
| systemd-resolved | Ubuntu archive (`systemd` source) | LGPL-2.1-or-later | Unmodified Ubuntu package; part of the systemd row above. |
| X.Org / Xserver | Ubuntu archive (`xserver-xorg`, `xserver-xorg-core`, drivers) | MIT-style / X11 and other permissive licenses, plus per-driver licenses | Used for SDDM's default X11 greeter; the Plasma session remains Wayland. Unmodified Ubuntu packages. |
| PipeWire / WirePlumber | Ubuntu archive | MIT / permissive (verify per package) | Unmodified Ubuntu package. |
| casper | Ubuntu archive | GPL-3.0-or-later (verify) | Canonical live-boot tooling; unmodified package. Mzansi ships its own `/etc/casper.conf` and live identity. |
| GRUB 2 | Ubuntu archive; signed EFI binaries | GPL-3.0-or-later | Canonical/Microsoft-signed binaries redistributed unmodified via Ubuntu packages; source from Ubuntu. |
| shim | Ubuntu archive (`shim-signed`) | BSD-2-Clause-style permissive license (verify) | Signed binary redistributed unmodified via Ubuntu packages. |
| Plymouth | Ubuntu archive | GPL-2.0-or-later | Mzansi theme script and artwork are original; Plymouth itself is unmodified. |
| UFW / AppArmor userspace | Ubuntu archive | GPL-3.0 (UFW) / GPL-2.0 (AppArmor, verify) | Unmodified Ubuntu packages. |
| DejaVu fonts | `fonts-dejavu-core` | DejaVu Fonts license / Bitstream Vera derivative | Permissive; keep copyright notice. |
| Noto fonts | `fonts-noto-core` | SIL Open Font License 1.1 (verify per font) | Permissive; keep copyright notice. |
| build toolchain (not in ISO) | Ubuntu archive: Rust 1.93.1, Cargo, CMake, Qt/KF6 dev, live-build, debootstrap, QEMU, OVMF, xorriso, squashfs-tools, librsvg | MIT / Apache-2.0 / GPL / LGPL mixture | Build-time only; same obligations apply to tools redistributed by Mzansi (none in the image beyond Mzansi-built artifacts). |

## 3. Components explicitly not included in M1

- **Wine / Wine Mono / Gecko / winetricks:** planned for M4; redistribution and component licensing review precedes inclusion.
- **Calamares:** planned for M6; GPL-3.0-or-later (verify).
- **Flatpak applications / Flathub content:** remote/curation policy is open decision D6; no third-party Flatpak content is in the M1 image.
- **Microsoft Windows components, fonts, DLLs, icons, or applications:** never redistributed.
- **Antivirus engine:** none integrated or claimed.

## 4. Required actions before any public release (G7)

1. Generate package-level license inventory from the exact final image packages and map each package to an SPDX expression; replace SBOM `NOASSERTION` where verified.
2. Review every Mzansi-built package and asset, select the project source/asset license (D10), and add copyright/license files.
3. Confirm source-availability and written-offer obligations for GPL/LGPL/MPL components, including any Mzansi modifications.
4. Review Qt, KDE, Ubuntu, "Mzansi OS" and any other names for trademark issues; ensure no endorsement is implied.
5. Review every Flatpak remote, Wine runtime/component source, test application and font before inclusion.
6. Obtain legal/compliance sign-off recorded in the G7 gate evidence.

## 5. M7.1 audit status (2026-12-27)

- Image audited: ISO `2c2105e2…` rootfs, **1,189 installed packages** (includes Mzansi runtime packages for engine, desktop apps, Wine runtime and Calamares).
- `/usr/share/doc/<package>/copyright` exists for **1,174** installed packages (all Ubuntu packages).
- The **15 packages without a copyright file are the Mzansi-built packages**: `mzansi-app-installer`, `mzansi-appd`, `mzansi-calamares`, `mzansi-cli`, `mzansi-explorer`, `mzansi-hwd`, `mzansi-pkgd`, `mzansi-recd`, `mzansi-recovery`, `mzansi-release`, `mzansi-secd`, `mzansi-settings`, `mzansi-start`, `mzansi-theme`, `mzansi-wine-runtime`.
- The repository contains **no top-level `LICENSE` file**; project source/asset license D10 remains open. `engine/Cargo.toml` carries no license field.
- SBOM license fields remain `NOASSERTION`; no package-by-package SPDX mapping or legal sign-off has been performed. Machine-readable baseline counts: `docs/testing/evidence/m7/security-checks.txt`.
- Status: **G7 compliance criterion NOT met** (M7.4 work in progress).

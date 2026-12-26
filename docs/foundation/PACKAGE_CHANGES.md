# Package and Configuration Changes (M1)

**Baseline:** Ubuntu 26.04 LTS (`resolute`), pinned snapshot `20261224T000000Z`  
**Image:** Milestone 1 AMD64 development live image (`0.1.0-dev`)  
**Status:** Maintained from M1 onward; exact resolved package versions are recorded in each build's `package-manifest.txt` and `build-info.json`.

**Latest M2 desktop-foundation build:** 1046 installed packages, 1047 SBOM entries (ISO + packages), ISO SHA-256 `c4a7c8ba4bc5fd385a7336835210bc76b7cf6d73d790f3952fec550403a2c512`, source commit `ff8f5751926ad2973cb9357afc37d1d4451cd78a`. Exact package list: [`package-manifest.txt`](../testing/evidence/m2/package-manifest.txt).

**Previous M1 build (historical):** 1045 installed packages, 1046 SBOM entries, ISO SHA-256 `e95fc70dbb12ac11f6ee4814e11c35013adddd70bf526e196557b8df7dcffcd6`, source commit `b645b7300d72dc193fd29bbab54e8a96179718ae`; manifest: [`evidence/m1/package-manifest.txt`](../testing/evidence/m1/package-manifest.txt).

This document records how the Mzansi OS M1 image differs from its Ubuntu archive baseline.

## 1. Removed, replaced or modified Ubuntu packages

| Change | Packages | Reason / regression evidence |
| --- | --- | --- |
| Removed Ubuntu archive packages | None | No `dpkg` removal is performed by the build. |
| Replaced Ubuntu archive packages | None | No archive package is rebuilt, patched or substituted in M1. |
| Downgraded packages | None | Packages resolve from the pinned snapshot/updates/security pockets without manual downgrades. |
| Modified package files on disk | None | Image integration writes configuration files outside package-owned content except where noted below. |

The image is assembled directly from a minimal `debootstrap` rootfs plus package seeds, not by remastering or deleting from a prebuilt Ubuntu ISO. Therefore "removed from an ISO" does not apply. All essential packages installed by `debootstrap --variant=minbase` remain installed.

## 2. Added Mzansi-built packages

These packages are built from this repository and served from the signed local development repository at `/opt/mzansi/repo` (`mzansi-stable/main`). The suite is signed with a **non-production development key** (fingerprint recorded in `build-info.json`).

| Package | Version | Contents / behaviour |
| --- | --- | --- |
| `mzansi-release` | `0.1.0` | Mzansi release identity source files (`/usr/share/mzansi/release/os-release`, `issue`), public development archive keyring (`/usr/share/keyrings/mzansi-archive-keyring.gpg`) and APT source (`/etc/apt/sources.list.d/mzansi.sources` pointing at `file:/opt/mzansi/repo`). |
| `mzansi-theme` | `0.1.0` | Original Mzansi branding assets: SVG wallpaper and mark, rendered Plymouth and GRUB backgrounds, SDDM theme (`/usr/share/sddm/themes/mzansi` + `10-mzansi-theme.conf`), GRUB theme, Plasma colour scheme `Mzansi.colors`, Plasma look-and-feel `org.mzansi.desktop` (including the Mzansi panel `layout.js`) and wallpaper metadata. |
| `mzansi-start` | `0.1.0` (amd64) | Mzansi Start application binary (`/usr/bin/mzansi-start`, Qt 6/QML + LayerShellQt), desktop entry (`/usr/share/applications/mzansi-start.desktop`) and Plasma applet `org.mzansi.start` (`/usr/share/plasma/plasmoids/org.mzansi.start`). Build-Depends: debhelper, CMake, Ninja, Qt 6 base/declarative dev, LayerShellQt dev. Runtime deps include liblayershellqtinterface6, Qt Quick QML modules, Konsole and Noto fonts. |

No package ships private key material. `mzansi-release` does not own `/etc/os-release` directly; the image hook applies it, avoiding a file-ownership conflict with `base-files`. M6 will introduce the installed-system mechanism.

## 3. Added Ubuntu archive packages (beyond the minimal bootstrap)

The explicit seed is [`image/m1/packages.list`](../../image/m1/packages.list). Its direct entries are grouped here; all transitive dependencies are resolved from the pinned snapshot and listed in the build manifest.

| Group | Direct seed packages |
| --- | --- |
| Live boot / kernel | `casper`, `linux-image-generic` |
| Core system | `locales`, `console-setup`, `kbd`, `sudo`, `ca-certificates`, `dbus-user-session`, `libpam-systemd`, `polkitd`, `pkexec` |
| Networking / audio / graphics | `network-manager`, `systemd-resolved`, `pipewire`, `pipewire-pulse`, `wireplumber`, `alsa-ucm-conf`, `libgl1-mesa-dri`, `libegl-mesa0`, `libgles2`, `xwayland` |
| Security baseline | `apparmor`, `ufw` |
| KDE Plasma 6 desktop | `plasma-desktop`, `plasma-workspace`, `plasma-session-wayland`, `sddm`, `sddm-theme-breeze`, `plasma-nm`, `plasma-pa`, `systemsettings`, `kscreen`, `dolphin`, `konsole`, `powerdevil`, `kde-config-gtk-style`, `xdg-user-dirs`, `breeze-icon-theme`, `breeze-cursor-theme` |
| Fonts / boot presentation | `fonts-dejavu-core`, `fonts-noto-core`, `plymouth`, `plymouth-label` |
| X11 server for SDDM's default X11 greeter (Plasma session remains Wayland) | `xserver-xorg` |
| Mzansi desktop application (M2 foundation) | `mzansi-start` |
| Added by the image builder from the local signed repo | `mzansi-start`, `mzansi-release`, `mzansi-theme` |

Notes:

- `linux-image-generic` brings Ubuntu's kernel modules and hardware firmware packages. This intentionally increases image size for hardware enablement; firmware is not pruned in M1.
- `snapd` is not a seed package. Whether it is present transitively is checked from the manifest rather than assumed.
- Calamares, Flatpak applications, Wine, Mzansi system services, the remaining Mzansi applications, `fwupd` and recovery tooling are **not** in the image. Mzansi Start is the first and currently only Mzansi application.

## 4. Image configuration files added or changed by the live hook/overlay

These are image integration files rather than packaged files. Paths are inside the live rootfs.

| Path | Source | Purpose |
| --- | --- | --- |
| `/etc/os-release`, `/etc/lsb-release`, `/etc/issue` | `90-mzansi-live.sh` from `/usr/share/mzansi/release/*` | Mzansi OS 0.1.0 development identity while retaining `ID_LIKE="ubuntu debian"` and `UBUNTU_CODENAME=resolute` |
| `/etc/hostname`, `/etc/hosts` | `90-mzansi-live.sh` | Live host identity `mzansi-live` |
| `/etc/casper.conf` | `90-mzansi-live.sh` | Casper live identity: `USERNAME=mzansi`, `USERFULLNAME=Mzansi Live User`, `HOST=mzansi-live`, `FLAVOUR=mzansi` (so casper does not derive the username from `.disk/info`) |
| `/etc/X11/default-display-manager`, `/etc/systemd/system/display-manager.service` | `90-mzansi-live.sh` | Select SDDM as display manager |
| systemd enablement | `90-mzansi-live.sh` | Enable SDDM, NetworkManager, systemd-resolved, ufw, apparmor (where units exist), Mzansi development self-test timer; default target `graphical.target` |
| `/etc/ufw/ufw.conf` | `90-mzansi-live.sh` | Set `ENABLED=yes`; firewall enforcement tests are in M3/M7 |
| `/etc/apt/sources.list` | `build_image.py` | Pinned Ubuntu snapshot entries for `resolute`, `resolute-updates`, `resolute-security` |
| `/etc/apt/sources.list.d/mzansi.sources` | `mzansi-release` (pre-installed before apt update) | Signed `file:/opt/mzansi/repo` source for Mzansi packages |
| `/usr/share/keyrings/mzansi-archive-keyring.gpg` | exported development public key | APT trust anchor for the Mzansi test repository (non-production) |
| `/opt/mzansi/repo/` | build-time copy of the signed local repository | Offline availability of Mzansi packages and metadata in the live system |
| `/etc/skel/.config/*` | `image/m1/overlay` + `90-mzansi-live.sh` | Static fallback `kdeglobals`, then real `plasma-apply-lookandfeel -a org.mzansi.desktop` output pre-applied to seed Mzansi palette and KDE defaults for the casper-created user |
| `/usr/share/plasma/layout-templates/org.kde.plasma.desktop.defaultPanel/contents/layout.js` | `90-mzansi-live.sh` (overwrites a `plasma-desktop-data`-owned file) | M2 workaround so new live users get the Mzansi taskbar: Mzansi Start button, pager, labelled Task Manager with Dolphin/Konsole/System Settings launched pins, system tray, clock, Show Desktop. Must move to a versioned package/integration path before production (ADR-0009) |
| `/etc/skel/Desktop/{mzansi-start,org.kde.dolphin,org.kde.konsole,systemsettings}.desktop` | `90-mzansi-live.sh` | Default trusted desktop shortcuts for new live users, copied from `/usr/share/applications` with mode 0755 |
| `/etc/NetworkManager/conf.d/10-globally-managed-devices.conf` | `image/m1/overlay` | Shadows the archive's server-oriented rule in `/usr/lib` and restores NetworkManager management of wired Ethernet; Mzansi's first NetworkManager fix in the image (found during QEMU testing) |
| `/etc/xdg/autostart/mzansi-live-first-login.desktop`, `/usr/local/bin/mzansi-live-first-login` | `image/m1/overlay` | Development live-session autostart that applies the Mzansi wallpaper through the live Plasma session and marks completion per user home |
| `/etc/plymouth/plymouthd.conf`, `default.plymouth` alternative | `90-mzansi-live.sh` | Select the Mzansi Plymouth theme; initramfs-tools hook then includes binaries/theme/assets |
| `/etc/default/locale` | `90-mzansi-live.sh` | `LANG=C.UTF-8` for SDDM/Plasma and user services |
| `/etc/resolv.conf` | cleanup step | Symlink to `../run/systemd/resolve/stub-resolv.conf` for systemd-resolved at runtime |
| `/etc/systemd/system/mzansi-live-selftest.{service,timer}`, `/usr/local/sbin/mzansi-live-selftest` | `image/m1/overlay` | **Development-only** M1 boot validation; writes `/run/mzansi-selftest.txt` and serial markers; not intended for production images |
| `/etc/machine-id`, `/var/lib/dbus/machine-id`, random seed, apt lists/cache, build logs | cleanup step | Cleared for a fresh live boot; build hook/overlay staging directories removed |
| GRUB configuration and boot files | ISO tree generation | `boot/grub/grub.cfg`, `EFI/BOOT/grub.cfg`, `EFI/ubuntu/grub.cfg`; Canonical-signed shim and GRUB; UEFI FAT El Torito `boot/grub/efi.img`; Ubuntu `x86_64-efi` modules under `EFI/ubuntu/x86_64-efi`; BIOS GRUB El Torito image; `/md5sum.txt` for casper-md5check |

The build **does not** modify Ubuntu-signed EFI binaries, kernel, systemd units or libraries. It adds drop-in configuration, packages and overlays.

## 5. Test evidence summary

- M1 foundation: [`docs/testing/M1_TEST_REPORT.md`](../testing/M1_TEST_REPORT.md), evidence in [`evidence/m1/`](../testing/evidence/m1/).
- M2 desktop foundation (current ISO): [`docs/testing/M2_TEST_REPORT.md`](../testing/M2_TEST_REPORT.md), evidence in [`evidence/m2/`](../testing/evidence/m2/).

This package-change list must be updated whenever the seed, hooks, overlay or Mzansi packages change.

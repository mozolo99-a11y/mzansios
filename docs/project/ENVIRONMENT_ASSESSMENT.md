# Environment Assessment

**Inspection date:** 2026-12-25  
**Repository inspected:** `C:\MzOS\Mzansi OS` (empty before this planning work; no existing source, configuration or user work was present)  
**Purpose:** Record the actual development environment before choosing tooling or writing build code.

> This assessment confirms what is installed and what the Ubuntu archive offers. It does **not** validate that those packages work together for Mzansi OS. Every compatibility claim below is a test item in Milestone 1 or later.

## 1. Development host

| Item | Observed |
| --- | --- |
| Operating system | Windows 11 Pro, version `10.0.22631`, 64-bit |
| CPU | Intel Core i5-4670, 4 cores / 4 logical processors |
| Physical memory | 12,789,743,616 bytes (~11.9 GiB) |
| System drive free space | ~556 GiB on `C:` |
| Virtualisation reported by Windows | `HypervisorPresent = True`; `VirtualizationFirmwareEnabled = False` for the CPU entry |
| Git | `git version 2.52.0.windows.1` |
| Rust (Windows) | `rustc 1.98.1`, `cargo 1.98.1` |
| Docker CLI | `Docker version 29.6.2` |
| Docker daemon | **Unavailable** during inspection (`dockerDesktopLinuxEngine` pipe not found) |
| QEMU / CMake / Python | Not available as native Windows tools (only the Microsoft Store `python` alias was found) |
| Git identity | No global `user.name` / `user.email` configured |

Consequences:

- Windows-native Rust is present, but a Linux userspace is required for packaging, image building and QEMU/KVM work. It cannot replace the Linux build environment.
- Docker is installed only as a CLI at the moment. It is optional for Milestone 1; the WSL2 Ubuntu environment can host the builder directly.
- No QEMU, OVMF or CMake tooling is installed yet.

## 2. WSL2 Ubuntu environment

| Item | Observed |
| --- | --- |
| Distribution | Ubuntu 26.04 LTS, codename `resolute` |
| Kernel | `6.18.58.1-microsoft-standard-WSL2` x86_64 |
| Distro state | `Ubuntu` WSL2 distribution present (stopped before inspection, started for probing) |
| Default WSL user | `root` |
| CPUs visible | 4 |
| Memory visible | 5.7 GiB total, 2.0 GiB swap |
| Filesystem | `/dev/sdd`, ~1007 GiB, ~955 GiB available; `C:` mounted at `/mnt/c` with ~556 GiB free |
| `/dev/kvm` | Present, character device, read/write for the inspected user |
| `kvm` kernel module | Present |
| Systemd user session | Warning while invoking commands as `root`: "Failed to start the systemd user session for 'root'" |
| Basic tools | `git`, `python3`, `apt`, `bash` available |
| Rust toolchain in WSL | Not installed (`cargo` and `rustc` not found in WSL) |
| Docker access from WSL | Only the Windows Docker CLI is visible; daemon is not running |

Interpretation:

- `/dev/kvm` being present is promising for QEMU/KVM, but acceleration has **not** been exercised yet. The first Milestone 1 builder check must boot a QEMU guest and confirm whether KVM or TCG is actually used.
- Running as `root` is not a good daily-development or desktop-session test configuration. Milestone 1 should create/use a non-root Linux user for development and use a controlled builder process for privileged image assembly.
- WSL has only about 6 GiB RAM. KDE image assembly and a QEMU guest running at the same time may exceed it. The host has enough RAM to raise the WSL limit via `.wslconfig` if required; that host change has not been made.
- The source tree is on `/mnt/c` (DrvFS). Image builds should use a Linux-native ext4 build directory inside WSL (or a Linux builder checkout) to avoid permission, symlink and performance problems.

## 3. Ubuntu archive package probe

`apt-get update` was run in WSL2. The following are candidate versions reported by `apt-cache show` on 2026-12-25 for Ubuntu 26.04 LTS (`resolute` plus updates/security as configured). Archive contents change; production builds must pin a snapshot.

### Desktop, installer and image tooling

| Package | Candidate version | Planning note |
| --- | --- | --- |
| `plasma-desktop` | `4:6.6.7-0ubuntu0.1` | Plasma 6.6 desktop |
| `plasma-workspace` | `4:6.6.7-0ubuntu0.1` | Plasma 6.6 workspace |
| `plasma-session-wayland` | `4:6.6.7-0ubuntu0.1` | Wayland session |
| `sddm` | `0.21.0+git20250502.4fe234b-2ubuntu3` | Display manager |
| `kde-config-gtk-style` | `4:6.6.4-0ubuntu1` | GTK theme bridge |
| `calamares` | `3.3.14-0ubuntu25.26.04.1` | Installer framework |
| `calamares-settings-kubuntu` | available (version not captured) | Reference/configuration baseline; not Mzansi branding |
| `calamares-settings-ubuntu-common` | available | Shared Calamares configuration modules |
| `calamares-settings-ubuntu` (exact name) | **not available** | Do not depend on this exact package name |
| `live-build` | `3.0~a57-1ubuntu54` | Candidate ISO assembly tool; must be proven on 26.04 |
| `livecd-rootfs` | `26.04.38` | Canonical image tooling; reference, not assumed reusable |
| `casper` | `26.04.2` | Ubuntu live-boot layer |
| `squashfs-tools` | `1:4.7.5-1` | Live filesystem image |
| `xorriso` | `1:1.5.6-1.1ubuntu4` | ISO mastering |
| `debootstrap` | `1.0.142ubuntu2` | Base rootfs bootstrap |
| `mmdebstrap` | `1.5.7-3` | Alternative bootstrap |
| `ovmf` | `2025.11-3ubuntu7.4` | UEFI firmware for QEMU, including Secure Boot test variables |
| `grub-efi-amd64-bin` | `2.14-2ubuntu1` | GRUB EFI modules |
| `grub-pc-bin` | `2.14-2ubuntu2.1` | GRUB BIOS modules |
| `secureboot-db` | `1.9build2` | Secure Boot revocation database |

### Toolchains and system services

| Package | Candidate version | Planning note |
| --- | --- | --- |
| `rustc` | `1.93.1ubuntu1` | Proposed pinned Rust baseline for shipped builds |
| `cargo` | `1.93.1ubuntu1` | Matches archive Rust |
| `qt6-base-dev` | `6.10.2+dfsg-7` | Qt 6 development |
| `qt6-declarative-dev` | `6.10.2+dfsg-3` | Qt Quick / QML development |
| `libkf6config-dev` | `6.24.0-0ubuntu1` | KDE Frameworks 6 development |
| `flatpak` | `1.16.6-1` | Flatpak support |
| `bubblewrap` | `0.11.1-1ubuntu0.3` | Sandbox helper for Wine applications |
| `apparmor-utils` | `5.0.2-0ubuntu1~26.04.1` | MAC policy tooling |
| `ufw` | `0.36.2-9build1` | Firewall front end |
| `fwupd` | `2.1.6-3ubuntu4~26.04.1` | Firmware updates (to be reused, not rebuilt) |
| `btrfs-progs` | `6.17.1-1build1` | Btrfs and snapshot support |
| `cryptsetup-initramfs` | `2:2.8.4-1ubuntu4` | LUKS2 unlock in initramfs |

### Wine, virtualisation and diagnostics

| Package | Candidate version | Planning note |
| --- | --- | --- |
| `wine` | `10.0~repack-12ubuntu1` | Initial baseline Wine runtime |
| `wine64` | `10.0~repack-12ubuntu1` | 64-bit loader |
| `winetricks` | `20250102-1build1` | Reference only; not exposed as the user workflow |
| `qemu-system-x86` | `1:10.2.1+ds-1ubuntu3.4` | AMD64 VM testing |
| `qemu-utils` | `1:10.2.1+ds-1ubuntu3.4` | Disk image tooling |
| `fastfetch` | `2.57.1+ds-1ubuntu1` | Optional diagnostics display |

Packages not present under the queried names: `neofetch` (not required; `fastfetch` is available) and the exact `calamares-settings-ubuntu` name (not required; Calamares and Kubuntu/common settings packages are available). `mmdebstrap` is available. Any package used in the image must be checked again at its pinned snapshot.

Other planning notes:

- Architecture-specific ARM64 packages were not probed from this AMD64 WSL environment. ARM64 package availability must be probed inside an ARM64 build environment during Milestone 8.
- No conclusion about Wine application compatibility, Bubblewrap compatibility with Wine, or Calamares support for every storage layout follows from package availability.

## 4. Missing dependencies for Milestone 1

These are expected to be installed in the WSL2 Ubuntu builder, not on Windows:

| Dependency group | Examples | Purpose |
| --- | --- | --- |
| Rust toolchain | `rustc`, `cargo` 1.93.1 or pinned rustup toolchain | Cargo workspace, tests |
| C/C++ build | `build-essential`, `cmake`, `ninja-build`, `pkg-config`, `extra-cmake-modules` | Qt/KF6/C++ components and toolchain smoke test |
| Qt/KF6 dev | `qt6-base-dev`, `qt6-declarative-dev`, `qt6-tools-dev`, relevant KF6 dev packages | C++/QML build environment |
| Image build | `live-build`, `debootstrap`, `squashfs-tools`, `xorriso`, `casper`, `grub-efi-amd64-bin`, `grub-pc-bin`, `ovmf` | ISO assembly and boot tests |
| VM testing | `qemu-system-x86`, `qemu-utils`, `ovmf` | Boot, install and recovery tests |
| Packaging/repo | `dpkg-dev`, `debhelper`, `devscripts`, `gnupg`, `apt-utils` | Debian packages, signed test repository |
| Auditing/lint | `cargo-deny`, `cargo-audit`, `shellcheck`, `python3-venv`, QML lint tools | Dependency/license/static checks |

Exact package names will be captured in the builder bootstrap script during Milestone 1, not guessed in advance.

## 5. Decisions and constraints resulting from this assessment

1. **Canonical build environment is Linux.** WSL2 Ubuntu 26.04 is the initial builder; builds run from an ext4 working directory, not directly on `/mnt/c`.
2. **Rust is pinned to the Ubuntu 26.04 archive baseline (1.93.1)** for shipped artifacts. Windows Rust 1.98.1 is not the reference toolchain. A newer toolchain may be vendored later only if a documented need arises.
3. **Docker is optional until its daemon is working.** Milestone 1 must not block on Docker Desktop. A reproducible builder script/container can be added once Docker or another container runtime is available.
4. **QEMU/KVM must be verified, not assumed.** If KVM is unavailable, QEMU TCG is a slow fallback only.
5. **WSL resources are sufficient to start but tight.** Builder memory may need increasing before parallel image builds and VM tests.
6. **No ARM64 validation is possible on this host alone.** Software emulation can test boot mechanics, not hardware support. Milestone 8 requires ARM64 build resources and physical devices.
7. **Nothing has been installed or changed outside the repository during this inspection** other than running `apt-get update` in the WSL2 distribution to refresh package indexes.

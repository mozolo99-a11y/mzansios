# Mzansi OS Implementation Plan

**Version:** 0.1 (execution baseline)  
**Date:** 2026-12-25  
**Project:** Mzansi OS — *Our OS. Our Way.*  
**Current phase:** Planning complete; Milestone 1 not started

This plan turns the Mzansi OS specification into an ordered, testable engineering programme. It is written so that work can start immediately on Milestone 1 without pretending that any later feature already exists.

- [Project Status](../project/PROJECT_STATUS.md) is the single source of truth for what is actually complete and tested.
- [Architecture Decision Records](../adr/README.md) record the architectural choices summarised here.
- [Environment Assessment](../project/ENVIRONMENT_ASSESSMENT.md) records the inspected development environment.
- [Ubuntu Foundation](../foundation/UBUNTU_FOUNDATION.md) records the base-release and package policy.

---

## 1. Purpose, scope and how to use this plan

### 1.1 Scope

The plan covers the full path to an AMD64 production release and the separate ARM64 milestone:

1. A reproducible Ubuntu 26.04 LTS foundation and bootable AMD64 development ISO.
2. A consistent Mzansi desktop built on KDE Plasma 6 with original branding.
3. A modular Rust system engine exposed through typed D-Bus interfaces.
4. A graphical, isolated, per-application Wine engine for installing EXE and MSI applications.
5. Mzansi applications: Welcome, Start, Explorer, Settings, Software Centre, Security Centre, Hardware Manager, Update Manager and Recovery Manager.
6. A branded Calamares installer, recovery environment and recovery tooling.
7. Security hardening, signed repositories, automated tests, release automation and documentation.
8. A separate ARM64 build, validation and compatibility track.

The first production target is **Mzansi OS 1.0.0 for AMD64**, delivered only when gates G1–G7 pass. ARM64 is delivered only after gate G8. No milestone is skipped.

### 1.2 Rules for using this plan

- Work in the milestone order in section 12. Gates are cumulative: a later milestone does not excuse an unmet earlier gate.
- Each work package is small enough to build, test and review on its own. Nothing is marked complete without recorded test evidence.
- When a feature is too large, deliver its tested foundation and state what remains in the status tracker. Never fill a critical gap with a placeholder that appears to work.
- If reality contradicts this plan, update the plan and status tracker first, add or amend an ADR, then change the implementation.
- "Tested" means a named test ran against a named build/commit on a named environment and the result was recorded. Compiling or manual inspection alone is not "tested".
- Three status vocabularies are used consistently:
  - Work state: **Completed**, **In progress**, **Blocked**, **Not started**.
  - Test state: **Tested**, **Partially tested**, **Not tested**.
  - Milestone state is derived from its gate, not from the percentage of tasks that feel finished.

### 1.3 What planning has established

Planning established:

- the development environment and package baseline (2026-12-25);
- the target base, desktop, service topology, privilege boundary, Wine isolation model, build approach and release/signing policy;
- the milestone sequence, gates, tests, deliverables and honest risks.

Planning has **not** produced a bootable image, installer, service, desktop component or application. Those begin in Milestone 1.

---

## 2. Objectives, non-negotiables and definition of done

### 2.1 Product outcomes

| # | Outcome | Primary proof |
| --- | --- | --- |
| O1 | A familiar, consistent Windows 10-style desktop experience with original Mzansi identity | G2 desktop acceptance matrix |
| O2 | Native Linux applications and simple graphical installation of compatible Windows EXE/MSI applications | G4 release-blocking acceptance flow |
| O3 | Strong, explainable security with least privilege and no security theatre | G3, G4, G6, G7 security evidence |
| O4 | Installable, updatable and recoverable system | G6 install/recovery matrix, G7 release candidate |
| O5 | Maintainable engineering base: typed services, tests, docs, signed artifacts, SBOM | Continuous gates; G7 release audit |
| O6 | Honest ARM64 support on validated hardware | G8 |

### 2.2 Release-blocking acceptance criteria

These criteria are not "nice to have". If any is unmet, the corresponding milestone gate fails.

| ID | Criterion |
| --- | --- |
| R1 | A clean-checkout build produces a bootable AMD64 installer ISO that reaches a usable Plasma 6 desktop under UEFI Secure Boot, UEFI without Secure Boot and legacy BIOS (where practical on the test hardware/VM). |
| R2 | The graphical installer installs a working system using whole-disk EXT4, Btrfs and LUKS2 configurations; manual partitioning is supported; alongside-Windows is offered only where validated; destructive changes require explicit confirmation. |
| R3 | The installed system provides the Mzansi-branded desktop, Start menu, taskbar, Explorer, Settings, notifications and quick settings with original assets only. |
| R4 | The Rust engine services start, expose documented D-Bus interfaces, enforce authorization, survive/fail independently and are covered by tests. |
| R5 | **EXE/MSI acceptance:** an ordinary user can download a supported Windows EXE or MSI, double-click it, complete the normal graphical installer without a terminal or Wine configuration, and launch the application from Mzansi Start. All isolation, security, shortcut and association rules in section 7 hold. |
| R6 | Mzansi Welcome, Software Centre, Security Centre, Hardware Manager, Update Manager and Recovery Manager perform their documented functions; unsupported features are labelled honestly. |
| R7 | Security controls are active and tested: Secure Boot compatibility, optional LUKS2 FDE, AppArmor, UFW, signed repositories/updates, least-privilege D-Bus/polkit, sandboxed Wine apps, secret storage, audit logging, and no plaintext password storage. |
| R8 | Updates and recovery work: signed updates, update history, reboot notification, pre-update root snapshots where Btrfs is used, backup/restore, boot repair, recovery USB creation and recovery logs. |
| R9 | Release artifacts are complete and verified: version, build date, architecture, package manifest, release notes, SHA-256, signature, SBOM, install/recovery docs, QEMU and physical test evidence. |

### 2.3 Non-negotiable technical rules

- Ubuntu kernel and core infrastructure remain; no custom kernel is required for core functionality.
- New system components are Rust; QML/C++ is used for desktop/Qt UI and integration; Python/Bash are build, test and integration automation, not substitutes for the Rust engine.
- No QML-to-shell command execution; no arbitrary privileged command API; no unauthenticated privileged method.
- Downloaded installers never run as root; unrelated applications never share a writable Wine prefix by default; Wine is not treated as a security sandbox.
- Users are never told that untested applications are compatible, that Wine supports all Windows software on ARM64, or that Mzansi includes antivirus unless a real scanning engine is integrated and tested.
- No Microsoft proprietary branding, icons, fonts, system files or unlicensed software are used or redistributed.
- A failure in an optional Mzansi service must not prevent the Ubuntu desktop from starting or the user from accessing files.

### 2.4 Feature definition of done

A feature is done only when all apply:

1. Its requirement and interface are documented (and an ADR exists for architectural decisions).
2. Code is reviewed, formatted and lint-clean, with no unresolved critical security findings.
3. Unit tests cover logic and error paths; integration tests cover its real boundary (D-Bus, filesystem, systemd, GUI flow or image).
4. Packaging, systemd/D-Bus/polkit/AppArmor definitions and permissions are included where relevant.
5. User/developer documentation and diagnostics exist.
6. It has been exercised on the built image or a real environment, with the test result and environment recorded.
7. Failure behaviour has been tested: the service/feature can fail without breaking unrelated desktop/file access, and the failure is explained.
8. `PROJECT_STATUS.md` is updated honestly.

---

## 3. Architecture overview

### 3.1 Layers

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ Mzansi applications (C++/QML + KF6)                                         │
│ Welcome · Start · Explorer · Settings · Software Centre · Security Centre   │
│ Hardware Manager · Update Manager · Recovery Manager · App Installer        │
├──────────────────────────────────────────────────────────────────────────────┤
│ KDE Plasma 6 desktop (plasmashell, KWin, KRunner, SDDM, themed applets)     │
├──────────────────────────────────────────────────────────────────────────────┤
│ Typed clients + D-Bus (session bus for user services, system bus for system)│
│ mzansi-appd (user)   mzansi-hwd   mzansi-pkgd   mzansi-secd   mzansi-recd   │
├──────────────────────────────────────────────────────────────────────────────┤
│ Polkit authorization · systemd units/sandboxing · AppArmor · user scopes     │
├──────────────────────────────────────────────────────────────────────────────┤
│ Ubuntu 26.04 LTS foundation                                                  │
│ Linux kernel · systemd · APT/dpkg · NetworkManager · PipeWire · BlueZ         │
│ UDisks2 · UPower · CUPS · fwupd · D-Bus · udev · GRUB · LUKS2 · EXT4/Btrfs    │
│ UFW/netfilter · AppArmor · Flatpak · Calamares/casper                        │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 3.2 Architectural invariants

1. **Ubuntu remains underneath.** Mzansi never forks the kernel or reimplements standard desktop infrastructure without an ADR justifying a verified gap.
2. **Descriptor separation.** Desktop presentation (Plasma/KCMs), Mzansi user services, privileged system services and kernel enforcement are distinct layers with explicit interfaces.
3. **Unprivileged by default.** Only `mzansi-pkgd`, `mzansi-secd` and `mzansi-recd` need privileged actions; they authenticate each mutation through polkit. `mzansi-appd` and `mzansi-hwd` never need root.
4. **No ambient authority for Wine.** Windows applications run as the user inside Bubblewrap + AppArmor under a per-invocation systemd user cgroup, with explicit filesystem/network grants.
5. **Optional services are optional at runtime.** The desktop, native applications and files remain usable if any Mzansi daemon is stopped, masked or crashed. The only feature lost is the one that daemon provides.
6. **Data stays local and typed.** SQLite (per-user registry) and signed read-only compatibility data replace a database server. Services own their data; other components use D-Bus, not direct database writes.
7. **Everything release-relevant is versioned and signed.** Source, package seeds, image configs, D-Bus interfaces, security policies, test suites and build scripts live in Git; outputs trace to a commit and pinned inputs.

### 3.3 Failure isolation matrix

| Failed/unavailable component | Expected user impact | Must still work |
| --- | --- | --- |
| `mzansi-appd` | Wine apps cannot launch/install; Wine pages show unavailable | Plasma, native apps, files, network, updates |
| `mzansi-hwd` | Hardware details/firmware pages unavailable | Desktop, networking, audio, files |
| `mzansi-pkgd` | Software Centre installs/updates and Update Manager unavailable | Desktop, existing apps, files, local Wine apps already installed |
| `mzansi-secd` | Security status/history pages unavailable; enforcement continues in kernel/UFW/AppArmor | Desktop, files, firewall, AppArmor enforcement |
| `mzansi-recd` | Snapshots/backup/restore/recovery tools unavailable; update may proceed with an explicit warning if no snapshot could be made | Desktop, files, updates (per policy) |
| Any widget/applet | Plasma shows its normal failure/removal behaviour | Rest of desktop |
| Mzansi installer app | Removing/inspecting EXE via GUI unavailable | All native OS functionality |

These are tested by stopping/masking units and booting/using the desktop (sections 11 and 12).

---

## 4. Services, privilege and data

### 4.1 Service register

Well-known bus names and interfaces are versioned, for example bus name `os.mzansi.Packages`, object `/os/mzansi/Packages`, interface `os.mzansi.Packages1`. Exact signatures are frozen in `engine/ipc/` in M3 and documented before implementation.

| Service | Bus, activation, privilege | Responsibilities | Primary consumers | Delivered |
| --- | --- | --- | --- | --- |
| `mzansi-appd` | Session bus, D-Bus activated, runs as the logged-in user | Installer inspection/invocation orchestration, runtime/prefix selection, sandbox argument construction, registry, shortcuts, file associations, launcher, uninstall/repair/backup, updater policy | App Installer, Start, Explorer, Software Centre, `mzansi` CLI | M4 |
| `mzansi-hwd` | System bus, systemd activated, dedicated unprivileged service user | CPU/GPU/RAM/storage/motherboard/network/Bluetooth/audio/USB/display/print inventory via sysfs, udev, standard D-Bus; capability and hardware-profile reporting; diagnostics hooks; firmware updates delegated to fwupd | Hardware Manager, Welcome, diagnostics | M3 |
| `mzansi-pkgd` | System bus, systemd activated, root with polkit on mutations | Catalogue queries (APT/Mzansi repos/Flatpak), install/remove/update transactions, update checks/history, channel/repo management, AppStream metadata, pre-update snapshot request to recd | Software Centre, Update Manager, Welcome, Software Centre runtime requests from appd | M3 |
| `mzansi-secd` | System bus, systemd activated, root with polkit on changes | Read security posture: UFW, AppArmor, LUKS, Secure Boot state, pending security updates, application permissions/sandbox summaries, download/security policy; recommendations; security event history from journal/audit sources; explicit confirmations for changes | Security Centre, Settings, Welcome | M3 |
| `mzansi-recd` | System bus, systemd activated, root with polkit on mutations | Btrfs root snapshot create/list/prune/rollback requests in recovery context, backup/restore via validated engine, boot repair, recovery USB creation, diagnostics bundle and logs | Recovery Manager, Update Manager pre-update request, `mzansi` CLI | M5; recovery-media/boot-repair validation in M6 |

**Non-services:** display, sound, networking, Bluetooth, printing, accounts, power management, firmware flashing and file indexing stay with Plasma KCMs and existing system D-Bus services. Mzansi aggregates and presents them.

### 4.2 Interface and security contract

- **Typed D-Bus only.** No method accepts a shell command, arbitrary executable, arbitrary APT option or unvalidated device path. Lists, enums, bounded strings and structured records are used.
- **Authorization.** Mutating system methods authenticate the caller using bus credentials and check a fine-grained polkit action. UI confirmation and polkit are both required for destructive operations. Details: [ADR-0004](../adr/0004-dbus-polkit-privilege-boundary.md).
- **QML boundary.** QML talks only to C++ view-models and typed client classes. QML does not launch processes, call privileged D-Bus directly or write arbitrary files.
- **No network listeners.** Mzansi services use local D-Bus only.
- **Systemd hardening.** Every unit has a documented sandboxing profile; `systemd-analyze security` is reviewed. Services use `WatchdogSec=`, restart limits and explicit dependencies; optional Mzansi units never block `graphical.target` or `multi-user.target`.
- **Logging.** Rust `tracing` to journald, structured fields (`service`, `version`, `operation_id`, `error_code`), no passwords/tokens, bounded logging of untrusted content. `journalctl -u <unit>` and `mzansi diagnose` are the support path.
- **Health.** Each service exposes a typed `Health` method and, where applicable, systemd watchdog notifications. Health is not just "process alive": it reports backend reachability (e.g. polkit/APT/DBus peer availability) and last operation errors without leaking secrets.
- **Errors.** Stable D-Bus error names and a Rust error taxonomy; user-facing text is produced by the UI from structured errors, not by parsing log strings.
- **APIs are versioned.** Breaking a D-Bus interface requires a new interface version and a migration plan for C++/Rust clients.

### 4.3 Data locations

| Data | Location | Owner / access |
| --- | --- | --- |
| Per-user application registry | `~/.local/share/mzansi/registry.sqlite` | `mzansi-appd`, mode `0700` dir / `0600` DB |
| Per-app prefix and icons | `~/.local/share/mzansi/apps/<app-id>/` | `mzansi-appd` and sandboxed app (only its own prefix) |
| User shortcuts | `~/.local/share/applications/mzansi-*.desktop`; optional copy under `~/Desktop` | `mzansi-appd` |
| File associations | `~/.config/mimeapps.list` entries managed with markers/validation | `mzansi-appd`, only user-confirmed |
| Compatibility database | `/usr/share/mzansi/compat/` (signed, read-only) | installed by package; read by appd/UI |
| System config / state / runtime | `/etc/mzansi/`, `/var/lib/mzansi/`, `/run/mzansi/` | owning daemon; tmpfs runtime cleaned on boot |
| Root snapshots (Btrfs) | `/@snapshots` or distribution-defined subvolume layout | `mzansi-recd` |
| Backups | User-selected external/local destination | `mzansi-recd`, encrypted where supported; keys via Secret Service |
| Logs | systemd journal | journald; persistent journal policy set in image/M7 |
| Development test keys | Outside Git, clearly non-production | local developer/CI only |

---

## 5. Repository and toolchain layout

### 5.1 Planned monorepo layout

Only `docs/` exists at planning time. Other directories are created at the milestone that first needs them; skeleton directories in M1 are empty or build-tooling only unless listed.

```text
mzansi-os/
├── README.md
├── docs/
│   ├── adr/                      # architecture decision records
│   ├── plans/                    # this plan
│   ├── project/                  # status, environment assessment
│   ├── foundation/               # Ubuntu foundation, package changes, licenses
│   ├── build/                    # build, signing, release and recovery runbooks
│   ├── user/                     # user documentation
│   ├── hardware/                 # hardware compatibility documentation
│   └── testing/                  # test plans and recorded evidence
├── engine/                       # Rust Cargo workspace
│   ├── Cargo.toml
│   ├── rust-toolchain.toml
│   ├── crates/                   # core, ipc, clients, pure domain/parser crates
│   ├── services/                 # mzansi-appd, -hwd, -pkgd, -secd, -recd
│   ├── cli/                      # mzansi CLI
│   └── vendor/ or vendoring step # offline Debian builds, license inventory
├── desktop/                      # CMake projects: C++/QML components and apps
│   ├── libmzansi-qt/             # shared Qt/C++ typed clients/models
│   ├── start-menu/               # Plasma applet
│   ├── taskbar-theme/            # panel layout/theme, small applets if justified
│   ├── explorer/
│   ├── settings-hub/             # plus Mzansi KCMs
│   ├── app-installer/
│   ├── software-centre/
│   ├── security-centre/
│   ├── hardware-manager/
│   ├── update-manager/
│   ├── recovery-manager/
│   └── welcome/
├── branding/                     # original SVG/icon/cursor/wallpaper/theme assets + registry
├── installer/                    # Calamares branding, config, modules, QML
├── packaging/                    # Debian packaging, package seeds, repo config, apt/polkit keys
├── image/                        # live-build config or fallback assembler, recovery image config, hooks
├── scripts/                      # Bash/Linux integration hooks (build/test/release)
├── tools/                        # Python orchestration, manifest/SBOM/release tooling
├── tests/                        # fixtures, VM harness, installer tests, security tests, benchmark scripts
└── .github/ or ci/               # CI definitions when hosting is chosen
```

### 5.2 Toolchain and versions

| Purpose | Baseline | Notes |
| --- | --- | --- |
| Linux builder | Ubuntu 26.04 LTS (WSL2 initially or Linux builder/container) | Clean checkout in ext4 working directory |
| Rust | Stable 1.93.1 (Ubuntu 26.04 archive) | Pinned via `rust-toolchain.toml`; `Cargo.lock` committed |
| C++/Qt | C++20 where supported, Qt 6.10.2, KDE Frameworks 6.24 | CMake + Ninja; `extra-cmake-modules`; no CXX-Qt dependency for critical paths |
| QML | Qt Quick 6 / Kirigami / Plasma components | `qmllint`, QML tests, no shell/process capability |
| Scripting | Python 3 (orchestration/tests), Bash (system hooks/integration) | ShellCheck on scripts; strict mode; no Python/Bash system engine |
| Packaging | Debian packaging tools, APT, GnuPG | Signed Mzansi repository |
| Installer | Calamares 3.3.14 | Branding/config in `installer/` |
| Image build | `live-build` candidate, direct casper/xorriso fallback | See [ADR-0006](../adr/0006-image-build-pipeline.md) |
| VM testing | QEMU 10.2.1 x86 with OVMF; TCG fallback | KVM acceleration to be confirmed in M1 |
| Source control | Git | Main branch + signed release tags; no secrets/artifacts in history |

CXX-Qt is evaluated only as an optional convenience for Rust↔Qt models. Critical system functionality does not depend on an experimental binding; typed D-Bus plus C++ client models is the primary integration path.

### 5.3 Coding and dependency standards

- Rust formatting (`rustfmt`), Clippy with warnings denied in CI, `cargo test`, `cargo deny`/advisory and license checks. Pure parsing crates get fuzz targets.
- C++/QML formatting/lint, Qt unit tests and QML tests; accessibility checks for user-facing apps.
- Shell scripts use `set -euo pipefail`, pass ShellCheck, quote paths and never build privileged shell strings from untrusted input.
- Python scripts pin dependencies in a requirements/lock file for the build tool; they are not installed on the target desktop.
- New dependencies require a reason, maintenance/license/security check and size consideration. Prefer established, maintained crates and KDE/Qt libraries already shipped by Ubuntu.

---

## 6. Desktop architecture

The full decision is [ADR-0002](../adr/0002-kde-plasma-6-shell-foundation.md). Key implementation points:

### 6.1 Shell and branding

- **Base session:** Plasma 6 Wayland via SDDM, with Ubuntu 26.04 packages. KWin handles window management, virtual desktops and effects; Mzansi supplies defaults, layout and shortcuts.
- **Boot/login presentation:** Plymouth theme, GRUB theme/config and SDDM QML theme with original Mzansi artwork. Signed boot binaries remain untouched.
- **Look and feel:** Mzansi global theme package containing colour scheme, Plasma style, window decoration, icon theme, cursor theme, wallpapers, splash and sound theme. Every asset has a source/license entry and no Windows-derived artwork.
- **Panel/taskbar:** Mzansi panel layout (Start button on the left, search/task view/pinned/running apps, Windows-style grouping and labels, tray and clock on the right) provided as a versioned Plasma layout/theme package. Plasma Task Manager is used for window buttons. Custom applets are built only where the M2 acceptance matrix shows a real gap.
- **Notification centre and quick settings:** start from Plasma's notification and Quick Settings components, themed and configured for Mzansi; build/extend only where required and record the upstream cost.
- **Mzansi Start:** C++/QML Plasma applet with pinned applications, frequent/recent apps, all-applications list, search, power/session controls, user profile and Settings shortcuts. Search uses Plasma/KRunner/application models; power actions use supported session D-Bus interfaces. Keyboard navigation and accessibility are acceptance criteria.
- **Desktop shortcuts:** XDG `.desktop` entries for native and Wine apps created through supported desktop-entry mechanisms; no writable `.desktop` execution from untrusted downloads.

### 6.2 Application shells

| Application | Backend/integration | Notes |
| --- | --- | --- |
| Mzansi Start | Plasma applet + application/session models + Start integration | Not a separate long-running daemon |
| Mzansi Explorer | KIO, Solid, KFilePlacesModel, Ark, Baloo/KRunner search, shared-mime-info; spike chooses dedicated app vs Dolphin-derived app | Must cover home/desktop/documents/downloads/pictures/music/videos, external/network locations, search, properties, archives, associations and Linux permissions |
| Mzansi Settings | Branded hub + Plasma System Settings/KCMs + Mzansi KCMs | Coverage matrix below is contractual |
| Mzansi Welcome | Qt Quick app over existing services + `mzansi-pkgd`, `mzansi-hwd` | First-login checklist, not a replacement for installer account creation |
| Mzansi Software Centre | Qt Quick + typed client to `mzansi-pkgd` | Distinguishes Ubuntu/Mzansi APT, Flatpak and Windows-via-Wine clearly |
| Mzansi Security Centre | Qt Quick + typed client to `mzansi-secd` | Status/recommendations/history; never claims antivirus protection |
| Mzansi Hardware Manager | Qt Quick + typed client to `mzansi-hwd` + fwupd | Read/inventory first; no Windows drivers under Wine |
| Mzansi Update Manager | Qt Quick + typed client to `mzansi-pkgd` | Check, download/install with progress, history, reboot notice, recovery link |
| Mzansi Recovery Manager | Qt Quick + typed client to `mzansi-recd` | Snapshots caveat is always presented clearly |
| Mzansi App Installer | Qt Quick + typed client to `mzansi-appd` | See section 7 |

### 6.3 Mzansi Settings coverage matrix

Every row must map to a packaged, working module tested in M2/M5. Missing or read-only items must be labelled; they do not silently disappear.

| Requirement | Planned implementation | Milestone |
| --- | --- | --- |
| Display | KScreen KCM (`kcm_kscreen`) | M2 |
| Sound | Plasma PA / PipeWire KCM | M2 |
| Network | plasma-nm KCM over NetworkManager | M2 |
| Bluetooth | Bluedevil KCM over BlueZ | M2 |
| Keyboard | Plasma keyboard KCM | M2 |
| Mouse | Plasma mouse KCM | M2 |
| Touchpad | Plasma touchpad KCM | M2 |
| Printers | KDE printer manager KCM over CUPS | M2 |
| Accounts | KDE Users KCM / AccountsService | M2 |
| Privacy | KDE privacy KCM(s) + Mzansi privacy page | M2/M3 |
| Security | Mzansi Security KCM backed by `mzansi-secd` | M3/M5 |
| Storage | Mzansi Storage page (UDisks2/SMART info) + validated partition-manager integration | M5 |
| Applications | Mzansi Applications KCM (defaults, permissions, Wine apps, sandbox grants) | M4/M5 |
| Updates | Mzansi Update KCM backed by `mzansi-pkgd` | M3/M5 |
| Accessibility | KDE Accessibility KCM + screen reader/contrast/zoom checks | M2 |
| Power management | Powerdevil KCM / UPower | M2 |

### 6.4 Explorer decision spike (M2)

A time-boxed spike compares:

- **A:** dedicated C++/QML Explorer on KIO/Solid/Ark/Baloo, reusing KDE libraries with no Dolphin fork; and
- **B:** Dolphin-derived application under GPL with Mzansi UX/branding and upstream sync plan.

The spike tests place navigation (including `smb://`, `sftp://`, `mtp`, external volumes), search, archive browsing/extraction, properties, thumbnail/icon handling, file associations and permission errors. The chosen path is recorded in an ADR before full implementation. GPL obligations are part of the evaluation.

---

## 7. EXE/MSI compatibility engine

This is the core product differentiator and the highest-risk subsystem. The binding architecture is [ADR-0005](../adr/0005-wine-per-app-isolation.md). The flow below is the required ordinary-user experience.

### 7.1 End-to-end installation pipeline

| Step | User-visible behaviour | Engine action | Modules | Failure/security rule |
| --- | --- | --- | --- | --- |
| 1 | User double-clicks `.exe`/`.msi` | MIME + content detection confirms real type; rejects mismatched/unknown files with explanation | `exe-file-detector`, `msi-file-detector` | Never rely on extension alone; bounded parsing; no execution |
| 2 | "Inspecting…" | Parse PE/COFF and MSI/OLE metadata, installer family heuristics, resources, CLR/.NET, architecture | `executable-inspector`, `architecture-detector` | Malformed files fail closed with diagnostics; parser fuzzed |
| 3 | Security summary | SHA-256; embedded/catalog signature verification; publisher extraction; signer trust state; file origin metadata if available | `signature-verifier`, security checks | Invalid/tampered signature blocks; unsigned/unknown signer warns; no verified-publisher claim without verification |
| 4 | Compatibility summary | Look up hash and metadata in signed compatibility DB for host arch; determine runtime, components, rating and known issues; show untested if absent | `compatibility-checker` | Ratings only from tested records; untested ≠ compatible |
| 5 | Runtime ready | Select tested Wine runtime/components; request installation from signed Mzansi repo through `mzansi-pkgd` (polkit) if missing | `wine-runtime-manager` | Runtimes/components only from signed packages; no arbitrary downloads or winetricks scripts |
| 6 | "Preparing…" | Create isolated prefix, metadata directory and app ID; record pre-install state | `prefix-manager`, `application-registry` | Never root; mode `0700`; prefix unique per app |
| 7 | Normal Windows installer wizard appears | Launch installer executable inside Bubblewrap + AppArmor under a transient systemd user scope; bind installer read-only; apply permissions | `installer-launcher` | No host home or session bus by default; network toggle visible; env sanitized |
| 8 | Progress window while user clicks through wizard | Wait for the entire cgroup to become empty, with timeout/cancel; stream safe status; capture exit outcome | `installation-monitor` | Handles launchers that spawn children and exit; cancel kills cgroup; no auto-approval of UAC prompts |
| 9 | "Finishing up…" | Diff prefix, scan Start Menu `.lnk`, uninstall registry entries and new PE files; extract name, version, publisher, icon; classify success/partial | `installation-monitor`, `executable-inspector`, `application-registry` | Do not register failed/cancelled installs; preserve logs for diagnosis; quarantine/cleanup on user request |
| 10 | "Installed" summary | Register application, prefix, runtime, hashes, manifest, icon, install source, permissions; create Start menu shortcut; optional desktop shortcut; user-confirmed file associations only | `application-registry`, `shortcut-manager`, `file-association-manager` | Shortcuts call `mzansi-launch <app-id>`, never `wine` directly; no silent default-association hijack |
| 11 | User launches from Mzansi Start or a file | `mzansi-launch` rehydrates runtime/env/permissions, launches under same sandbox/scope, tracks process state | `mzansi-appd`, `installer-launcher`/launch module | Permission changes require restart; sandbox failure means no launch |
| 12 | Later management | Uninstall (run vendor uninstaller in sandbox, optional explicit prefix deletion), repair (tested recipe), backup/restore prefix, update according to tested recipe | `application-uninstaller`, `application-repair`, `application-backup`, `application-updater` | Always confirmed; no auto-deletion; unverified updates refused |

All 17 named modules from the specification are represented: `exe-file-detector`, `msi-file-detector`, `executable-inspector`, `signature-verifier`, `architecture-detector`, `compatibility-checker`, `wine-runtime-manager`, `prefix-manager`, `installer-launcher`, `installation-monitor`, `shortcut-manager`, `file-association-manager`, `application-registry`, `application-updater`, `application-repair`, `application-uninstaller`, `application-backup`.

### 7.2 Detection and inspection requirements

- **EXE:** validate DOS/PE headers, machine type (x86, x64, ARM64, other), subsystem (GUI/console), CLR header, resources (version info, icons), signer data location, overlay/installer signatures for common families (NSIS, Inno Setup, InstallShield, WiX Burn, self-extracting wrappers) as heuristics only. Never execute to inspect.
- **MSI:** validate OLE compound file/MSI structure, summary information, tables needed for product name/version/manufacturer/architecture/launch condition, embedded cabinets/transforms, and signature location. Do not extract arbitrary CAB payloads outside bounded, safe temporary directories.
- **Limits:** bounded file size, symbol/string/table counts, nesting depth and memory; run on blocking worker threads; fuzz every parser with generated/mutated fixtures.
- **Architecture policy:** AMD64 host supports tested x86/x64 runtimes; other architectures are marked unsupported until tested. ARM64 policy is defined in [ADR-0008](../adr/0008-arm64-separate-milestone.md).

### 7.3 Signature, security and reputation checks

- Embedded Authenticode verification is the first capability. Catalog-signed MSI verification is investigated in a dedicated spike; until it is implemented and tested, the UI must report "catalog signature not verified" rather than implying trust.
- Signer states are explicit: `valid-trusted`, `valid-untrusted`, `unsigned`, `invalid`, `unsupported`. "Publisher" is shown as verified only for the trusted states. Invalid/tampered files are blocked by default.
- Unsigned installers are common for legitimate open-source software. Policy: clear warning, source/filename/hash display, deliberate user confirmation, and the install remains sandboxed. Security-sensitive settings may disallow unsigned installers; the reason is always shown.
- Local checks: hashes, PE anomalies, installer type mismatch, double extensions, password-protected/unreadable archives, known-bad hash list if shipped. Reputation lookup is designed as an optional, privacy-reviewed service; until then no online reputation claim is made.
- No antivirus claim is made. If ClamAV or another real engine is integrated later, it must be packaged, updated, tested and described with its actual capabilities/limits.

### 7.4 Sandbox and permissions baseline

| Resource | Default | Control |
| --- | --- | --- |
| Host OS runtime (`/usr`, libraries, fonts, Certificates) | Read-only, minimal needed set | Fixed by runtime profile |
| App prefix | Read-write, private to app | Always |
| Real home directory | Hidden | Explicit folder grants (Documents, Downloads, Pictures, Music, Videos, chosen folders, removable volumes) |
| Installer file during install | Read-only bind of selected file | Per install |
| Network | Visible permission, default applied by policy at install time | Per-app toggle enforced by network namespace |
| Display/GPU/audio/input | Minimal device/socket exposure needed by Wine | Fixed by runtime profile |
| Host session D-Bus | Not exposed by default | Only a filtered allowlisted proxy if a tested app requires it |
| System D-Bus | Never exposed | N/A |
| Root privileges | Never | N/A |

- Launch environment is constructed from scratch: fixed `PATH`, `WINEPREFIX`, runtime-specific `WINEARCH`, locale/timezone, sanitized `HOME` inside sandbox, per-app `WINEDLLOVERRIDES`/registry settings from the tested recipe, no inherited secrets or arbitrary caller variables.
- Bubblewrap + AppArmor + systemd user scope are all validated together at the start of M4. If one layer cannot be used, the limitation and compensating control are recorded and visible; unsandboxed execution is not a silent fallback.

### 7.5 Compatibility database and rating policy

The signed compatibility artifact contains one record per tested `(application, version, installer_type, host_arch)`. Required fields:

`id`, `application_name`, `publisher`, `version`, `architecture`, `installer_type`, `installer_sha256`, `host_arch`, `wine_runtime`, `required_components`, `known_problems`, `tested` (boolean), `rating` (`platinum|gold|silver|bronze|unsupported`), `installation_instructions`, `test_date`, `evidence_ref`, `schema_version`.

Rating meanings:

| Rating | Meaning |
| --- | --- |
| Platinum | Installs and runs through the default Mzansi flow with no observed issues in the tested scenarios |
| Gold | Runs well; minor non-blocking issues documented |
| Silver | Runs with notable issues or documented workarounds/steps within the graphical flow |
| Bronze | Installs/runs with major limitations; only specific tasks verified |
| Unsupported | Tested and fails or is blocked on this host architecture/runtime |
| *Untested* | No entry or `tested=false`; never shown as compatible and never given a compatibility rating |

Only controlled test records create ratings. The database is delivered/updated via the signed Mzansi repository. Schema validation, signature verification and test fixtures are part of M4.

### 7.6 M4 engineering spikes and acceptance tests

Spikes at the start of M4 (time-boxed, evidence recorded):

1. **Bubblewrap + Wine + systemd user scope on Ubuntu 26.04/Plasma Wayland** using a harmless test app; verify display, audio, GPU, network toggles, kill/cancel and shell integration.
2. **Installer observation/discovery** on generated NSIS EXE and WiX MSI fixtures, including launchers that spawn children and exit early.
3. **Signature verification path** for embedded Authenticode and catalog-signed MSI; decide Rust-native vs vetted helper implementation and document coverage.
4. **Icon/metadata extraction** from `.lnk`, PE resources and uninstall registry entries.

Acceptance tests are exactly the G4 list in [ADR-0005](../adr/0005-wine-per-app-isolation.md), using controlled fixtures in CI plus legally obtained real applications from official sources for the release-blocking manual/automated checks. Real applications are not redistributed in the repo or ISO.

---

## 8. Installation, storage and recovery

### 8.1 Installer architecture

- **Calamares 3.3.14** from Ubuntu 26.04, configured by a Mzansi package (`mzansi-calamares`, delivered in M6) with original branding/QML and no reliance on Kubuntu branding packages at runtime.
- **Live installer ISO:** boots via casper into a Plasma live session; Calamares launches from a desktop icon and/or autostart prompt. A local signed package repository is embedded or attached so installation can complete offline.
- **Required screens:** welcome, language, keyboard, network, time zone, user account, installation destination, partitioning, encryption, filesystem selection, progress, completion/summary. Destructive steps show the exact disks/partitions and require explicit confirmation.
- **Modules (planned):** welcome, locale, keyboard, network, timezone, partition, users, unpackfs, machine-id, fstab, bootloader, initramfs, luks key/swap handling, display manager (SDDM), network configuration, packages/local repository, shellprocess/systemd enablement, finished. The final module list is set only after a configuration prototype passes G6.
- **Post-install:** `/etc/os-release` Mzansi identity with Ubuntu compatibility IDs, Mzansi repo/keys, enabled Mzansi units (optional and failure-isolated), SDDM, Plymouth, first-login Welcome, Btrfs layout/snapshot timer if chosen, file association defaults.

### 8.2 Storage layouts (to be validated in M6)

Indicative layouts; Calamares/KPMcore capabilities and failure tests determine the exact supported matrix.

| Mode | Boot | Filesystem/encryption | Notes |
| --- | --- | --- | --- |
| Whole disk, EXT4 | UEFI GPT (ESP) and BIOS (`bios_grub`) | EXT4 root/home; optional LUKS2 (+ LVM as required) | Simple baseline |
| Whole disk, Btrfs | UEFI GPT (ESP) and BIOS | Btrfs subvolumes `@`, `@home`, `@snapshots`, `@log` on root; optional LUKS2 (+ LVM) | Snapshot-capable root; home/data caveats documented |
| Manual partitioning | UEFI and BIOS | User-selected valid combinations of EXT4/Btrfs/LUKS2 | Validation/preview before format/commit |
| Alongside Windows | UEFI (primary target for dual boot) | Reuse ESP; new root partition(s); optional LUKS2 | Only after explicit validation; see below |

- LUKS2 is full-disk encryption for the system and selected data volumes; swap handling avoids leaking hibernation data (encrypted swap or zram policy validated in M6).
- Btrfs snapshots cover the root subvolume by default. **Snapshots do not automatically protect user files outside snapshotted subvolumes, backups on external storage, or data on other disks.** The Recovery Manager and docs state this plainly.
- Whole-disk and manual modes are priority. Alongside-Windows is released only for configurations proven in M6.

### 8.3 Alongside-Windows safety policy

Before offering "install alongside Windows":

1. Detect Windows boot entries/ESP and NTFS partitions; detect BitLocker/device encryption, hibernation/fast-startup state, dirty NTFS and unsupported layouts.
2. If BitLocker, hibernation, dirty volumes or unknown layouts are present, do not shrink or modify automatically; explain the required user action and direct them to manual partitioning or firmware/Windows settings.
3. Prefer installing into existing unallocated space. NTFS shrinking is enabled only after ntfsresize/KPMcore validation on test images; never modify a partition without showing old/new sizes and getting explicit confirmation.
4. Never delete, format or overwrite a Windows partition/ESP without an additional explicit typed/informed confirmation naming the affected partition.
5. Test alongside-Windows using a legally licensed Windows evaluation installation in a VM and at least one physical dual-boot machine with a licensed Windows installation before release. Test BitLocker/hibernation refusal paths even if auto-shrink is unsupported.

### 8.4 Updates

- `mzansi-pkgd` checks Ubuntu/Mzansi APT repositories and Flatpak (if enabled), classifies security vs regular updates, and exposes progress/history via D-Bus.
- Before a system package transaction, pkgd requests a root snapshot from `mzansi-recd` if the root filesystem is Btrfs. If snapshotting fails, the user sees the failure and chooses whether to continue (policy recorded in UI/settings). EXT4 systems show that no system snapshot is available and point to backup.
- Package metadata and payload signatures are verified by APT; Flatpak uses its signed repo/ostree verification. Failed transactions are reported with logs; reboot-required is detected from the system state and shown with a non-blocking prompt. Users choose when to reboot.
- Flatpak updates do not silently replace Mzansi-signed runtime packages; Wine updates follow compatibility-tested runtime policy.

### 8.5 Recovery architecture

- **Mzansi Recovery Manager (installed system):** creates/lists/prunes root snapshots (Btrfs), backs up/restores selected user or system paths using a validated encrypted backup engine, repairs boot (GRUB/ESP), creates a recovery USB, runs diagnostics and exports recovery logs.
- **Recovery ISO (AMD64, later ARM64):** live recovery environment built from the same foundation, containing partition/filesystem tools, LUKS unlock, Btrfs snapshot rollback helper, backup/restore engine, boot-repair tooling, diagnostics, and a Recovery UI/CLI. It is not an installer by default.
- **Recovery USB creation:** downloads or accepts a local recovery ISO matching installed version/arch, verifies checksum/signature and writes only to an explicitly selected removable block device through a narrow polkit-authorized operation.
- **Boot repair:** identifies the installed root/ESP, mounts/chroots safely, reinstalls GRUB for UEFI or BIOS with explicit device targets, updates firmware boot entries and validates the result. Tested on broken-ESP/BIOS/NVRAM scenarios in VMs.
- **Snapshot rollback:** performed from the recovery environment (root offline), with pre-rollback snapshot and explicit confirmation. Root restore does not imply home/external data restore.
- **Backups:** selected paths, destination, schedule, encryption/passphrase storage (Secret Service), retention and restore tests. Engine choice is an open decision (section 14).

---

## 9. Security architecture

Security is designed in from M1 and audited in M7; it is not a final checklist.

| Security domain | Control | Evidence / gate |
| --- | --- | --- |
| Boot integrity | Canonical-signed shim/GRUB/kernel chain; Secure Boot never auto-disabled; OVMF SB tests | G1, G6, G7 |
| Disk encryption | LUKS2 full-disk encryption, initramfs unlock, no plaintext key files, tested suspend/reboot/hibernation policy | G6 |
| Mandatory access control | AppArmor profiles for privileged services; Wine sandbox profile; enforce-mode tests | G3, G4, G7 |
| Firewall | UFW default deny incoming / allow outgoing, enabled by default, status/change via secd + polkit, no silent disable | G3, G6, G7 |
| Repository/update integrity | Signed APT metadata, verified test transactions, separate channel keys, no unsigned fallback | G1, G3, G7 |
| Privilege management | Fine-grained polkit actions, caller verification, systemd hardening, destructive-op confirmations, no shell | G3, G4, G7 audit |
| Application isolation | Per-app Wine prefix, Bubblewrap, AppArmor, systemd user cgroup, permission toggles | G4, G7 |
| Credential storage | Secret Service/KWallet; installer/user authentication via system components; no plaintext passwords; redacted logs | G3, G6, G7 |
| Download inspection | Unprivileged bounded parsers, signature/hash checks, warnings, sandbox; no antivirus claims | G4, G7 |
| Temporary files | Per-service `PrivateTmp`, user temp dirs with restrictive modes, no predictable privileged temp paths, `O_TMPFILE`/`tempfile` where suitable | G3, G7 |
| Security logging/audit | journald structured logs, auth events, operation IDs, integrity of logs, secd history view | G3, G5, G7 |
| Supply chain | Pinned inputs, locked dependencies, vendored crates for builds, SBOM, license inventory, key custody, reproducible-build checks | G1, G3, G7 |
| Privacy | No telemetry by default; optional reputation/online services opt-in with disclosure; local-only default checks | G5, G7 |

**Threat model scope (initial):** untrusted downloaded installers and files, malicious/compromised Wine applications, tampered updates/repositories, unprivileged local processes attempting privileged operations, network attackers against listening services (none should exist), and accidental destructive user actions. Physical attacks beyond LUKS protections and hardware/firmware supply-chain attacks are documented as out of scope unless explicitly addressed later.

**Security review points:** M1 boot chain, M3 privilege/service audit, M4 sandbox penetration tests, M6 installer/storage abuse cases, M7 independent-style audit and key ceremony. Any critical/high finding is a release blocker.

---

## 10. Distribution, packaging and release management

### 10.1 Package groups

Planned package groups (exact names fixed during implementation):

- Base/branding: `mzansi-release` (os-release, keyrings, APT sources/pins, issue, repository config), `mzansi-desktop-config`, `mzansi-theme`, `mzansi-wallpapers`, `mzansi-sddm-theme`, `mzansi-plymouth-theme`, `mzansi-calamares`.
- Engine: packages for `mzansi-appd`, `mzansi-hwd`, `mzansi-pkgd`, `mzansi-secd`, `mzansi-recd`, `mzansi` CLI, shared libraries, D-Bus/polkit/systemd/AppArmor files; service user; compat DB; runtime packages.
- Compatibility: Wine runtime packages (starting from Ubuntu 26.04 Wine 10 baseline, built/published by Mzansi with signed metadata), runtime components, `mzansi-compat-db`, sample/test fixture packages excluded from production images.
- Desktop/apps: Start/taskbar packages, Explorer, Settings hub + KCMs, Welcome, Software Centre, Security Centre, Hardware Manager, Update Manager, Recovery Manager, App Installer.
- Recovery: recovery tooling package and recovery ISO configuration.

All Mzansi-built packages are built from this repository or pinned external sources with license review; modified upstream packages record their delta and source-availability plan.

### 10.2 Channels and signing

Follows [ADR-0007](../adr/0007-release-signing-and-channels.md):

- suites: `stable`, `beta`, `developer`, `security` (security always enabled; pre-release channels opt-in via explicit channel switch);
- offline root, role-separated signing subkeys, clearly non-production development keys;
- signed `InRelease`/release metadata; public keyring package in image; private keys never in Git, image, logs or packages;
- clean-keyring verification before publication; key rotation/revocation/compromise runbooks before production signing.

### 10.3 Image build and release pipeline

1. **Prepare builder:** clean Ubuntu 26.04 environment, pinned tool versions, build directory on ext4, non-production test repo if needed.
2. **Resolve inputs:** Mzansi packages from a clean tagged commit; Ubuntu packages from the timestamped snapshot; record lock/manifest.
3. **Build image:** live-build (or approved fallback) with Mzansi package lists, hooks, installer/recovery config, branding; embed local signed package repo for offline install where required.
4. **Emit metadata:** package manifest, SBOM, license inventory delta, build info (version, commit, date, arch, snapshot, tool versions), checksums, test report.
5. **Verify:** clean-environment rebuild comparison, checksum/signature verification, QEMU boot/install tests.
6. **Physical/USB test:** write to a dedicated USB device, boot on reference physical AMD64 hardware, run smoke/acceptance tests.
7. **Sign release:** release checksum/signature with production key through the approved ceremony.
8. **Publish:** images, signatures, SBOM, manifests, release notes, install/recovery docs; update repository channels.
9. **Post-release:** archive provenance, monitor issues, security response, plan patch releases.

**Release naming:** production examples `Mzansi-OS-1.0.0-amd64.iso`, `Mzansi-OS-1.0.0-arm64.iso`, `Mzansi-OS-1.0.0-recovery-amd64.iso`, `Mzansi-OS-1.0.0-recovery-arm64.iso`. Development builds use clearly pre-release names such as `Mzansi-OS-0.1.0-dev.<date>+git.<sha>-amd64.iso`; only artifacts that passed the corresponding gates may use a `1.0.0` name. ARM64 names appear only when ARM64 gates pass.

### 10.4 Licensing and SBOM

- Maintain `docs/foundation/LICENSE_INVENTORY.md` (created in M1) with package, version, license, source URL, modifications and redistribution notes.
- Generate SPDX or CycloneDX SBOM from the built image plus the Mzansi package set; include copyright notices and source offers/availability where required (GPL/LGPL, MPL, Qt/LGPL obligations, Wine, KDE, fonts, firmware).
- Review trademarks/names (including "Mzansi OS" and any geographic/community references) and Ubuntu/Canonical trademark usage before public release. Do not use Microsoft trademarks/assets or imply endorsement.
- Review every external Flatpak remote, Wine component, font and installer-test application for redistribution permission. No proprietary Microsoft payloads.

---

## 11. Testing, performance and quality gates

### 11.1 Test layers

| Layer | Scope | Tools/approach | When |
| --- | --- | --- | --- |
| Static checks | Formatting, lint, types, shell/static analysis, dependency/license/advisory scan | rustfmt, Clippy, cargo-deny/audit, CMake/QML lint, ShellCheck, Python lint | Every change |
| Unit tests | Pure logic, parsers, policy/validation, sandbox argument construction, registry migrations | `cargo test`, Qt Test | Every change |
| D-Bus/service integration | Real bus, polkit authorization, systemd activation, error/retry paths, health | private session/system bus harness in VM/container, `zbus`/dbus tools | Every change after G3 |
| Component GUI tests | QML/C++ models, Start/Explorer/Settings flows, keyboard/accessibility | Qt Quick Test, Qt Test, accessibility inspection | M2 onward |
| Image smoke tests | Boot to desktop, failed units, network/audio, service health, branding | QEMU with OVMF SB on/off and BIOS; serial/SSH/guest automation | Every image build |
| Install/recovery matrix | Partitioning, filesystems, LUKS2, bootloader, install/reboot, recovery | QEMU disk automation + manual staged checks | M6 onward |
| Compatibility tests | Generated EXE/MSI fixtures + legally obtained real apps; failure/malicious fixtures; sandbox | VM snapshots, recorded hashes/results | M4 onward |
| Security tests | Authz bypass, sandbox escape probes, firewall/AppArmor/Secure Boot checks, signature tamper tests, secret/log checks | dedicated suite + audit | G3, G4, G6, G7 |
| Fault injection | Stop/kill/mask each Mzansi service; break snapshot/boot; simulate full disk/network loss | VM + QEMU snapshot rollback | G3 onward |
| Performance | Boot, idle memory/CPU, app/installer launch | benchmark suite, fixed VM profiles/physical reference hardware | Baseline M1; G7; G8 |
| Hardware validation | Reference physical machines, firmware/graphics/network/USB/suspend | manual/scripted test matrix | G6/G7 AMD64; G8 ARM64 |

### 11.2 Required coverage mapped to gates

| Required test area | Milestone/gate |
| --- | --- |
| Rust services, D-Bus communication, user permissions, service failure | M3 / G3 |
| Desktop integration, Start/taskbar/Settings/Explorer, accessibility basics | M2 / G2; M5 / G5 |
| Application installation/removal, Wine prefix isolation, EXE detection, MSI detection, shortcuts, file associations | M4 / G4 |
| Software updates and recovery options | M3/M5 / G5; M6/G6 |
| Security policies, authorization, firewall, AppArmor, signed repos | M3/G3, M4/G4, M6/G6, M7/G7 |
| Disk encryption, bootloader installation, partitioning, plus failed-install recovery | M6 / G6 |
| Network connectivity | M1/G1 (live), M6/G6 (installed, wired/wireless where hardware exists) |
| Hardware detection | M3/G3, physical validation M7/G7 |
| Malicious/invalid installer fixtures and failed installations | M4/G4, security regression M7/G7 |
| Legally obtained real Windows applications | M4/G4, re-run on final candidate M7/G7 |
| Performance measurements | M1 baseline, M7/G7, M8/G8 |
| ARM64 compatibility | M8 / G8 |

### 11.3 Test fixture and application policy

- **Controlled installers:** build our own NSIS/Inno-style EXE and WiX MSI fixtures from open-source toolchains with harmless payloads, at least one signed with a non-production test certificate and variants that are unsigned/tampered/malformed. These are test fixtures, clearly not production-signed software.
- **Signature fixtures:** self-generated test CA/certificates; verify valid, expired, revoked, wrong-chain, tampered and unsigned cases. Test certificates/keys stay in test fixtures scope and are never accepted as production trust.
- **Real applications:** obtain only from official publisher sources under their licenses; record name, version, download URL, SHA-256, date, host arch, runtime and result. Do not commit or redistribute binaries unless the license permits it and legal review approves. No compatibility rating without this record.
- **Hostile fixtures:** generated malformed/oversized/deeply nested files and sandbox-escape probes; avoid live malware in the repository. Any real malware research happens only in an isolated lab, outside normal CI.
- **Automated GUI/installer tests:** use accessibility/keyboard automation inside VMs where reliable, plus recorded manual test scripts as evidence. Automated and manual results are labelled separately.

### 11.4 Performance measurement

Baselines and release measurements use recorded, reproducible methods:

- **Environments:** QEMU/KVM VM profile with fixed vCPU/RAM/disk (and TCG noted if KVM unavailable), plus a named physical reference AMD64 machine; ARM64 equivalent in M8.
- **Metrics:** firmware/GRUB to SDDM, SDDM login to usable desktop (panel and desktop interactive), idle RAM (PSS/RSS and available memory after a fixed settle period), idle CPU, cold/warm launch of Start/Explorer/Settings/Software Centre and a reference installed Windows app, install time for a reference MSI/EXE fixture, update metadata refresh time.
- **Control where practical:** compare against the same Ubuntu/Kubuntu 26.04 package baseline under the same VM/hardware profile to separate foundation cost from Mzansi additions.
- **Recording:** results stored as machine-readable files under `docs/testing/performance/` with environment metadata. No public performance claims are made before measurements exist.

### 11.5 Quality gates

| Gate | Milestones | Required result |
| --- | --- | --- |
| G0 | Planning | Inspected environment, plan, ADRs, honest status, identified risks |
| G1 | M1 | Reproducible AMD64 foundation build, bootable development ISO under UEFI SB on/off + BIOS, live Plasma, signed test repo, Cargo/QML toolchain bootstrap, docs |
| G2 | M2 | Mzansi desktop experience acceptance matrix passes on the G1 image |
| G3 | M3 | Rust engine services, D-Bus/polkit boundaries, health/logging, packaging, failure isolation tests pass |
| G4 | M4 | Release-blocking EXE/MSI acceptance flow passes end-to-end with isolation/security evidence |
| G5 | M5 | All Mzansi applications work against real backends with honest labels/caveats |
| G6 | M6 | Installer + installed-system + recovery matrix passes (UEFI/BIOS, EXT4/Btrfs/LUKS2, manual, validated dual-boot, boot repair, restore) |
| G7 | M7 | Security audit, production signing, automated tests, performance, docs, physical validation, signed 1.0.0 AMD64 artifacts |
| G8 | M8 | ARM64 build, boot, desktop/apps/install/recovery on validated hardware, signed artifacts, honest Wine/translation coverage |

A gate review records: criteria, evidence links, unresolved defects with severity, explicit deviations, and go/no-go decision. Critical/High security defects, unmet release-blocking criteria, untested compatibility claims or missing signed-artifact metadata are automatic no-go.

## 12. Milestones and work packages

Milestones follow the required order. The default is gate-by-gate. After G1, M2 (desktop) and M3 (engine) may overlap only with separate owners and only when their shared toolchain/packaging dependencies are stable; no milestone is declared complete before its gate passes. M4 cannot claim compatibility without G4 evidence; M6 cannot ship an unvalidated destructive disk feature; M7 cannot release with unmet G4/G6 criteria.

To retire risk early without skipping milestones, time-boxed feasibility spikes for later high-risk work (for example Calamares storage/boot or the Wine/Bubblewrap/Plasma combination) may run once G1 has passed. They produce only evidence and ADR input; they do not ship features, add product dependencies or satisfy later gate criteria.

| Milestone | Indicative size | Primary dependency | Gate |
| --- | --- | --- | --- |
| M0 Planning | Complete | Environment inspection | G0 |
| M1 Foundation | Medium | Builder/tooling bootstrap | G1 |
| M2 Mzansi desktop | Large | G1 | G2 |
| M3 Rust engine | Large | G1 | G3 |
| M4 EXE/MSI compatibility | Extra large (highest risk) | G1, G3 core services; M2 for file-manager/appearance integration where needed | G4 |
| M5 Mzansi applications | Large | G2, G3, G4 (appd for Software Centre/Recovery integration) | G5 |
| M6 Installer and recovery | Large | G1, G3, G5 (recd/Recovery Manager), M2 desktop | G6 |
| M7 Security and release | Medium | G4, G5, G6 | G7 (1.0.0 AMD64) |
| M8 ARM64 | Extra large | G7 and ARM64 resources | G8 |

Sizes are relative planning aids, not calendar commitments. Re-baseline after G1 using measured build/test times.

---

### Milestone 0: Planning

**Status:** Completed 2026-12-25.

- Inspected repository and development environment without modifying external systems beyond `apt-get update` in WSL2.
- Produced this plan, environment assessment, Ubuntu foundation, eight ADRs, README and milestone tracker.
- Recorded open decisions and risks; established that no product code, ISO or test evidence exists yet.

**Gate G0 evidence:** the documents in this repository.

---

### Milestone 1: Operating System Foundation

**Goal:** establish a reproducible AMD64 foundation, prove the toolchains, and produce the first bootable development ISO. Follows the first-task order in the specification: repository structure, Cargo workspace, C++/QML environment, Ubuntu foundation documentation, AMD64 pipeline, first ISO, build documentation, QEMU test, milestone tracking.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M1.1 | Repository and toolchain bootstrap: create target directories; Cargo workspace with pinned `1.93.1`, a minimal real `mzansi-core` types/errors crate with unit tests, workspace lint config, `Cargo.lock`; CMake/Qt 6/KF6/QML smoke project built and tested offscreen; formatting/clippy/QML lint commands | `engine/` skeleton passing `cargo test`, `desktop/` toolchain smoke test passing, build scripts documented |
| M1.2 | Builder bootstrap: WSL2 non-root dev user and ext4 build directory, dependency install script, KVM/QEMU capability check, host memory guidance, clean-builder validation | `scripts/build/` bootstrap/check scripts; environment check output recorded |
| M1.3 | Foundation and package seed: resolve a pinned Ubuntu 26.04 archive snapshot; select minimal Plasma 6/SDDM/NetworkManager/PipeWire/KDE base packages; decide snapd presence by dependency evidence; create `mzansi-release` (os-release identity, keyring, APT source/pin config, issue) and package-change/license seed docs; generate local non-production signing key outside Git | pinned snapshot manifest, package seeds, `PACKAGE_CHANGES.md`, license inventory seed, signed local repository |
| M1.4 | Boot chain and minimal live session: Ubuntu-signed shim/GRUB/kernel chain, UEFI + BIOS GRUB config, casper live boot, non-root live user and SDDM autologin, Plasma 6 Wayland defaults, minimal original dev branding (Plymouth/SDDM/wallpaper/os-release) | boot configuration, minimal theme package(s), original asset sources/licenses |
| M1.5 | Image assembly: implement the ADR-0006 candidate (`live-build`) or record its failure and use the fallback; single documented build command; embed local signed repo; emit hybrid ISO, SHA-256, version/build info, package manifest, SBOM seed, build log | first development image, e.g. `Mzansi-OS-0.1.0-dev.<date>+git.<sha>-amd64.iso` (name provisional), artifacts in out-of-tree directory |
| M1.6 | QEMU verification and baseline: boot UEFI with Secure Boot on and off, UEFI without SB, and legacy BIOS; verify desktop, non-root live user, networking (DHCP/virtio), virtual audio, no failed critical units; confirm KVM or document TCG timing; collect boot/idle baseline | test report with QEMU commands, serial logs, screenshots, failed-unit output, baseline metrics |
| M1.7 | Documentation and gate review: build-from-clean instructions, troubleshooting, known issues, updated status, package delta, reproducibility notes; review against F1–F7 and G1 | `docs/build/BUILD.md`, M1 test report, G1 go/no-go record |

**Exit criteria (G1)**

1. A clean builder following the documented steps produces the ISO with one command sequence and no undocumented manual edits.
2. The ISO boots in QEMU under UEFI Secure Boot enabled, UEFI Secure Boot disabled and legacy BIOS (or BIOS limitation proven with documented fallback/evidence) to a usable Plasma 6 Wayland live desktop.
3. Live session runs as a non-root user; virtio networking obtains connectivity; virtual audio is enumerated; no critical unit has failed; Mzansi-added optional units do not exist yet or do not block boot.
4. The image consumes only the pinned/local signed repository for Mzansi packages, and an intentionally corrupted/unsigned test repository is rejected.
5. ISO metadata, SHA-256, package manifest, SBOM seed and package-change list are emitted and match the built image.
6. Cargo workspace tests, linting and the C++/QML smoke build tests pass with pinned toolchains; they are **not** claimed as product features.
7. G1 evidence is recorded and status is updated with tested vs untested items.

**Explicitly out of scope for M1:** Calamares/installer, Mzansi Start/Explorer/Settings/applications, Rust product services, EXE/MSI support, recovery ISO, ARM64. Do not mark M2–M8 work complete early.

**Primary risks:** `live-build` compatibility on 26.04; snapshot service access; KVM not actually working; WSL RAM; Secure Boot chain mistakes; choosing a package seed that pulls unexpected snaps/packages. Mitigation: time-boxed assembler spike, fallback plan, package/dependency inspection and tests, early boot validation.

---

### Milestone 2: Mzansi Desktop

**Goal:** deliver the Mzansi desktop experience on top of Plasma 6 without replacing stable desktop infrastructure.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M2.1 | Design system and asset register: original logo/wordmark usage, colour/typography, icons/cursors/wallpapers/theme sources and licenses | `branding/` assets + license registry; no Windows-derived assets |
| M2.2 | Branded shell presentation: Plasma global theme, SDDM QML theme, Plymouth theme polish, GRUB theme (signed chain safe), Mzansi panel layout, window decoration, splash, sounds; package as debs | theme/layout packages installed on live ISO |
| M2.3 | Mzansi Start applet: pinned, recent/frequent, all apps, search, power/session, user profile, Settings shortcuts; keyboard/accessibility; typed C++/QML models; no shell | applet source, tests, live-ISO demonstration |
| M2.4 | Taskbar/tray/notification centre/quick settings/virtual desktops: acceptance matrix vs Plasma components; configure/theme first; build custom applets only for documented gaps; Windows 10-style window grouping/labels/layout | acceptance matrix with pass/fail and gap ADRs |
| M2.5 | Explorer spike and implementation: run the A/B spike, record ADR; implement home/desktop/documents/downloads/pictures/music/videos, external and network locations, search, properties, archive management, file associations, permission errors; reuse KIO/Solid/Ark/Baloo | ADR update + Explorer app + test evidence on live ISO |
| M2.6 | Settings hub and KCM integration: branded hub, standard categories from section 6.3 (display, sound, network, Bluetooth, keyboard, mouse, touchpad, printers, accounts, accessibility, power, privacy skeleton), deep links; Mzansi pages needing backends are added when backends exist and are not faked | Settings coverage matrix with M2 rows passed |
| M2.7 | Desktop integration, polish and regression: default MIME/app associations, desktop icons/places, locale/input basics, accessibility check, performance sanity, rebuild + QEMU regression, documentation | G2 test report, screenshots, updated status |

**Exit criteria (G2)**

1. Live ISO reaches the Mzansi-branded SDDM/Plasma session; assets are original or license-reviewed.
2. Start menu performs every listed function and launches native apps; panel/taskbar/tray/notifications/quick settings/virtual desktops meet the M2 acceptance matrix; any custom component is documented.
3. Mzansi Explorer meets its requirement list (including network/external locations, archive handling, search, properties and a permission-denied case); the file-manager approach ADR is accepted.
4. Standard Settings rows in section 6.3 are reachable and functional; remaining rows have an explicit owner/milestone (M3/M4/M5) and are shown as not yet available rather than as working.
5. Desktop tests (QML/C++), smoke tests and M1 regression pass; no blocking regression in boot, networking or live user setup.

**Out of scope:** Mzansi backend services, Wine apps and the Mzansi KCMs that depend on them; installer.

**Primary risks:** Explorer scope and KIO/QML complexity; Plasma theme/applet API drift; accessibility gaps. Mitigation: spike decision early, reuse KDE components, test in the actual Plasma 6.6 session.

---

### Milestone 3: Rust System Engine

**Goal:** build the Rust service foundation, deliver `mzansi-hwd`, `mzansi-secd` and `mzansi-pkgd`, and establish the privilege, packaging, logging and failure-isolation patterns reused by later services.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M3.1 | Workspace expansion and standards: domain/error/ID conventions, dependency admission, `Cargo.lock`, vendoring for offline builds, license/advisory checks, fuzzing setup where relevant | engine crates, audit report, conventions doc |
| M3.2 | IPC and clients: versioned D-Bus interface definitions (XML/zbus source of truth), shared Rust client, `mzansi` CLI skeleton with diagnostics/health, D-Bus test harness | interface docs + generated/client tests |
| M3.3 | Service framework: systemd unit template (hardening, restart, watchdog, ordering), D-Bus policy, polkit action pattern, caller verification, AppArmor profile pattern, tracing/journald logging, health and error model, opt-in failure isolation | framework code + security tests |
| M3.4 | `mzansi-hwd`: inventory CPU/GPU/RAM/storage/motherboard/network/Wi-Fi/Bluetooth/printers/audio/USB/displays using sysfs/udev/standard D-Bus; capability/hardware profile; fwupd delegation; fixture/fake-sysfs tests + real VM tests | hwd service package + tests |
| M3.5 | `mzansi-secd`: collect UFW, AppArmor, LUKS, Secure Boot, pending security update and permission state; history from journal/audit sources; recommendations; polkit-protected safe changes (e.g. firewall policy, never silent disable); explicit no-antivirus representation | secd package + tests |
| M3.6 | `mzansi-pkgd` backend evaluation and implementation: evaluate PackageKit/libapt/Flatpak interfaces; implement catalogue/search, install/remove/update, progress/events, history, update checks, channel/repo config, Flatpak if enabled; no raw caller arguments; pre-update snapshot hook left ready for recd | pkgd package + mocked and real repo transaction tests |
| M3.7 | Packaging/repository integration: Mzansi debs, test-repo publishing, install/update/remove on the live image, APT metadata signature verification, D-Bus activation, systemd enablement | packages consumed from signed test repo on rebuilt ISO |
| M3.8 | Failure/authz/integration tests and docs: unauthorized/cancelled polkit calls, service stop/kill/mask matrix, logs/health, `systemd-analyze security`, D-Bus docs, developer/service docs | G3 test report + docs |

**Exit criteria (G3)**

1. `mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd` install from the signed test repo, activate/start cleanly and answer health calls; `mzansi` CLI can inspect them.
2. Unauthorized mutating calls fail; authorized calls work through polkit; no API accepts raw commands; static checks show no shell interpolation of untrusted data.
3. Stopping/killing/masking each service leaves the desktop, files, networking and native apps working; the affected UI reports unavailability cleanly.
4. Hardware inventory matches QEMU devices and at least one physical test where available; security status reflects real UFW/AppArmor/LUKS/Secure Boot state; package transactions install/update/remove a real test package with signature verification.
5. Unit, D-Bus integration, failure-mode, fuzz/smoke security tests and package/license advisory checks pass; logs are structured and contain no test secrets.

**Out of scope:** `mzansi-appd` (M4), `mzansi-recd` (M5), GUI apps for these services (M5), production keys.

**Primary risks:** polkit caller verification complexity; privileged code bugs; PackageKit availability/behavior; service scope creep. Mitigation: framework first with security tests, native APIs over commands, audit-friendly separation.

---

### Milestone 4: EXE and MSI Compatibility

**Goal:** deliver the release-blocking ordinary-user flow for installing and running supported Windows EXE/MSI applications with real isolation and honest compatibility data.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M4.0 | Time-boxed spikes: (a) Bubblewrap + AppArmor + systemd user scope + Wine 10 on Plasma Wayland/X11; (b) NSIS/WiX fixture observation and discovery; (c) embedded Authenticode vs catalog-signed MSI verification; (d) icon/metadata extraction; record results and any ADR updates | spike report + go/no-go decisions; blocked items explicitly resolved or scoped out with UI honesty |
| M4.1 | Detection/inspection crates: EXE PE/COFF and MSI OLE parsing with strict bounds, architecture, subsystem, CLR, installer heuristics, metadata/resources; fuzz targets and corpus | pure crates + tests/fuzz results |
| M4.2 | Signature and security checks: embedded Authenticode verification, catalog-MSI capability as validated, signer states, hashes, malformed/anomaly checks, policy outcomes; no antivirus claims; reputation interface left optional | module tests + signed/tampered/unsigned fixtures |
| M4.3 | Compatibility DB + checker: schema validation, signed artifact, arch-keyed lookup, rating policy, packaging and update path via repo; fixtures for untested entries | compat DB package + schema/signature tests |
| M4.4 | Runtime + prefix management: runtime IDs/catalogue from signed packages (Ubuntu Wine 10 baseline), component allowlist, prefix creation/versioning, cleanup policy, runtime health checks; runtime install via pkgd/polkit | runtime/prefix modules + tests with test runtime package |
| M4.5 | Sandbox and process supervision: construct Bubblewrap/AppArmor/systemd user-unit invocation from registry data; sanitized env; permissions (network, folders); launch/install/cancel/kill; no host bus/home; fallback policy enforced | sandbox profile + isolation/escape tests on Wayland and documented session |
| M4.6 | Installer monitor, discovery and registry: wait for cgroup exit; prefix diff; scan `.lnk`, uninstall registry entries, PE files, icon extraction; success/partial/failed classification; SQLite registry + migrations | installed-app discovery tests on EXE/MSI fixtures |
| M4.7 | Desktop integration: `.desktop` shortcuts, optional desktop shortcut, icon install/cache refresh, Start visibility, allowlisted user-confirmed file associations, `mzansi-launch`, MIME handler registration for EXE/MSI double-click | integration tests + manual click-through evidence |
| M4.8 | Lifecycle: uninstaller via vendor uninstaller + explicit prefix deletion, repair policy, per-app backup/restore, update policy (no unverified auto-updates) | lifecycle tests incl. failed uninstall/repair |
| M4.9 | Mzansi App Installer GUI + Explorer/file-manager hand-off: summary/warnings/progress/cancel/completion, runtime installation, honest untested/unsupported messaging, error diagnostics; no Wine UI required from user | QML app + GUI tests + scripted/manual walkthrough |
| M4.10 | Acceptance and hostile-fixture tests: two-app isolation, home/network denial, tampered/invalid fixtures, failed/cancelled install cleanup, download double-click flow with real legally obtained EXE + MSI, service-failure test; record hashes/dates | G4 evidence package, including the release-blocking acceptance recording/checklist |

**Exit criteria (G4)**

Exactly the seven validation requirements in [ADR-0005](../adr/0005-wine-per-app-isolation.md), including the release-blocking double-click acceptance flow for a supported real EXE and MSI on a freshly built ISO, isolation/no-root/no-home/network-deny tests, tampered-file blocking, failed-install cleanup, desktop independence and evidence-backed compatibility entries. A failure in any one of these means G4 is not passed and M5/M6 do not start in a way that depends on it.

**Out of scope:** x86/x64 Windows apps on ARM64, claiming all Wine applications work, automatic updates from untrusted installers, vendor support contracts.

**Primary risks:** sandbox + Wine + desktop integration incompatibility; installer discovery edge cases; signature verification gaps; real-app licensing/availability. Mitigation: M4.0 spikes first, fixtures built in-project, limited honest compatibility catalogue, staged test apps.

---

### Milestone 5: Mzansi Applications

**Goal:** deliver all user-facing Mzansi applications against real backends, with honest labels and no placeholder functionality.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M5.1 | `mzansi-recd` core + Recovery Manager: Btrfs root snapshots (create/list/prune), encrypted backup/restore using the chosen validated engine, diagnostics bundle, recovery logs, explicit snapshot caveat UI; boot-repair and recovery-USB functions built behind typed/polkit-protected interfaces and tested where possible, with full recovery-environment validation in M6 | recd service + Recovery Manager app + backend tests |
| M5.2 | Mzansi Software Centre: AppStream-based catalogue, Ubuntu/Mzansi APT + Flatpak + Windows-via-Wine labels, descriptions/screenshots/icons/versions, install/update/remove via pkgd, progress/errors; ratings only from legitimate sources, compatibility from compat DB; Windows entries link to official sources/installer flow unless redistribution is legally approved | Software Centre app + tests + catalogue policy doc |
| M5.3 | Mzansi Security Centre (+ Security KCM): UFW, AppArmor, LUKS, Secure Boot, application permissions/sandbox grants, security updates, download-security policy, recommendations, event history; explicit confirmations; no antivirus claim | Security Centre app + tests |
| M5.4 | Mzansi Hardware Manager: all hardware categories via hwd, driver/firmware state via fwupd, link to supported driver mechanisms; no Windows drivers under Wine | Hardware Manager app + QEMU/physical report |
| M5.5 | Mzansi Update Manager (+ Update KCM): checks, security vs regular updates, download/install progress, history, reboot-required notifications, pre-update snapshot integration with recd, recovery entry point | Update Manager app + tests including failed update recovery path |
| M5.6 | Mzansi Welcome: first-login flow for language, network, account guidance/add-account link, privacy, update check, driver check, introduction; integrates with installer-created account (not a duplicate account store); test on installed VM once M6 available, live-ISO fallback before then | Welcome app + tests; first-boot test evidence in M6 |
| M5.7 | Application KCM/full Settings coverage, accessibility review, error/empty/loading states, application packaging, docs, integration tests | updated coverage matrix; G5 test report |

**Exit criteria (G5)**

1. Every Mzansi application listed in section 6.2 exists as a packaged Qt/C++/QML app wired to real services. No page shows fabricated hardware, security, update, backup or compatibility data.
2. Software Centre distinguishes native APT, Flatpak (if enabled, clearly third-party), Mzansi repo and Windows-via-Wine; installs/removes/updates a real test package and launches an installed Windows app through the M4 flow.
3. Security Centre reports real states and performs an authorized safe change with confirmation; it never claims antivirus protection. Hardware Manager reports the QEMU hardware set and real firmware states. Update Manager checks and installs a real update from the test repo, shows history and handles a failed transaction.
4. Recovery Manager creates/lists a real Btrfs root snapshot in a Btrfs VM, runs a backup/restore round trip for test data, exports diagnostics/logs, and displays the snapshot/user-data caveat. Boot repair/recovery USB are tested at G6; they are not claimed complete before then.
5. Welcome runs through its flow, Settings coverage is complete for all rows in section 6.3 (or a row is explicitly blocked with a documented product gap and accepted deviation), accessibility basics pass and app tests/lints pass.

**Out of scope:** first-boot behavior on an installed disk (validated in M6), production signing.

**Primary risks:** backend/UI contract drift, scope explosion in Software Centre catalogue sources, privacy of any online rating/reputation service. Mitigation: typed clients, one vertical slice per app, local-only defaults.

---

### Milestone 6: Installer and Recovery

**Goal:** make Mzansi OS installable, bootable after installation, and recoverable, with destructive operations proven safe.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M6.1 | Calamares integration: `mzansi-calamares` package with original branding/QML, required screens, module configuration, local offline repo; QEMU prototype install early to surface issues | installer package + branding + config |
| M6.2 | Storage/partitioning: validated whole-disk EXT4 and Btrfs layouts, LUKS2 setup/initramfs, BIOS/UEFI bootloader install, manual partitioning safety checks, disk/partition previews, explicit confirmations | partition/boot tests + safety review |
| M6.3 | Installed-system integration: post-install repo/keyring, SDDM, services enablement, Welcome first-login, snapshot timer/layout, file associations, default apps; installed system boots to working desktop | installed VM smoke tests for each layout |
| M6.4 | Alongside-Windows (gated): detection, refusal paths (BitLocker/hibernation/dirty/unsupported), unallocated-space install, validated NTFS shrink only if proven, explicit confirmation, legally licensed VM/physical dual-boot tests | dual-boot validation report or documented unsupported status; never destructive without consent |
| M6.5 | Recovery ISO and recovery workflows: build recovery ISO from foundation; complete/validate recd boot repair, snapshot rollback from offline recovery environment, backup restore, recovery USB creation, diagnostics/logs; update/rollback integration | recovery ISO + recovery test report |
| M6.6 | Install/recovery test matrix and docs: UEFI Secure Boot on/off, BIOS, EXT4, Btrfs, LUKS2, manual, alongside, failed install, broken boot repair, rollback/restore, recovery USB; user install/recovery documentation | G6 test report + docs/user install/recovery guides |

**Exit criteria (G6)**

1. Installer ISO installs successfully in QEMU for all supported primary matrix entries: UEFI (Secure Boot on and off) with EXT4, Btrfs and LUKS2-encrypted variants; BIOS where supported; manual partitioning case; each installed system boots to SDDM, logs in, reaches the working Mzansi desktop, and passes first-login Welcome checks.
2. Destructive operations require explicit confirmation; tests show Windows partitions/ESP are preserved or the operation refuses safely. Alongside-Windows passes only for validated configurations and has explicit refusal evidence for BitLocker/hibernation/dirty/unrecognized layouts.
3. Recovery ISO boots; boot repair, Btrfs root rollback from recovery, backup/restore and recovery USB creation pass in test scenarios. Recovery logs and the snapshots caveat are verified.
4. Failed/interrupted installs do not leave the target presented as successfully installed; retry/recovery path is documented/tested.
5. Installer/recovery are built entirely by the automated image pipeline from the repo; user documentation covers installation, dual boot, encryption, updates, backup and recovery.

**Out of scope:** TPM-backed automatic unlock (not required; future ADR), unsupported Windows layouts, ARM64 installer/recovery (M8).

**Primary risks:** Calamares/LUKS2/Btrfs/LVM combinations on 26.04; dual-boot safety; boot repair in varied firmware. Mitigation: early prototype, conservative supported matrix, refusal over risky automation, VM snapshots for recovery testing.

---

### Milestone 7: Security and Release Preparation (AMD64 1.0.0)

**Goal:** audit, harden, validate and release Mzansi OS 1.0.0 for AMD64 through a controlled signing and release process.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M7.1 | Security audit and threat-model review across services, D-Bus/polkit, Wine sandbox, installer/storage, update and recovery flows; sandbox penetration tests; dependency vulnerability/license scan; fix all critical/high issues | security audit report + remediation records |
| M7.2 | Production signing: key ceremony, offline root, role-separated subkeys, CI isolation, signing/revocation runbooks, public keyring package, signed production repositories | key ceremony record (secrets not recorded), signature verification evidence |
| M7.3 | CI/reproducibility/performance: automated pipeline for lint/unit/integration/image/VM tests; clean rebuild comparison; final benchmarks vs baseline; release-blocking defect triage | CI run record, reproducibility report, benchmark report |
| M7.4 | Legal/compliance/documentation: license inventory, SBOM, source-availability/source offers, trademark review, third-party notices, developer/user/hardware/release/deployment/recovery docs complete | compliance sign-off, SBOM, docs set |
| M7.5 | Release candidate and validation: build RC from tagged commit; full G4 acceptance rerun on final candidate; QEMU full matrix; physical AMD64 reference hardware (UEFI SB on/off, BIOS, graphics classes, wired/wireless where available, USB boot, suspend/resume/audio/network smoke); USB write/boot test | RC test report incl. physical hardware and USB results |
| M7.6 | Release and publication: sign checksums/artifacts, verify in a clean environment, publish ISO + all required metadata to stable channel, archive provenance, write release notes | signed 1.0.0 AMD64 artifacts and publication record |

**Exit criteria (G7)**

1. Zero open critical/high security findings; all G4/G6 release-blocking criteria pass on the final candidate; G3/G5 regression suites pass.
2. Production keys used only through the documented ceremony; clean-environment verification validates checksums/signatures and repository metadata; no private key material in artifacts/Git/logs.
3. Artifacts include installer ISO, recovery ISO, checksums + signature, package manifest, SBOM, release notes, installation/recovery/deployment docs, version/build date/architecture, and test/performance reports.
4. Physical AMD64 validation and USB boot test pass; G4 EXE/MSI acceptance is re-run on the final ISO; performance is measured and reported without unsupported claims.
5. Project status reflects what is tested and any known limitations; architecture/hardware compatibility docs are accurate.

**Out of scope:** ARM64 release claims (M8), features deferred by ADR. A 1.0.0 tag must not be created for an unpassed gate.

---

### Milestone 8: ARM64

**Goal:** deliver an honest, separately built and validated ARM64 edition on documented hardware, without inheriting AMD64 claims.

**Work packages**

| WP | Work | Deliverable / evidence |
| --- | --- | --- |
| M8.1 | ARM64 build environment: native ARM64 builder/runner or reliable ARM64 VM/hardware; package/rootfs/repo builds from the tagged source; signed ARM64 suites and artifacts | ARM64 builder docs + clean builds |
| M8.2 | Generic UEFI ARM64 image: arm64 Plasma/services/apps packages, UEFI boot chain, QEMU `virt` + AAVMF smoke tests, installer/recovery images built and booted in emulation | booting ARM64 ISO/recovery in QEMU (TCG acceptable for mechanics only) |
| M8.3 | Hardware enablement and profiles: select supported physical device classes; firmware from approved sources; validate boot, storage, GPU/display, networking/Wi-Fi, Bluetooth, audio, USB, suspend/power; device-specific images where required | hardware compatibility docs + physical test reports |
| M8.4 | Full feature validation on ARM64: desktop, Mzansi apps, engine services, installer (whole-disk EXT4/Btrfs/LUKS2), recovery, updates; KVM/TCG/VM acceleration constraints documented | G8 feature test matrix |
| M8.5 | Wine/compat research: ARM64 Windows binaries; time-boxed evaluation of x86/x64 translation options; arch-specific compat DB entries; Software Centre hides/blocks untested architectures with clear explanation; no cross-arch rating reuse | Wine/compat report + arch-keyed DB tests |
| M8.6 | Security, performance, SBOM/licenses, physical validation, signing and ARM64 release | signed ARM64 artifacts + G8 report |

**Exit criteria (G8)**

Separate clean ARM64 build; boot and install/recovery on QEMU plus validated physical device classes; desktop/services/apps/security/update/recovery tests pass; hardware compatibility profiles published; ARM64 repository and artifacts signed with full metadata; performance measured; Wine/translation coverage stated honestly and keyed by architecture; no artifact or claim exists for unsupported devices/applications.

**Primary risks:** unavailable/limited ARM64 hardware; firmware and GPU/network diversity; Wine translation immaturity. Mitigation: device profiles, early hardware recruitment, no promises before evidence, treating M8 as a separate release.

## 13. Traceability and deliverables register

### 13.1 Required deliverables

| # | Deliverable | Planned location | First real delivery / gate |
| --- | --- | --- | --- |
| 1 | Complete source code | Repository monorepo | Incremental; complete for 1.0.0 at G7 |
| 2 | Rust workspace | `engine/` | Skeleton G1; services G3–G5 |
| 3 | C++ and QML desktop components | `desktop/`, `installer/` | Toolchain smoke G1; desktop G2; apps G4–G6 |
| 4 | System service definitions | `engine/services/`, packaging unit files | G3, G5 |
| 5 | D-Bus interface definitions | `engine/ipc/` + generated docs | G3 (extended G4/G5) |
| 6 | Package manifests | `packaging/`, image package seeds, build outputs | G1 onward |
| 7 | Ubuntu configuration | `image/`, `packaging/`, `docs/foundation/` | G1 |
| 8 | Wine integration | Engine runtime/prefix/sandbox crates, runtime packages | G4 |
| 9 | EXE/MSI installation manager | Engine + `desktop/app-installer/` | G4 |
| 10 | Desktop applications | `desktop/` apps | G2 (Start/Explorer/Settings), G4 (App Installer), G5 (rest) |
| 11 | Installer configuration | `installer/` | G6 |
| 12 | ISO build automation | `tools/`, `image/`, `scripts/build/` | G1 |
| 13 | Security policies | Packaging (polkit, D-Bus, AppArmor, systemd), `tests/security/` | G1 baseline; G3/G4/G7 complete |
| 14 | Automated tests | Rust/Qt tests, `tests/` | Every gate |
| 15 | Developer documentation | `docs/build/`, ADRs, engine/desktop READMEs | G1 onward |
| 16 | User documentation | `docs/user/` | G2 onward; complete G7 |
| 17 | Hardware compatibility documentation | `docs/hardware/` | AMD64 G7; ARM64 G8 |
| 18 | Release process | `docs/build/`, `tools/` release scripts | G1 skeleton/G7 complete |
| 19 | Deployment instructions | `docs/build/` deployment/release runbooks | G7 |
| 20 | Recovery instructions | `docs/user/` recovery guide + Recovery Manager | G6 |
| — | Project status document | `docs/project/PROJECT_STATUS.md` | Now, updated every milestone |

"Complete for 1.0.0" means all planned source and docs exist for the validated AMD64 feature set; known limitations are documented. It never means every possible future feature is finished.

### 13.2 Specification-to-plan map

| Specification area | Plan sections / ADRs | Gate |
| --- | --- | --- |
| §4 Desktop environment | §6, ADR-0002 | G2 |
| §5 Mzansi applications | §6.2, §12 M5 | G5 |
| §6 EXE/MSI engine | §7, ADR-0005 | G4 (re-run G7) |
| §7 System engine and services | §4, §5, ADR-0003, ADR-0004 | G3, G5 |
| §8 AMD64 and ARM64 | §12 M1/M6/M8, ADR-0001, ADR-0008 | G1, G6, G8 |
| §9 Security | §9, ADR-0004, ADR-0005, ADR-0007 | G1, G3, G4, G6, G7 |
| §10 Installation | §8, §12 M6 | G6 |
| §11 Packages/software distribution | §10, ADR-0007 | G1, G3, G5, G7 |
| §12 Development environment | §5, Environment Assessment | G1 |
| §13 ISO build and release | §10, ADR-0006, ADR-0007 | G1, G7 |
| §14 Testing | §11 | Every gate |
| §15 Performance | §11.4 | G1 baseline, G7, G8 |
| §16 Licensing and legal | §10.4 | G7 |
| §17 Milestones | §12 | G0–G8 |
| §18 Deliverables | §13.1 | Cumulative |
| §19 Working rules | §1, §2.4, §16 | Continuous |
| §20 First task | §12 M1, §15 | G1 |

---

## 14. Risks, assumptions and open decisions

### 14.1 Risk register

| ID | Risk | Impact / likelihood | Mitigation and decision point |
| --- | --- | --- | --- |
| R1 | `live-build` or the image toolchain does not work cleanly on Ubuntu 26.04 | High / Medium | Time-boxed M1 spike; direct `debootstrap`+casper+GRUB+`xorriso` fallback; no manual remastering; ADR-0006 update |
| R2 | Bubblewrap/AppArmor/systemd scope with Wine 10 fails on Plasma Wayland or X11 | High / Medium | First M4 work is a spike; validate each layer; document residual X11 risk; AppArmor fallback only via ADR; never silent unsandboxed launch |
| R3 | Real Windows application compatibility is inconsistent and support burden is high | High / High | Arch-keyed tested catalogue only; generated fixtures + selected real apps; honest ratings/unsupported labels; no blanket claims |
| R4 | Catalog-signed MSI/Authenticode verification is incomplete or complex | Medium / High | Signature spike; embedded Authenticode first; explicit "not verified" UI; block tampered files; do not claim trusted publisher without proof |
| R5 | WSL2 memory/KVM instability slows image builds and VM tests | Medium / Medium | ext4 build workspace; increase WSL memory via host config if needed; confirm KVM early; TCG fallback for light tests; dedicated Linux/KVM builder by M4/M7 |
| R6 | Installer/storage combinations (LUKS2 + LVM + Btrfs, dual boot, boot repair) fail or damage data | High / Medium | Time-boxed Calamares/storage feasibility spike after G1; formal prototype at the start of M6; conservative supported matrix; refusal over risky automation; confirmations; VM snapshot recovery |
| R7 | Secure Boot chain or custom branding breaks verification | Medium / Medium | Use Canonical-signed chain unmodified; branding through config/Plymouth/SDDM; OVMF SB tests at G1/G7; own shim submission is separate future work |
| R8 | Licensing/trademark problem (assets, fonts, Wine components, Flatpak remote, test apps) | Medium / Medium | Asset/license registry from M1; legal review; no Microsoft payloads/assets; redistribution only with permission; G7 sign-off |
| R9 | ARM64 hardware/firmware and Wine translation gaps | High / High | Separate M8, device profiles, physical validation, no cross-arch compatibility reuse, honest unsupported status |
| R10 | Scope/capacity exhaustion across desktop, engine, Wine and installer | High / High | Milestone gates, vertical slices, one tested foundation at a time, status honesty, defer non-critical polish rather than fake critical features |
| R11 | Archive drift breaks reproducibility or a pinned snapshot service is unavailable | Medium / Medium | Snapshot pinning or local mirrored/signed archive; lock manifests; rebuild comparison; documented fallback; G1 resolution |
| R12 | Signing key compromise | Critical / Low | Offline root, role-separated subkeys, isolated CI signing, no keys in Git/images, rotation/revocation runbooks, G7 ceremony |
| R13 | A Mzansi service failure breaks boot/desktop/file access | High / Medium | Optional units not ordered before graphical target; no hard dependencies from Plasma/files on Mzansi services; fault-injection tests at G3+ and release regression |

### 14.2 Planning assumptions

- A timestamped Ubuntu archive snapshot (or mirrorable signed equivalent) is reachable for releases; if not, the project must budget for a local archive mirror.
- The AMD64 development machine plus WSL2/KVM is sufficient for M1–M3; later milestones need at least one dedicated Linux builder and physical AMD64 test hardware.
- Legally obtained reference Windows applications and a licensed Windows evaluation/dual-boot test installation are available for G4/G6; none are redistributed without permission.
- Secure storage for production signing keys and a documented key ceremony are available before G7.
- A small multi-disciplinary team (or sustained equivalent effort) is available; dates are not promised until G1 provides measured build/test throughput.
- The project can create original visual identity assets or commission them under clear licensing; no proprietary assets are borrowed in the meantime.

### 14.3 Open decisions

| ID | Decision | Needed by | Notes |
| --- | --- | --- | --- |
| D1 | Final ISO assembler (`live-build` vs direct pipeline) | G1 | ADR-0006 is Proposed until G1 evidence |
| D2 | Explorer implementation (dedicated KIO/QML vs Dolphin-derived) | M2 spike | Full requirement list + GPL/upstream cost decide |
| D3 | Authenticode/catalog-MSI verifier implementation | M4 spike | Rust-native vs vetted helper; coverage recorded |
| D4 | APT/Flatpak backend integration approach in `mzansi-pkgd` | M3 | Evaluate PackageKit/libapt/Flatpak D-Bus/CLI wrappers; no arbitrary args |
| D5 | Backup/restore engine and encryption/key handling | M5 | Evaluate established engines (e.g. restic/borg) vs owned implementation; restore tests decide |
| D6 | Flatpak remote policy and curation | Before M5 catalogue | Third-party labelling, removable remote, legal/security review |
| D7 | Alongside-Windows support scope (unallocated space only vs validated NTFS shrink) | M6 | Safety evidence decides; unvalidated automation is not shipped |
| D8 | Additional Wine runtimes beyond Ubuntu 26.04 Wine 10 | M4/M7 | Only via signed Mzansi-built packages with compat evidence; Ubuntu baseline first |
| D9 | Online reputation service (if any) | After M4/G7 | Privacy-preserving design, opt-in; local checks only until then |
| D10 | Project source license and trademark strategy | Before public distribution, at latest G7 | No project license is chosen yet; third-party compliance continues regardless |
| D11 | ARM64 device/SoC targets | M8 planning | Physical resource availability decides; generic UEFI first |
| D12 | Mzansi-signed shim/custom Secure Boot chain | After 1.0 decision | Not required for 1.0; Canonical chain baseline |

---

## 15. Immediate next actions

These are the ordered steps for the first implementation session after this plan is accepted. None is marked done until its evidence is recorded.

1. **Review the plan and ADRs.** Resolve or annotate any disagreement (especially the toolchain pin, Plasma-extend decision and Wine sandbox policy) before writing implementation code.
2. **Bootstrap the M1 builder.** Add and run a documented script that installs the required WSL2 packages, prepares a non-root development scenario, creates an ext4 build workspace, and runs a QEMU/KVM capability check. Record actual KVM-vs-TCG behaviour and whether WSL memory must be raised.
3. **Create the repository skeleton and prove toolchains (M1.1).** Add the Cargo workspace with pinned Rust 1.93.1 and a small real `mzansi-core` crate with tests; add the CMake/Qt 6/KF6/QML smoke test built offscreen; add lint/format commands. No product UI or service is claimed from this smoke test.
4. **Freeze the foundation inputs (M1.3).** Select and record the pinned Ubuntu snapshot, author package seeds and `mzansi-release`, create `PACKAGE_CHANGES.md` and the initial license inventory, and generate a non-production test signing key outside the repo.
5. **Build the local signed test repository (ADR-0006/0007).** Publish `mzansi-release` and any minimal Mzansi packages; prove the image accepts signed metadata and rejects corrupted metadata.
6. **Produce a minimal live image (M1.4–M1.5).** Configure the candidate assembler with Plasma 6/SDDM/casper, non-root live user, minimal original dev branding, and UEFI/BIOS boot. Time-box `live-build`; switch to the documented fallback only after recording why.
7. **Boot and verify in QEMU (M1.6).** Test UEFI Secure Boot on/off, UEFI without SB and BIOS; record serial logs, screenshots, failed units, network/audio checks, SHA-256 and baseline boot/idle metrics.
8. **Emit build metadata.** Package manifest, SBOM seed, build info, package delta and checksums must match the built ISO.
9. **Write the build documentation and test report (M1.7).** Build-from-clean steps, troubleshooting, known issues, what is untested, and updated `PROJECT_STATUS.md`.
10. **Hold the G1 review.** Only after G1 passes should M2/M3 implementation begin. If G1 fails, fix or re-plan the foundation instead of moving on.

---

## 16. Plan maintenance and change control

- **This plan is a living baseline.** After each gate, re-baseline remaining work using measured effort and record changes in Git history and the status document.
- **Status is evidence-driven.** Update `PROJECT_STATUS.md` whenever a work package changes state or a test runs. Never mark a gate passed without linking its evidence.
- **Architecture changes need ADRs.** Reversing a decision (e.g. choosing the fallback assembler, changing the Explorer approach, adding an unsandboxed Wine exception) requires a new or superseding ADR before implementation diverges.
- **Security and legal exceptions are explicit.** They require recorded rationale, risk acceptance and a milestone/gate owner; they cannot be hidden in code or release notes.
- **No silent scope cuts.** If a requirement is too large for its milestone, ship its tested foundation, keep the unmet requirement visible in the status tracker, and state plainly what remains.
- **Final objective reminder:** a real, independently branded Ubuntu-based operating system with a Rust-powered system engine, a polished KDE desktop, strong security and a simple graphical experience for installing compatible Windows applications. Every gate above exists to make that claim true rather than aspirational.



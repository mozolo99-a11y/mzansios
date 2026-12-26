# M4 EXE/MSI Engine Test Report (in-project fixtures)

**Date:** 2026-12-26  
**Scope:** M4.1–M4.9 engine slices: bounded EXE/MSI inspection, compatibility database model, per-user `mzansi-appd` service (SQLite registry, sandboxed install/launch/cancel/uninstall, grants, desktop integration), `mzansi-launch`/`mzansi-apps`, App Installer GUI source, Wine runtime package and MIME handler.  
**Overall live test result:** **PASS — 58/58 checks** for the implemented engine with the in-project NSIS EXE and WiX MSI fixtures. **G4 is NOT met.** G4 requires double-click + interactive graphical wizard evidence, real legally obtained third-party EXE/MSI applications and complete tamper-evidence (Authenticode), none of which exist here. See section 5.  
**Live ISO:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `2433f4d15e0628e6d69b3253b2e6b48e6eb48c9c2d8f872d847a0c1733da01f1` (commit `5956675`, 1,150 packages, 2,297,466,880 bytes).  
**Harness:** `tests/vm/test_m4_apps.py` on QEMU KVM UEFI Secure Boot, 3 GiB, 2 vCPU, with an ext4 fixture USB image and a 5 GiB disk-backed per-user apps volume mounted at the default apps path (the live ISO's RAM overlay is too small for two 1.2 GiB Wine 10 prefixes; installed systems use disk).

## 1. What was verified live (58/58 checks)

- **Runtime/service:** `mzansi-wine-runtime`, `mzansi-appd`, `mzansi-app-installer`, `bubblewrap`, `wine64` and `libwine` installed; runtime manifest `wine-10.0-amd64` discovered and reported compatible; `mzansi-apps health` reports `mzansi-appd ok`.
- **MIME handler:** `/etc/xdg/mimeapps.list` maps the EXE and MSI MIME types to `mzansi-app-installer.desktop`; the desktop entry uses `Exec=mzansi-app-installer %f`.
- **Inspection:** NSIS EXE → `kind=exe`, `architecture=x86`, `installer_hint=nsis`, `signature.state=unsigned`, `cryptographically_verified=false`, `requires_consent=true`, compatibility `untested`, runtime available, architecture supported. WiX MSI → `kind=msi`, product `Mzansi Demo MSI`, author `Mzansi OS Test Fixtures`, untested, requires consent. Inspection never executes the file.
- **Consent and malformed input:** unsigned install without `allow_unsigned=true` fails at 5% with the explicit consent-required diagnostic and starts no sandbox; a text file and a truncated EXE are rejected as not valid Windows EXE/MSI; nothing is registered.
- **NSIS EXE install (silent `/S`):** inspected, network denied, `wineboot --init` then installer run in transient systemd user scopes inside `bwrap`; discovery finds `mzansi-demo-app.exe`, `uninstall.exe`, payload and the Start Menu `.lnk`; app registered as `mzansi-7b582bd9532f` / "Mzansi Demo", SHA-256 `7b582bd9…4255e2`, runtime `wine-10.0-amd64`, architecture `x86`; prefix `~/.local/share/mzansi/apps/<id>/prefix` (0700), home/logs separate, `install.log` kept; desktop entry `Exec=mzansi-launch <id> %f` and executable desktop shortcut created.
- **Launch sandbox:** `mzansi-launch` starts the app; captured `bwrap` argv contains `--unshare-all --die-with-parent --new-session --clearenv`, no `--share-net`, no D-Bus socket, prefix bound at `/home/user/.wine`, home bound at `/home/user`, runs as user `mzansi`. The app logs `host_home_visible=no`, `host_apps_visible=no`, `network=denied`.
- **Network toggle:** `mzansi-apps set-network <id> true` leads to the next launch having `--share-net`; disabling restores network denial.
- **Folder grant / file association:** granting `~/Documents` as `Documents` and launching with `~/Documents/mzansi-m4-note.txt` passes the mapped Windows path; the app reads it (`arg_read=ok arg_content=MZANSI_M4_FILE_OK`). Launching an ungranted home file and granting the home directory itself are refused.
- **MSI install/launch:** WiX MSI installed with `/qn`; registered as `mzansi-41e24c8ab0e1` / "Mzansi Demo MSI", architecture `x86` (wixl template `Intel;1033`), publisher `Mzansi OS Test Fixtures`, no vendor uninstaller (Wine's `syswow64/uninstaller.exe` is excluded); launches in its own prefix and logs its own launch record. The two prefixes are separate and neither contains the other app's executable.
- **Cancel and timeout:** the 60-second slow NSIS fixture was cancelled while running in its scope (`state=cancelled`, staging cleaned, no app registered); the same fixture with `--timeout 15` failed cleanly with no app registered.
- **Service independence:** stopping/killing `mzansi-appd` leaves `plasmashell`/`kwin_wayland`, native files and desktop entries intact; the next `mzansi-launch` reactivates the session service via D-Bus and the app launches again.
- **Uninstall:** vendor uninstaller (`uninstall.exe /S`) removed the EXE app and its prefix/desktop entries; explicit `--delete-only` removed the MSI app; list is empty; install history records succeeded, failed and cancelled outcomes.
- **Rust tests:** workspace `cargo test --workspace` — 101 tests passed across 46 suites (includes `mzansi-appd` private-bus end-to-end test with fake scope runner: consent refusal, EXE/MSI install, desktop entries, launch argv, grants, network toggle, cancel cleanup, uninstall, history, CLI boolean parsing). `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` clean.

## 2. Defects found and fixed during M4 validation

| Finding | Fix |
| --- | --- |
| `mzansi-apps set-network <id> true` / `set-desktop` rejected values | Clap positional bool needed `ArgAction::Set`; added CLI unit test |
| Discovery picked Wine's `drive_c/windows/syswow64/uninstaller.exe` as vendor uninstaller for the MSI app | System/Temp/Start-Menu paths are now excluded before uninstaller detection; regression assertion added |
| Uninstall CLI did not print the job summary, so success looked like a failure in scripts | `mzansi-apps uninstall` now prints the summary; live test passes |
| First live install failed with `registry database error: attempt to write a readonly database` after mounting the disk-backed apps volume | The service was already running (user unit enabled) with an open registry FD on the hidden RAM overlay; the test restarts `mzansi-appd` after mounting the disk. Product issue not present on installed disks |
| Autostart of `mzansi-appd` at login confirmed | User unit is enabled by the package (`WantedBy=default.target`) |
| Test harness command latency (30–300 s per command) | `SerialConsole.command` in `test_start_menu.py` now accepts the bash OSC 3008 ST prefix before the marker as a line boundary |
| Shortcut discovery occasionally empty with Wayland-only environment | `detect_x11` now inspects `/tmp/.X11-unix` instead of relying on `DISPLAY` in the D-Bus activation environment; Start Menu `.lnk` discovery verified live (`shortcuts: ["Mzansi Demo"]`) |
| MSI display name / fallback name lower-case | Fallback installer stem is title-cased ("mzansi-demo-setup" → "Mzansi Demo"); MSI product name comes from SummaryInformation |
| Prefix layout initially `<id>/home/.wine` | Aligned with ADR-0005: `<id>/prefix` bound at `/home/user/.wine`, separate from `<id>/home` |
| Scope `--collect` compatibility uncertainty | Removed from `systemd-run --user --scope`; supervisor waits for `ActiveState=inactive/failed` until the cgroup is empty |
| AppArmor `bwrap-userns-restrict` not loaded on live boot | `mzansi-apparmor.service` also loads the Ubuntu distribution bwrap user-namespace profile |

## 3. Still required before G4 can be claimed

1. **Double-click + interactive graphical wizard** with a legally obtained third-party EXE and MSI on a freshly built ISO (no terminal/Wine interaction). The App Installer GUI exists and is the default MIME handler, and it was visually checked offscreen, but a scripted live click-through and real third-party installers are not available in this project environment. Live installs used silent installer arguments through the same engine path.
2. **Real application launch from Mzansi Start** (clicking the Start menu entry) — live verification used `mzansi-launch`, the exact `Exec=` of the generated entry, and file-association arguments; an actual Start-menu GUI click-through is still needed.
3. **Authenticode verification / tamper blocking**: cryptographic signature verification is not implemented; `Inspect` honestly reports `unsigned` or `certificate-present-unverified` and never calls a publisher verified. A modified unsigned installer gets a different SHA-256 and therefore an `untested` compatibility verdict, but it is not "tamper-blocked" in the Authenticode sense; certificate/catalog verification is outstanding.
4. **PE icon extraction, Windows uninstall-registry discovery, automatic association registration, repair/backup/update lifecycle and AppArmor sandbox child profile** remain future work.
5. The in-project fixtures are original project test payloads, not third-party applications; the compatibility database is intentionally empty (everything is `untested`) until recorded real-app tests exist.

## 4. Evidence

- Host-level M4.0 spike: `docs/testing/evidence/m4/spike-notes.md`.
- Fixtures and hashes: `fixtures/m4/README.md`.
- Live VM evidence (to be copied from the final chain): `docs/testing/evidence/m4/apps-result.json`, `apps-test.log`, `apps-serial.log`, `verify-artifacts.json`.
- Engine/API documentation: `docs/developer/M4_APPS.md`, ADR-0005.

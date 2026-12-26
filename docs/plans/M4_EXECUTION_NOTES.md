# M4 (EXE/MSI compatibility) — execution notes and current state

**Status:** M4 has started; G4 is not met. This file records what exists, what the next slices are, and the design the remaining work follows. [ADR-0005](../adr/0005-wine-per-app-isolation.md) remains the binding contract; the full work packages are in [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) (M4.0–M4.10).

## What exists today (2026-12-26)

| Component | Location | State |
| --- | --- | --- |
| App Installer GUI | `desktop/mzansi-app-installer` | Qt 6/QML wizard (inspect summary, signature/compatibility honesty, consent, network/desktop options, progress/cancel, completion/launch); offscreen screenshot verified; installed as the default EXE/MSI MIME handler |
| Runtime package | `packaging/mzansi-wine-runtime`, `image/m1/packages.list` | `mzansi-wine-runtime` depends on Ubuntu 26.04 `wine64` + `libwine`, ships `/usr/lib/mzansi/wine/wine-10.0-amd64/runtime.json` |
| Per-user application service | `engine/crates/mzansi-appd`, `packaging/mzansi-engine` | `os.mzansi.Apps1` on the session bus: SQLite registry, inspect, install, cancel, jobs, list/app, launch, uninstall, grants, network/desktop toggles, history; D-Bus activation + user unit; `mzansi-launch` and `mzansi-apps` binaries |
| Sandbox launch path | `mzansi-appd` + `mzansi-sandbox` | `wineboot --init` and installers/apps each run in a transient systemd user scope wrapping `bwrap --unshare-all`; per-app prefix at `~/.local/share/mzansi/apps/<id>/prefix` bound at `/home/user/.wine` (ADR-0005 layout); wait for cgroup empty; cancel/timeout stop the cgroup; failed/cancelled installs cleaned up |
| In-project installer fixtures | `fixtures/m4/` (`scripts/build/m4-fixtures.sh`) | Real NSIS 32-bit PE installer and wixl-built MSI, both built from project sources, metadata/digests recorded in `fixtures/m4/README.md` |
| Bounded PE/COFF inspector | `engine/crates/mzansi-winpe` | PE32/PE32+ headers, architecture, subsystem, DLL/system flags, CLR header, Authenticode certificate-table presence and WIN_CERTIFICATE entry decoding, installer hints (NSIS, Inno Setup, InstallShield, WiX Burn); truncation/corruption tests; validated against the real NSIS fixture |
| Bounded MSI/OLE inspector | `engine/crates/mzansi-msi` | CFBF header/FAT/DIFAT/directory/mini-stream reader, MSI classification, SummaryInformation metadata (product, author, template/architecture, revision); validated against the real wixl MSI |
| Shell Link parser | `engine/crates/mzansi-lnk` | Bounded `.lnk` metadata parser (name, relative path, working directory, arguments, icon location); validated against the Start Menu shortcut created by the NSIS fixture under Wine 10 |
| Compatibility DB model | `engine/crates/mzansi-compat` | Schema 1 validation (ratings require evidence, test date, exact installer SHA-256, host architecture, runtime), exact-hash/host/type lookup, untested-never-compatible policy |
| Bubblewrap invocation builder | `engine/crates/mzansi-sandbox` | Builds the complete `bwrap` argv from a validated `SandboxSpec`: no host home/root/tmp, no D-Bus sockets, private `/proc` `/dev` `/tmp`, read-only runtime and installer, allow-listed folder grants, opt-in network, optional Wayland socket; unit tested |
| Host-level spike evidence | [`docs/testing/evidence/m4/spike-notes.md`](../testing/evidence/m4/spike-notes.md) | Wine 10 `wine64` (experimental WoW64) ran the NSIS EXE and `msiexec` MSI silently on the host; both also ran inside `bwrap --unshare-all --unshare-net` with host home/root hidden and network denied; `--share-net` verified to restore networking |

Not done yet: Authenticode cryptographic verification, signed compatibility database entries/packaging, PE icon extraction, Windows registry uninstall-entry scanning, file-type association registration from prefixes, repair/backup/update policy, AppArmor sandbox profile, live-ISO verification of the M4 flow (in progress), GUI wizard click-through evidence, real third-party licensed EXE/MSI acceptance apps.

## Design for the next slices

1. **Runtime package** — `mzansi-wine-runtime` (amd64): Ubuntu 26.04 `wine64` 10.0 + `libwine` installed under `/usr/lib/mzansi/wine/wine-10.0` with a runtime manifest (id, version, architecture, components, hashes). `wine32` is not available in Ubuntu 26.04; 32-bit x86 installers rely on Wine's experimental WoW64 (`wow64.dll` shipped by `wine64`) and are labelled accordingly. Runtime IDs are installed/removed through `mzansi-pkgd` polkit actions.
2. **`mzansi-appd`** (session bus, `os.mzansi.Apps`, `os.mzansi.Apps1`, `/os/mzansi/Apps`): per-user service with a SQLite registry at `~/.local/share/mzansi/apps/registry.db` (tables: `apps`, `installs`, `file_associations`, `schema_migrations`) and per-app homes at `~/.local/share/mzansi/apps/<app-id>/home` (0700, `WINEPREFIX=/home/user/.wine` inside the sandbox).
3. **Inspection API**: `Inspect(path)` → JSON combining `mzansi-winpe`/`mzansi-msi` results, SHA-256, signature state (invalid / untrusted / unsigned / verified) and compatibility lookup. No antivirus claim; inspection never executes the file.
4. **Sandboxed launch** (`mzansi-sandbox`): each install/run is a `systemd-run --user --scope --unit=mzansi-app-<id>-<n>` wrapping `bwrap` from `build_invocation()`, with the installer bound read-only at `/input/installer.<ext>`; cancellation/kill targets the user scope cgroup so child processes that outlive the installer are covered. An AppArmor profile confines `bwrap` and the Wine tree as defence in depth.
5. **Installer supervision and discovery**: wait for the cgroup to become empty (not just the first process), diff the prefix, scan Start Menu `.lnk` files and uninstall registry entries, extract icons, and only then register the app and create XDG `.desktop` files that call `mzansi-launch <app-id>`.
6. **GUI** — `desktop/mzansi-app-installer` (Qt 6/QML, pure Qt Quick like Mzansi Start/Settings): type/architecture/metadata summary, signature and compatibility verdict, warnings, runtime install offer, progress/cancel, completion and launch; opened by the EXE/MSI MIME handler installed in `/etc/xdg/mimeapps.list`.
7. **Honest compatibility policy**: ratings only for recorded tests; the in-project NSIS EXE and WiX MSI are the first tested entries (once the full flow passes); everything else is shown as untested. No statement generalises beyond tested `(host_arch, app, version, installer_type, runtime)` rows.

## Remaining release-blocking work for G4

Follow the seven ADR-0005 validation requirements on a freshly built M4 ISO: double-click + graphical wizard install for a supported EXE and MSI, launch from Mzansi Start and explicit file-association open, two-app isolation/no-home/network-deny/no-root, tampered/invalid blocking and unsigned consent, failed/cancelled install cleanup, desktop independence when `mzansi-appd` stops, and recorded evidence/digests before any compatibility rating is published.

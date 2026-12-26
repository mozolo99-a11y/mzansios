# M4 installer fixtures (in-project, no third-party payloads)

These fixtures are original Mzansi OS test installers built from the sources in `src/` with the standard NSIS (`makensis`) and WiX (`wixl`, from `msitools`/`wixl` packages) tools on Linux. They contain no Microsoft or third-party binaries and are legally redistributable as project test material.

| Fixture | Built with | Properties |
| --- | --- | --- |
| `dist/mzansi-demo-app.exe` | MinGW-w64 i686 (`scripts/build/m4-fixtures.sh` from `src/demo-app.c`) | Original GUI-subsystem PE32 x86 test application; appends its command line and any opened file argument to `%APPDATA%\\MzansiDemo\\launch.log` |
| `dist/mzansi-msi-app.exe` | MinGW-w64 x86_64 | Original GUI-subsystem PE32+ x64 test application with the same behaviour, installed by the MSI fixture |
| `dist/mzansi-demo-setup.exe` | NSIS 3.10 (`scripts/build/m4-fixtures.sh`) | PE32 GUI x86, NSIS installer, unsigned (no Authenticode certificate table), installs `payload.txt`, `mzansi-demo-app.exe` and `uninstall.exe` to `%LOCALAPPDATA%\\MzansiDemo`, creates a Start Menu `.lnk` pointing to `mzansi-demo-app.exe` | |
| `dist/mzansi-demo.msi` | wixl 0.106 (`msitools`) | Windows Installer database, per-user install of `payload.txt`, SummaryInformation: Author `Mzansi OS Test Fixtures`, Template `Intel;1033`, product subject `Mzansi Demo MSI`, package-code GUID, embedded `demo.cab` |
| `dist/mzansi-demo.lnk` | Captured from the NSIS installer run under Wine 10 (host spike) | Start Menu shortcut created by the fixture: UTF-16 shell link with ID list, LinkInfo, working directory `C:\\users\\root\\AppData\\Local\\MzansiDemo` |

SHA-256 at generation time (2026-12-26):

- `mzansi-demo-app.exe`: `162172d557e8775df1c7f7920d01eeb8d1eafeba39376473a1fd3464652d4b7b`
- `mzansi-msi-app.exe`: `eeafda6ee72f80c3e91d9aa7f645ea419c100c5bb42ba74b23e5bd29e21b2648`
- `mzansi-demo-setup.exe`: `e57544676cc4cd0b7986ff46acc1eff90d73ffe5180ccfd73a6e27d02b96d90b`
- `mzansi-demo.msi`: `05009198c0f44f0361890b0ee9e14d4df36df29fe8832856f3526af662567420`

Rebuild with:

```bash
bash scripts/build/m4-fixtures.sh
```

Parser tests validate the fixtures directly:

- `engine/crates/mzansi-winpe/tests/real_fixtures.rs` — PE32 x86 GUI, NSIS hint, unsigned.
- `engine/crates/mzansi-msi/tests/real_fixtures.rs` — MSI classification and SummaryInformation metadata.

## M4.0 spike status

| Spike | Status | Notes |
| --- | --- | --- |
| (a) Bubblewrap + AppArmor + systemd user scope + Wine 10 on Plasma Wayland/X11 | **Host-level PASS; VM pending** | Host spike: Wine 10 `wine64` (experimental WoW64) ran the 32-bit NSIS EXE and 64-bit `msiexec` MSI silently inside `bwrap --unshare-all --unshare-net` with no host home/root visible and network denied (see `docs/testing/evidence/m4/spike-notes.md`). Live ISO run as the desktop user inside a `systemd-run --user` scope with AppArmor, Plasma Wayland, GUI wizard and cancellation is still pending; `wine32` is not in the archive so x86 depends on WoW64. |
| (b) NSIS/WiX fixture observation and discovery | **Partially done** | Real NSIS EXE and wixl MSI fixtures build reproducibly; `mzansi-winpe`/`mzansi-msi` recognise them. Installer *execution* and prefix discovery under Wine are still pending. |
| (c) Embedded Authenticode vs catalog-signed MSI verification | **Not started** | `mzansi-winpe` reports certificate-table presence only; verification is not implemented and no claim is made. |
| (d) Icon/metadata extraction | **Partially done** | MSI SummaryInformation metadata, PE headers/certificate-table entries and `.lnk` metadata (`mzansi-lnk`, validated against the Wine-generated fixture shortcut) are parsed; PE icon/resource extraction is not implemented. |

No M4 gate (G4) criterion is met yet; the EXE/MSI engine, sandbox, registry, App Installer GUI and acceptance tests remain to be built.

# M4 installer fixtures (in-project, no third-party payloads)

These fixtures are original Mzansi OS test installers built from the sources in `src/` with the standard NSIS (`makensis`) and WiX (`wixl`, from `msitools`/`wixl` packages) tools on Linux. They contain no Microsoft or third-party binaries and are legally redistributable as project test material.

| Fixture | Built with | Properties |
| --- | --- | --- |
| `dist/mzansi-demo-app.exe` | MinGW-w64 i686 (`scripts/build/m4-fixtures.sh` from `src/demo-app.c`, linked with `-lws2_32`) | Original GUI-subsystem PE32 x86 test application; appends its command line, opened file argument, host-home/other-apps visibility and an outbound network probe to `%APPDATA%\\MzansiDemo\\launch.log`, then sleeps 2.5 s so tests can inspect the running sandbox |
| `dist/mzansi-msi-app.exe` | MinGW-w64 x86_64 | Original GUI-subsystem PE32+ x64 test application with the same behaviour, installed by the MSI fixture |
| `dist/mzansi-demo-setup.exe` | NSIS 3.10 (`scripts/build/m4-fixtures.sh`) | PE32 GUI x86, NSIS installer, unsigned (no Authenticode certificate table), installs `payload.txt`, `mzansi-demo-app.exe` and `uninstall.exe` to `%LOCALAPPDATA%\\MzansiDemo`, creates a Start Menu `.lnk` pointing to `mzansi-demo-app.exe` | |
| `dist/mzansi-demo.msi` | wixl 0.106 (`msitools`) | Windows Installer database, per-user install of `payload.txt`, SummaryInformation: Author `Mzansi OS Test Fixtures`, Template `Intel;1033`, product subject `Mzansi Demo MSI`, package-code GUID, embedded `demo.cab` |
| `dist/mzansi-slow-setup.exe` | NSIS 3.10 (`src/slow.nsi`) | PE32 GUI x86 silent installer that sleeps 60 s before installing `mzansi-demo-app.exe`; used for cancellation and timeout tests of the sandbox cgroup |
| `dist/mzansi-demo.lnk` | Captured from the NSIS installer run under Wine 10 (host spike) | Start Menu shortcut created by the fixture: UTF-16 shell link with ID list, LinkInfo, working directory `C:\\users\\root\\AppData\\Local\\MzansiDemo` |

SHA-256 at generation time (2026-12-26):

- `mzansi-demo-app.exe`: `83758a479a0edaa5f3b8b06f22456204bc47c6315d569177388bf31d2e8a0d23`
- `mzansi-msi-app.exe`: `fadf16ca1fcdcd248279b812e2edb7f609ba91c4ce817ba122f338edc4030617`
- `mzansi-demo-setup.exe`: `7b582bd9532f2e9caa52905dff4f680758fce3970b4d2ff72efcea301e4255e2`
- `mzansi-demo.msi`: `41e24c8ab0e193df57935963a933c26c23d4b3494c4624eee7202c66624d9357`
- `mzansi-slow-setup.exe`: `cf2450aef2bcd9e0dcb02b1c3982f6aa44667d7dd860dfc0e2ffa5f1e6bbbb48`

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

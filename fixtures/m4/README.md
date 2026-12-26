# M4 installer fixtures (in-project, no third-party payloads)

These fixtures are original Mzansi OS test installers built from the sources in `src/` with the standard NSIS (`makensis`) and WiX (`wixl`, from `msitools`/`wixl` packages) tools on Linux. They contain no Microsoft or third-party binaries and are legally redistributable as project test material.

| Fixture | Built with | Properties |
| --- | --- | --- |
| `dist/mzansi-demo-setup.exe` | NSIS 3.10 (`scripts/build/m4-fixtures.sh`) | PE32 GUI x86, NSIS installer, unsigned (no Authenticode certificate table), installs `payload.txt` to `%LOCALAPPDATA%\\MzansiDemo`, creates a Start Menu `.lnk` and an uninstaller |
| `dist/mzansi-demo.msi` | wixl 0.106 (`msitools`) | Windows Installer database, per-user install of `payload.txt`, SummaryInformation: Author `Mzansi OS Test Fixtures`, Template `Intel;1033`, product subject `Mzansi Demo MSI`, package-code GUID, embedded `demo.cab` |
| `dist/mzansi-demo.lnk` | Captured from the NSIS installer run under Wine 10 (host spike) | Start Menu shortcut created by the fixture: UTF-16 shell link with ID list, LinkInfo, working directory `C:\\users\\root\\AppData\\Local\\MzansiDemo` |

SHA-256 at generation time (2026-12-26):

- `mzansi-demo-setup.exe`: `639bc5b4935e3b89629cfac04b59daed50937c80e3ac0b3370ca81fff499b698`
- `mzansi-demo.msi`: `d59877d7f81b828cdb3cff287cc4f81eac2702017e5587beb5de1842308687dd`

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

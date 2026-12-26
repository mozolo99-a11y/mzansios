# M4.0 spike notes (host-level, 2026-12-26)

Environment: Ubuntu 26.04 WSL2 builder host (WSLg X11 `:0`), Wine `wine-10.0 (Ubuntu 10.0~repack-12ubuntu1)`, `wine64` only (no `wine32` package in the archive), `bubblewrap 0.11.1`, `nsis 3.10`, `wixl 0.106` (`msitools`/`wixl`).

## Spike (b): in-project NSIS/WiX fixtures

`scripts/build/m4-fixtures.sh` builds:

- `fixtures/m4/dist/mzansi-demo-setup.exe` (122,127 bytes): PE32 GUI x86, NSIS 3.10, unsigned.
- `fixtures/m4/dist/mzansi-demo.msi` (10,240 bytes): Windows Installer database from wixl; `msiinfo suminfo` shows Subject `Mzansi Demo MSI`, Author `Mzansi OS Test Fixtures`, Template `Intel;1033`, package-code GUID `{841FF8B3-18A0-4705-8FE3-1BB595411572}`, streams `demo.cab` + `\x05SummaryInformation`.

`mzansi-winpe` and `mzansi-msi` unit/integration tests (9 + 5 cases) parse both fixtures correctly.

## Spike (a): Wine 10 + Bubblewrap (host-level)

Direct Wine results (fresh prefix `/tmp/mzansi-wine-spike`, `WINEDEBUG=-all`):

- `wineboot --init`: exit 0.
- `wine mzansi-demo-setup.exe /S` (32-bit NSIS under experimental WoW64): exit 0; installed
  `drive_c/users/root/AppData/Local/MzansiDemo/{payload.txt,uninstall.exe}` and the Start Menu shortcut
  `.../Programs/Mzansi Demo/Mzansi Demo.lnk`.
- `wine msiexec /i Z:\tmp\mzansi-wine-out\mzansi-demo.msi /qn`: exit 0; installed `drive_c/users/root/AppData/Local/MzansiDemoMsi/payload.txt`.

Bubblewrap results (fresh sandbox home, `--unshare-all --unshare-net`, `/usr /etc /bin /sbin /lib /lib64` read-only, private `/proc`, `/dev`, tmpfs `/tmp`, only the prefix home bound at `/home/user`, installer directory bound read-only at `/input`):

- Sandbox checks: uid 0 (host test ran as root; live test must run as the desktop user), `/root` not visible, host `/home/mzansi` not visible (`/home` contains only `user`), outbound TCP to 1.1.1.1:80 fails (`NETWORK_DENIED`).
- `wine64 wineboot --init` inside the sandbox with no network: exit 0.
- `wine /input/setup.exe /S` inside the sandbox: exit 0; `payload.txt` + `uninstall.exe` installed in the sandbox home only.
- `wine msiexec /i Z:\input\demo.msi /qn` inside the sandbox: exit 0; `AppData/Local/MzansiDemoMsi/payload.txt` installed.

## Still open from M4.0

- Live ISO/Plasma Wayland run as the non-root desktop user with `systemd-run --user` scope, AppArmor profile for the sandbox, xdg-dbus-proxy / no session bus, GPU/audio device policy, GUI wizard interaction (click-through) and cancellation/kill by cgroup.
- Authenticode verification (spike c) and `.lnk`/icon extraction (spike d).
- Real third-party legally obtained EXE/MSI acceptance apps are not available in the project environment; the acceptance flow will use the in-project NSIS and WiX installers unless licensed applications are supplied.

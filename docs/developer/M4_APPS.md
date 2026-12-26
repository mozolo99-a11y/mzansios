# M4 Windows application engine (`mzansi-appd`, `mzansi-app-installer`)

Status: **in development**. This document describes what is implemented for the M4 EXE/MSI flow, how to use it, and the limits that are deliberately visible in the UI. [ADR-0005](../adr/0005-wine-per-app-isolation.md) is the binding contract; G4 is not yet claimed (see the bottom of this file).

## Components

| Component | Package / location | Purpose |
| --- | --- | --- |
| Wine runtime | `mzansi-wine-runtime` → `/usr/lib/mzansi/wine/wine-10.0-amd64/runtime.json` | Versioned runtime manifest depending on Ubuntu 26.04 `wine64` + `libwine`. Wine 10 is installed from the signed Ubuntu archive; `wine32` is not available in Ubuntu 26.04, so 32-bit x86 installers use Wine's experimental WoW64 (`wow64`) support from `wine64`. |
| Application service | `mzansi-appd` → `/usr/libexec/mzansi/mzansi-appd` | Per-user session-bus service `os.mzansi.Apps` (`os.mzansi.Apps1` at `/os/mzansi/Apps`), D-Bus-activated by `/usr/share/dbus-1/services/os.mzansi.Apps.service` and the user unit `mzansi-appd.service` (`Type=dbus`). Owns the SQLite registry, inspection, sandboxed install/launch/uninstall, discovery and desktop integration. Runs as the desktop user; never root. |
| Launcher | `mzansi-launch` → `/usr/bin/mzansi-launch` | `mzansi-launch <app-id> [file]`. Used by generated `.desktop` entries; never calls Wine directly. Asks `mzansi-appd` to re-apply registry, runtime, permissions and sandbox policy. |
| CLI | `mzansi-apps` → `/usr/bin/mzansi-apps` | Scriptable client for the same D-Bus API (health, runtimes, inspect, install, jobs, job, cancel, list, app, launch, uninstall, grant, revoke, set-network, set-desktop, history). |
| App Installer GUI | `mzansi-app-installer` (`desktop/mzansi-app-installer`) | Qt 6/QML wizard: inspection summary, signature and compatibility honesty, consent checkbox for unverified/unsigned installers, network/desktop-shortcut options, progress/cancel, completion and launch. Default handler for EXE/MSI MIME types via `/etc/xdg/mimeapps.list`. |
| Compatibility database | `/usr/share/mzansi/compat/compat-db.json` (optional package) | Schema-1 JSON validated by `mzansi-compat`. Missing file = empty database (everything untested). Malformed file = reported error and no claims. No entries are published until tests are recorded. |
| Rust crates | `engine/crates/mzansi-{winpe,msi,lnk,inspect,compat,sandbox,appd}` | Bounded parsers, aggregated inspection, compatibility lookup, Bubblewrap argv builder, registry/supervision service. |

## Filesystem layout (per user)

```
~/.local/share/mzansi/apps/
  registry.db                 SQLite registry (apps, installs, permission_grants, schema_migrations)
  .jobs/                      sanitised sandbox logs (boot, installer, launch, uninstall)
  .staging/<job-id>/          temporary installer copy; removed after success/failure/cancel
  <app-id>/
    home/                     per-app sandbox home bound at /home/user (0700)
      logs/install.log
    prefix/                   per-app Wine prefix bound at /home/user/.wine (0700)
      drive_c/users/<user>/AppData/...
~/.local/share/applications/mzansi-app-<app-id>.desktop
~/Desktop/<Display Name>.desktop   (only when the desktop shortcut option was enabled)
```

`<app-id>` is `mzansi-` + the first 12 hex characters of the installer SHA-256 (stable, never derived from an untrusted display name). The prefix path follows ADR-0005: `~/.local/share/mzansi/apps/<app-id>/prefix`.

## D-Bus API (`os.mzansi.Apps1`, session bus)

| Method | Arguments → reply | Notes |
| --- | --- | --- |
| `Health` | `() → a{sv}` | `service=mzansi-appd`, `status`, `version`, `uptime_seconds`, `backend=sqlite+bubblewrap+systemd-user`, `detail`, plus `applications` count. |
| `Runtimes` | `() → s` (JSON) | Host architecture, discovered runtime manifests with `compatible_with_host`, default runtime id, compatibility database status, and notes (WoW64, no antivirus). |
| `Inspect` | `(s path) → s` (JSON) | Reads only; never executes. Returns the `mzansi-inspect` report plus `host_architecture`, `runtime{id,available}`, `requires_consent`, `consent_reason`, `architecture_supported`. Input must be an absolute regular file ≤ 256 MiB. |
| `Install` | `(s path, s options_json) → s job_id` | `options_json`: `allow_unsigned` (bool), `network` (bool), `desktop_shortcut` (bool), `installer_args` (string array, max 16 × 256 bytes), `timeout_secs` (number), `display_name` (string). Unknown fields are rejected. Returns immediately; progress through `JobChanged`/`JobFinished` signals or `JobStatus`. |
| `Cancel` | `(s job_id) → b` | Stops the transient scope's cgroup; false if the job already finished. |
| `Jobs` / `JobStatus` | `() → s` / `(s id) → s` | JSON job views (state, phase, progress, summary, detail, unit, sanitised `log_tail`). |
| `ListApps` / `App` | `() → s` / `(s app_id) → s` | Registry records; `App` adds grants, `prefix_path`, `apps_root`. |
| `InstallHistory` | `() → s` | Recent `installs` records (succeeded/failed/cancelled). |
| `Launch` | `(s app_id, s file_path) → s` (JSON `{job_id,unit}`) | Starts a sandboxed application scope asynchronously. `file_path` may be empty or must be inside a folder granted to the app; otherwise the call fails before any job exists. |
| `Uninstall` | `(s app_id, s options_json) → s job_id` | `options_json`: `delete_only` (bool), `uninstaller_args`, `timeout_secs`. Without `delete_only`, runs the discovered vendor uninstaller in the sandbox; if it fails or is cancelled the prefix is kept. |
| `GrantFolder` / `RevokeFolder` | `(s app_id, s host_path, s windows_dir)` | Grants/revokes a real directory under the user's home (not the home itself, not a symlink, not inside Mzansi app data) mapped to one of `Desktop, Documents, Downloads, Pictures, Music, Videos, Public`. |
| `SetNetwork` | `(s app_id, b enabled)` | Network is denied unless explicitly enabled; takes effect on the next launch. |
| `SetDesktopShortcut` | `(s app_id, b enabled)` | Creates/removes `~/Desktop/<name>.desktop`. |

Signals: `JobChanged(s id, s state, s phase, u progress)` and `JobFinished(s id, b success, s summary)`.

## Install flow

1. Synchronously validate the path and queue a job.
2. Worker inspects the file from one in-memory read (≤ 256 MiB): content kind (`exe`/`msi`), architecture, installer hint, signature state (unsigned or `certificate-present-unverified`; Authenticode cryptographic verification is **not implemented**, so no installer is shown as verified), compatibility lookup (exact SHA-256 + host architecture + installer type + runtime; otherwise `untested`).
3. Reject with explicit diagnostics: unknown/malformed content, file extension/content mismatch, unsupported architecture, no compatible runtime, or unverified signature without `allow_unsigned=true`. Nothing runs in these cases.
4. Stage the exact inspected bytes at `apps/.staging/<job>/installer.<kind>` (0600); the installer is bound read-only at `/input/installer.<kind>`.
5. Create `<app-id>/home` and `<app-id>/prefix` (0700). Run `wineboot --init` in sandbox scope `mzansi-app-<job>-boot.scope`, then the installer in scope `mzansi-app-<job>.scope`:
   - EXE: `/usr/bin/wine64 /input/installer.exe` + installer args
   - MSI: `/usr/bin/wine64 msiexec /i Z:\input\installer.msi` + installer args
6. Wait until the scope's cgroup is empty (not merely the first process). Cancel or timeout stops the whole cgroup. Any failure/cancel removes the staged copy, prefix and app directory and records a failed/cancelled history entry.
7. Discover inside `prefix/`: Start Menu `.lnk` files (`mzansi-lnk`), candidate executables (excluding `drive_c/windows`, Temp and uninstallers), vendor uninstaller, prefix size. No executable found ⇒ install is **not** registered (installer without an app is treated as a failed install).
8. Register the app, write `~/.local/share/applications/mzansi-app-<id>.desktop` (`Exec=mzansi-launch <id> %f`) and optional desktop shortcut, copy the installer log to `home/logs/install.log`, record history and finish the job.

## Sandbox and supervision

`mzansi-sandbox::build_invocation` produces a fixed `bwrap` argv from a validated `SandboxSpec`:

- `--unshare-all` (new user/pid/net/ipc/uts/cgroup/mount namespaces), `--die-with-parent`, `--new-session`, private `/proc`, `/dev`, tmpfs `/tmp`;
- read-only `/usr /etc /bin /sbin /lib /lib64` and the runtime directory; clean environment (`--clearenv`) with only `HOME=/home/user`, `WINEPREFIX=/home/user/.wine`, `PATH`, locale, display variables;
- per-app `home` bound at `/home/user` and `prefix` at `/home/user/.wine`; never the real home, `/root` or host `/tmp`;
- the session/system D-Bus sockets are never mounted; only the Wayland socket (and XWayland socket directory for Wine's X11 driver) are exposed;
- `--share-net` only when the app's network permission is enabled;
- installer read-only at `/input/installer.<exe|msi>`;
- folder grants bound at `/home/user/<Windows folder>`; file arguments are mapped to `Z:\home\user\<Windows folder>\...`.

Each run executes under a transient systemd user scope (`systemd-run --user --scope --collect --unit=mzansi-...scope -- /usr/bin/bwrap ...`). The supervisor waits for the cgroup to become empty, so launchers that spawn children are still supervised; cancellation/timeout calls `systemctl --user stop` + `kill --kill-whom=all`. There is no unsandboxed fallback: missing `systemd-run --user`, `bwrap`, runtime or manager produces a diagnostic error.

## CLI examples

```bash
mzansi-apps health
mzansi-apps runtimes
mzansi-apps inspect ~/Downloads/mzansi-demo-setup.exe
mzansi-apps inspect ~/Downloads/mzansi-demo.msi --json

# Unverified installers require explicit consent; network is off by default.
mzansi-apps install ~/Downloads/mzansi-demo-setup.exe --allow-unsigned --arg /S --wait
mzansi-apps install ~/Downloads/mzansi-demo.msi --allow-unsigned --arg /qn --wait

mzansi-apps list
mzansi-apps app <app-id>
mzansi-apps grant <app-id> ~/Documents Documents
mzansi-launch <app-id>
mzansi-launch <app-id> ~/Documents/report.txt

mzansi-apps jobs
mzansi-apps cancel <job-id>
mzansi-apps set-network <app-id> true
mzansi-apps uninstall <app-id> --arg /S
mzansi-apps uninstall <app-id> --delete-only
```

## Testing

- Rust: `cargo test --workspace` (91 tests at the time of writing, including `mzansi-appd`'s private-bus end-to-end test with a fake scope runner: consent refusal, EXE/MSI installs, registry, desktop entries, launch sandbox argv, grants and ungranted-file refusal, network toggle, cancel cleanup, uninstall and history).
- Fixtures: `scripts/build/m4-fixtures.sh` builds original MinGW-w64 GUI executables (`fixtures/m4/src/demo-app.c`), the NSIS EXE installer (`demo.nsi`), the wixl MSI (`demo.wxs`) and the slow NSIS cancellation fixture (`slow.nsi`). They contain no Microsoft or third-party binaries.
- Live VM: `tests/vm/test_m4_apps.py --iso <iso> --out-dir <dir>` boots the ISO under UEFI Secure Boot, attaches the fixtures on an ext4 USB image and exercises the real service/sandbox end to end. See `docs/testing/M4_TEST_REPORT.md` for the latest results.

## Limits and things not yet done

- **No compatibility database entries are published yet.** The in-project fixtures are marked `untested` until the complete flow passes and evidence is recorded; no third-party licensed EXE/MSI applications are available in this project environment.
- **Authenticode verification is not implemented.** Inspect reports `unsigned` or `certificate-present-unverified`; it never reports a publisher as verified. Catalog-signed MSI verification is not implemented either. G4's "tampered/invalid installer blocked" criterion is only partially addressed by content validation, consent and hash-based compatibility matching; tamper-evidence for signed files requires M4.2 work.
- **Installer size limit:** 256 MiB because inspection reads the file into memory once. Real-world installers above that are rejected with a clear diagnostic (streaming inspection is future work).
- **Network-install consent:** network is off by default for installers; a user can enable it in the GUI for installers that download components. No tests of online installers exist.
- **X11/Wayland:** Wine runs with whichever sockets the session exposes; Plasma Wayland + XWayland is the tested target. X11 keyboard-snooping limitations apply where XWayland/X11 is used.
- **AppArmor for the sandbox** is not yet loaded; Bubblewrap namespaces, per-app paths, systemd scopes and the per-user service are the enforced isolation today. An AppArmor profile for bwrap/Wine is planned as defence in depth (M4.5/M7).
- **Icons:** generated shortcuts use the generic `application-x-executable` icon; PE icon extraction is not implemented.
- **File associations** are explicit grants: an app receives a file argument only from a folder granted to it. Automatic registration of Windows file-type associations from the prefix is not implemented; generated `.desktop` entries do not claim MIME types.
- **Installer GUI click-through:** the Qt/QML App Installer is implemented and visually checked offscreen, and the live test drives the same install path with silent-installer arguments; a scripted click-through of the NSIS/WiX graphical wizards on Plasma is still pending (M4.9/M4.10).
- **G4 is not met.** All seven ADR-0005 validation requirements must be demonstrated on a freshly built M4 ISO before any G4 claim.

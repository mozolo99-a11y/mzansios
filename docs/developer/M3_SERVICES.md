# Mzansi OS system engine (M3) — services, D-Bus API and CLI

M3 delivers the first three Rust system services and the `mzansi` command line client. They live in the Cargo workspace under `engine/`:

| Crate | Binary | Bus name | Interface | Object path | Unit | Package |
| --- | --- | --- | --- | --- | --- | --- |
| `mzansi-hwd` | `/usr/libexec/mzansi/mzansi-hwd` | `os.mzansi.Hardware` | `os.mzansi.Hardware1` | `/os/mzansi/Hardware` | `mzansi-hwd.service` | `mzansi-hwd` |
| `mzansi-secd` | `/usr/libexec/mzansi/mzansi-secd` | `os.mzansi.Security` | `os.mzansi.Security1` | `/os/mzansi/Security` | `mzansi-secd.service` | `mzansi-secd` |
| `mzansi-pkgd` | `/usr/libexec/mzansi/mzansi-pkgd` | `os.mzansi.Packages` | `os.mzansi.Packages1` | `/os/mzansi/Packages` | `mzansi-pkgd.service` | `mzansi-pkgd` |
| `mzansi-cli` | `/usr/bin/mzansi` | – | – | – | – | `mzansi-cli` |
| `mzansi-ipc` | shared library | – | – | – | – | (statically linked) |
| `mzansi-core` | shared domain types | – | – | – | – | (statically linked) |

All four binary packages are built from the single source package `mzansi-engine` (`packaging/mzansi-engine/`). See [ADR-0012](../adr/0012-system-engine-implementation.md) for the design decisions behind the stack, authorization model, backends and confinement.

## D-Bus interfaces

All services are on the **system bus**. Every interface exposes:

- `Health() -> a{sv}` — keys: `service`, `version`, `status` (`ok`, `busy` or `degraded`), `uptime_seconds` (`t`), `backend`, `detail`.
- Versioned payloads are JSON strings with a top-level `"schema": 1` field.

### `os.mzansi.Hardware1`

| Method | Signature | Notes |
| --- | --- | --- |
| `Health` | `() -> a{sv}` | Read-only |
| `Inventory` | `() -> s` | JSON hardware inventory (schema 1), re-collected on each call |
| `Profile` | `() -> a{sv}` | Capability profile: `schema`, `generated_at`, `architecture`, `virtualization`, `battery`, `wifi`, `bluetooth`, `audio`, `removable_storage`, `displays_connected`, `gpus`, `secure_boot`, `tpm`, `fwupd`, `printers` |
| `FirmwareUpdates` | `() -> s` | JSON `{"schema":1,"backend":"fwupd","available":bool,"devices":N,"detail":"..."}`; fwupd is queried over the system bus and never asked to apply updates |

Inventory sources: `/proc/cpuinfo`, `/proc/meminfo`, `/proc/mounts`, `/proc/sys/kernel/hostname`, `/sys/class/dmi/id/*`, `/sys/class/block/*`, `/sys/class/net/*`, `/sys/bus/usb/devices/*`, `/sys/bus/pci/devices/*` (class `0x03xxxx` display devices), `/sys/class/sound/card*`, `/sys/class/drm/card*-*`, `/sys/class/bluetooth/hci*`, `/sys/class/tpm/tpm0`, `/sys/class/power_supply/*/type`, `/sys/firmware/efi/efivars/SecureBoot-*`, `/etc/cups/printers.conf`, `/run/cups/printers.conf`. No subprocess is executed.

### `os.mzansi.Security1`

| Method | Signature | Authorization | Notes |
| --- | --- | --- | --- |
| `Health` | `() -> a{sv}` | none | `degraded` when AppArmor is not enabled |
| `Status` | `() -> s` | none | JSON security posture (schema 1): `secure_boot`, `apparmor`, `firewall`, `disk_encryption`, `updates`, `antivirus`, `warnings`, `recommendations` |
| `SetFirewallEnabled(enabled: b)` | `(b) -> ()` | polkit `os.mzansi.secd.firewall.enable` / `os.mzansi.secd.firewall.disable` | Runs `<ufw> --force enable|disable`; logged with the caller's unique bus name |

`status` blocks: `secure_boot.state` (`enabled|disabled|unsupported`); `apparmor` (`enabled`, `enforcing`, `complain`); `firewall` (`backend:"ufw"`, `installed`, `active`, `default_incoming`, `rule_count`); `disk_encryption.state` (`luks-active|none-detected`); `updates` (`status: available|unknown`, `pending_security`, `pending_total`, from `mzansi-pkgd` `UpdateSummary`); `antivirus` (`status:"not-integrated"` plus the explicit no-antivirus claim).

### `os.mzansi.Packages1`

| Method | Signature | Authorization | Notes |
| --- | --- | --- | --- |
| `Health` | `() -> a{sv}` | none | `busy` while a transaction is running |
| `Backends` | `() -> s` | none | JSON evaluation of apt (controlled subprocess), PackageKit and Flatpak availability |
| `Search(query: s)` | `(s) -> s` | none | JSON `{"schema":1,"query":...,"results":[{name,summary}]}`; validated query, max 50 results |
| `Installed()` | `() -> s` | none | JSON `{"schema":1,"count":N,"packages":[{name,version,architecture,summary}]}` from `/var/lib/dpkg/status` |
| `UpdateSummary()` | `() -> s` | none | JSON `{"schema":1,"checked_at":...,"total_upgradable":N,"security_upgradable":N,"packages":[{name,current,candidate,security}],"backend":"apt-simulated","detail":...}` from `apt-get -s upgrade` |
| `Install(name: s)` | `(s) -> s` | polkit `os.mzansi.pkgd.install` | Returns a job id; one transaction at a time |
| `Remove(name: s)` | `(s) -> s` | polkit `os.mzansi.pkgd.remove` | Refuses protected packages and packages that are not installed |
| `RefreshCatalog()` | `() -> s` | polkit `os.mzansi.pkgd.refresh` | Runs `apt-get -q update` as a job |
| `JobStatus(id: s)` | `(s) -> s` | none | JSON job record: `id`, `action`, `package`, `state` (`running|succeeded|failed`), `phase`, `progress`, `exit_code`, `caller`, `started_at`, `finished_at`, `log_tail`, `summary` |
| `Jobs()` | `() -> s` | none | JSON array of the last 20 job records |
| `History()` | `() -> s` | none | JSON array from `/var/lib/mzansi/pkgd/history.json` (last 100 entries) |

Signals: `JobChanged(id: s, state: s, progress: u)` and `JobFinished(id: s, success: b, summary: s)`.

Validation rules: package names must match `[a-z0-9][a-z0-9+.-]{1,79}`; search queries are 1–64 characters from `[A-Za-z0-9 +._-]` and must not start with `-`. Callers cannot pass options, paths or commands. The pre-update snapshot hook path is `/usr/libexec/mzansi/recd-pre-update` (provided by `mzansi-recd` in M5; its absence is recorded in the job summary).

## `mzansi` CLI

```
mzansi version
mzansi health [hwd|secd|pkgd|all]
mzansi hardware inventory [--json]
mzansi hardware profile [--json]
mzansi hardware firmware
mzansi security status [--json]
mzansi security firewall status|enable|disable
mzansi packages search <query> [--json]
mzansi packages installed [--json] [--limit N]
mzansi packages backends
mzansi packages updates [--json]
mzansi packages install <name> [--no-wait]
mzansi packages remove <name> [--no-wait]
mzansi packages refresh [--no-wait]
mzansi packages job <id>
mzansi packages jobs
mzansi packages history
```

Exit codes: 0 success; 1 D-Bus/authorization/transaction failure; 2 usage error (clap). Transaction commands poll `JobStatus` every 200 ms, print state/phase/progress lines, then the final summary (and the last log lines on failure). D-Bus errors are printed as `mzansi: <error-name>: <message>`.

## Authorization model

Mutating methods take the caller's unique bus name from the message header and call the service authorizer. The default authorizer (in `mzansi-ipc`) resolves the UID with `org.freedesktop.DBus.GetConnectionUnixUser`; UID 0 is authorized, other callers are checked with polkit `CheckAuthorization` for the specific action id with **no interaction** (`flags = 0`). Unreachable bus/polkit means denied. The shipped polkit policies use `auth_admin` defaults, so in M3 a normal user's CLI request fails with `org.freedesktop.DBus.Error.AccessDenied`; `sudo mzansi ...` works. Interactive prompts are part of the M5 desktop applications.

## Build, test and vendor

From the builder (WSL Ubuntu 26.04 with Rust 1.93.1):

```bash
cd engine
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace          # unit, fixture and private-bus D-Bus integration tests
cargo build --release --locked  # produces target/release/{mzansi-hwd,mzansi-secd,mzansi-pkgd,mzansi}
# Optional offline vendoring (119 crates, ~109 MB unpacked; vendor/ is not committed):
bash ../scripts/build/vendor-engine.sh
cargo build --release --locked --offline
```

The D-Bus integration tests spawn a private `dbus-daemon --session --print-address=1 --nofork` and need no system bus or root polkit: `pkgd` tests use the in-memory `MockBackend` and injected allow/deny authorizers, `secd` tests use fixture roots with a fake `ufw`, and `hwd` tests read the host's real sysfs/procfs read-only. On the live image, `tests/vm/test_m3_services.py` runs the full matrix against the real services.

## Packaging layout

`packaging/mzansi-engine/` contains the Debian packaging (`debian/`) plus the integration files copied by `debian/rules`:

- `units/` — hardened systemd units (`Type=notify`, `WatchdogSec=30`, `Restart=on-failure`, `NoNewPrivileges`, `ProtectHome`, `ProtectSystem`, syscall/capability restrictions)
- `dbus/` — system bus policy (`/usr/share/dbus-1/system.d/os.mzansi.*.conf`)
- `dbus-services/` — D-Bus activation files (`/usr/share/dbus-1/system-services/`)
- `polkit/` — polkit action definitions (`/usr/share/polkit-1/actions/`)
- `apparmor/` — AppArmor profiles (`/etc/apparmor.d/mzansi-hwd`, `mzansi-secd`, `mzansi-pkgd`)

`packaging/mzansi-testpkg/` builds the tiny marker package published in the signed local repository for transaction tests; it is not part of the default image package seed.

## Current limits (M3)

- `Cancel(job)` and version-pinned installs are not implemented; one transaction runs at a time.
- Flatpak and PackageKit are evaluated and reported as unavailable rather than integrated.
- Non-interactive polkit only; interactive authentication reaches the CLI/services with the M5 desktop apps.
- `mzansi-pkgd`'s AppArmor profile is intentionally broad (dpkg maintainer scripts need system write access) and will be tightened during the M7 security audit.
- `mzansi-recd` and `mzansi-appd` remain out of scope for M3 (M5/M4).

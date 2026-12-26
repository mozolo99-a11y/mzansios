# M5.1 recovery service and Recovery Manager (`mzansi-recd`)

Status: **implemented and unit/D-Bus tested; live-ISO verification in progress** (see `docs/testing/M5_TEST_REPORT.md`). This document describes the recovery engine and the Recovery Manager app, including the limits that the UI states explicitly.

## Components

| Component | Package / location | Purpose |
| --- | --- | --- |
| Recovery service | `mzansi-recd` → `/usr/libexec/mzansi/mzansi-recd` | System-bus service `os.mzansi.Recovery` (`os.mzansi.Recovery1` at `/os/mzansi/Recovery`). Root with polkit on every mutating method; hardened systemd unit, D-Bus policy/activation, AppArmor profile `mzansi-recd`. |
| CLI | `/usr/bin/mzansi-recovery` (package `mzansi-recd`) | Scriptable client for status, snapshots, history, snapshot create/delete, backup, restore, diagnostics, boot/USB status and the disabled M6 hooks. |
| Recovery Manager | `mzansi-recovery-manager` (`desktop/mzansi-recovery`, package `mzansi-recovery`) | Qt 6/QML app over the real service: always-visible snapshot caveat, snapshot list/create/delete, encrypted restic backup/restore fields, diagnostics button, recovery history, and honest M6 "not enabled yet" cards for boot repair and recovery USB. |
| Btrfs tools | `btrfs-progs` | Required by `mzansi-recd` for root snapshots. |
| Backup engine | `restic` | Required by `mzansi-recd` for encrypted repository backup/restore. Passphrase is passed to the restic child only through `RESTIC_PASSWORD` in its environment; it never appears in argv, history, replies or logs. |
| Polkit agent | `polkit-kde-agent-1` (Plasma session) | Required for interactive authorization when a desktop application asks the system services to perform an administrative action. |

## D-Bus API (`os.mzansi.Recovery1`, system bus)

| Method | Arguments → reply | Polkit action | Notes |
| --- | --- | --- | --- |
| `Health` | `() → a{sv}` | — | `service=mzansi-recd`, `status=ok`, version, uptime, backend, detail, snapshots count. |
| `Status` | `() → s` JSON | — | Root filesystem, Btrfs tool/version, whether `/var/lib/mzansi/snapshots` is a separately mounted subvolume, snapshot readiness/detail, restic availability, tar availability, boot-repair/recovery-USB status (disabled until M6), caveats, history count. |
| `Snapshots` | `() → s` JSON | — | Snapshot records (name, path, created_at, reason, readonly, exists) plus the caveat. |
| `History` | `() → s` JSON | — | Recent recovery operations, newest first (max 100); never contains passphrases. |
| `CreateSnapshot` | `(s reason) → s` JSON | `os.mzansi.recd.snapshot.create` | Refused on non-Btrfs roots or when the snapshot directory is not a separate mount; creates `btrfs subvolume snapshot -r / <dir>/snap-<stamp>` and records metadata. |
| `PruneSnapshot` | `(s name) → s` JSON | `os.mzansi.recd.snapshot.delete` | Deletes only snapshots recorded by this service under its managed snapshot directory. |
| `CreateBackup` | `(s paths_json, s repository, s passphrase) → s` JSON | `os.mzansi.recd.backup` | `paths_json` is a JSON array of 1–16 absolute non-symlink paths outside `/proc /sys /dev /run`; repository must be outside the backed-up paths. Initialises the restic repo if needed and runs `restic --json backup`. |
| `RestoreBackup` | `(s repository, s target, s passphrase) → s` JSON | `os.mzansi.recd.restore` | Runs `restic restore latest --target <target>`; target must be an absolute directory outside `/proc /sys /dev /run`. |
| `CreateDiagnostics` | `() → s` JSON | `os.mzansi.recd.diagnostics` | Writes `diagnostics-<stamp>.tar.gz` (0600) under `/var/lib/mzansi/recd/diagnostics` containing `os-release.txt`, `mounts.txt`, `health.txt`, `hardware-inventory.txt`, `security-status.txt`, `updates.txt`, `journal-boot.txt`. No `/etc/shadow` or credential files. |
| `BootRepairStatus` / `RecoveryUsbStatus` | `() → s` JSON | — | Honest `available=false`, `validated_in=M6` with reasons. |
| `RepairBoot` | `() → s` | `os.mzansi.recd.boot.repair` | Typed and polkit-protected hook; currently fails closed with the M6 validation message and records the failed operation. |
| `CreateRecoveryUsb` | `(s device) → s` | `os.mzansi.recd.recovery_usb` | Typed and polkit-protected hook; currently fails closed with the M6 validation message. |

Authorization uses the caller's unique system-bus name and `CheckAuthorization` (root bypasses polkit). The default authorizer is currently non-interactive; non-root desktop authorization through the polkit agent is part of the M5 application slice. The service is fail-closed when polkit is unavailable.

## Snapshot caveat (always shown in the UI)

- Root snapshots require a **Btrfs root filesystem** and a **separately mounted snapshot subvolume** at `/var/lib/mzansi/snapshots` (the M6 installer layout provides `@snapshots`). On ext4/overlay roots (including the live ISO) the service reports snapshots as unavailable and refuses to create any; nothing is simulated.
- Root snapshots cover only the root subvolume. User data on separate subvolumes/mounts (`@home`), external drives, swap and LUKS keys are **not** included.
- Snapshots are not backups. Backups are encrypted restic repositories on a destination chosen by the user.
- Rollback from a snapshot is a recovery-environment operation; it is not enabled or claimed until M6 validation.

## Diagnostics and privacy

Diagnostics bundles are administrator-only, written mode 0600, and contain OS release, mounts, Mzansi service health/status/inventory/update JSON, and the last 500 boot journal lines. They are intended for support and should be reviewed before sharing. No passphrases or `/etc/shadow` content are included; the service never logs passphrases.

## CLI examples

```bash
mzansi-recovery status
mzansi-recovery snapshots
mzansi-recovery history

sudo mzansi-recovery diagnostics
sudo mzansi-recovery snapshot-create --reason "before update"
sudo mzansi-recovery snapshot-delete snap-1766...

printf '%s\n' 'long passphrase' > ~/.backup-pass && chmod 600 ~/.backup-pass
sudo mzansi-recovery backup --repo /home/mzansi/backup-repo \
  --password-file /home/mzansi/.backup-pass /home/mzansi/Documents
sudo mzansi-recovery restore --repo /home/mzansi/backup-repo \
  --target /home/mzansi/Restore --password-file /home/mzansi/.backup-pass

mzansi-recovery boot-status
sudo mzansi-recovery repair-boot          # fails closed until M6 validation
```

Passphrases can also be supplied to the CLI through the `MZANSI_RECOVERY_PASSPHRASE` environment variable (not through command-line arguments). The D-Bus method transports the passphrase to the root service, so only trusted local callers that have passed polkit reach that code path.

## Tests

- Rust: `cargo test -p mzansi-recd` — 8 unit tests (mount parsing, validation, state persistence, non-Btrfs refusal, snapshot create/list/prune with fake runner, backup/restore round trip and no passphrase in argv/history, diagnostics, disabled M6 hooks) and a private-bus D-Bus integration test covering health, status, fail-closed/authorized polkit behavior, snapshots, backup, restore, diagnostics, history and disabled M6 hooks.
- Live VM: `tests/vm/test_m5_recovery.py --iso <iso> --out-dir <dir>` boots the live ISO, verifies the service, AppArmor confinement, non-root denials, diagnostics bundle, non-Btrfs snapshot refusal, real restic backup/restore round trip with wrong-passphrase failure, M6 disabled hooks, history redaction and the Recovery Manager offscreen render.
- Host-level integration (`tests/integration/m5_btrfs_restic.sh`): creates a loopback Btrfs filesystem with separate root and snapshot subvolumes, runs real `btrfs subvolume snapshot -r` and delete through the service backend, verifies the snapshot is read-only and prunable, then runs a real restic encrypted backup/restore and wrong-passphrase failure. This is host evidence; a Btrfs **VM** round trip on the installed system still belongs to the M6 validation (G5.4/G6).
- The live ISO root is not Btrfs, so root snapshot creation is expected to be unavailable there and to fail honestly.

## Limits (must stay visible)

- Root snapshot creation is not available on the live ISO's ext4/overlay root; the UI and CLI report this honestly.
- Rollback, boot repair and recovery USB creation are **not enabled**; typed/polkit-protected hooks exist but fail closed until M6 validation.
- Backups use restic; the repository passphrase is not stored by Mzansi. Losing it makes the backup unrecoverable. Keys via Secret Service are a future slice.
- The AppArmor profile for `mzansi-recd` is broad where restic/tar/btrfs need filesystem access; tightening with child profiles is tracked for the M7 audit.
- The Recovery Manager is a real frontend over the service; live GUI visual evidence and interactive polkit authorization from the Plasma session are part of the M5 application/evidence slices.

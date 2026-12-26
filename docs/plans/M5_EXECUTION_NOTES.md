# M5 (Mzansi applications) — execution notes

**Status:** M5 has started; G5 is not met. M5.1 (`mzansi-recd` + Recovery Manager) is implemented, unit/D-Bus tested, host Btrfs/restic integration tested, and in live-ISO verification. M5.2–M5.7 (Software Centre, Security Centre, Hardware Manager, Update Manager, Welcome, full Settings/KCM coverage) are not complete.

## M5.1 — Recovery service and Recovery Manager

Implemented (commit `297481d`, fixes in `b20288d`…`5956675`):

- `engine/crates/mzansi-recd`: system-bus service `os.mzansi.Recovery` / `os.mzansi.Recovery1`, `mzansi-recovery` CLI, backend with real `btrfs` snapshot/delete and real `restic` encrypted backup/restore, diagnostics bundle, persisted state/history, polkit actions, M6 boot-repair/recovery-USB hooks that fail closed.
- `desktop/mzansi-recovery`: Qt 6/QML Recovery Manager (`mzansi-recovery-manager`) over the real service with always-visible snapshot caveat, snapshot list/create/delete, backup/restore fields, diagnostics button, history and disabled M6 cards.
- Packaging: `mzansi-recd` (binary package in `mzansi-engine`), `mzansi-recovery`, AppArmor profile, systemd unit, D-Bus policy/activation, polkit policy, `btrfs-progs`, `restic`, `polkit-kde-agent-1`.
- Tests: 9 Rust tests in `mzansi-recd` (8 unit + 1 private-bus D-Bus); live VM test `tests/vm/test_m5_recovery.py`; host integration `tests/integration/m5_btrfs_restic.sh` (real loopback Btrfs snapshot/prune + real restic round trip, PASS on host).
- Docs: `docs/developer/M5_RECOVERY.md`.

Live-ISO caveat: the live ISO root is overlay/ext4, so root snapshots are expected to be unavailable there and are refused honestly; real Btrfs snapshot creation was exercised in the host loopback integration. Full Btrfs VM/installed-system validation remains M6 (G5.4 requires a Btrfs VM; a live-session Btrfs test disk cannot change the read-only casper root).

## M5.4 — Hardware Manager (source prepared, not yet in an evidence ISO)

`desktop/mzansi-hardware` and `packaging/mzansi-hardware` contain a Qt 6/QML Hardware Manager over `os.mzansi.Hardware1` (system/CPU/memory/profile, storage, network, USB, graphics/displays, audio/Bluetooth/printers, fwupd delegation, honest unavailable state). It compiles and renders cleanly offscreen (no QML warnings); it is **not yet listed in `image/m1/packages.list`/`dev-repo.sh` or verified on a live ISO**. Do not count it as delivered until packaged, added to an ISO and tested.

## Next slices (not started)

- M5.2 Software Centre: AppStream-based catalogue, APT/Mzansi/Flatpak/Windows-via-Wine labels, install/remove/update via pkgd, compat DB and appd launch integration; requires interactive polkit authorization path.
- M5.3 Security Centre (+ Security KCM): real secd status/change with confirmation, app/sandbox permission summary from appd, security history, explicit no-antivirus statement.
- M5.5 Update Manager (+ Update KCM): checks/install/history/reboot notice and recd pre-update snapshot integration once recd is wired into pkgd's hook path; failed-transaction recovery.
- M5.6 Welcome: first-login flow; installed-VM evidence waits for M6.
- M5.7 full Settings/KCM coverage, accessibility review, package/test evidence, G5 report.

## Cross-cutting M5 needs

- Interactive polkit authorization for desktop apps (`mzansi-ipc` default authorizer is still non-interactive `allow_interaction=false`; `polkit-kde-agent-1` is now in the ISO seed). M3 non-root denial tests must be rechecked after switching.
- Update `mzansi` CLI health to include `recd` (currently `mzansi-recovery` is the client).
- AppArmor audit of broad `mzansi-recd` profile (M7).

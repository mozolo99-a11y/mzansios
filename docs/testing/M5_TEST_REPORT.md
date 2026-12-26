# M5 Applications Test Report (in progress — M5.1)

**Date:** 2026-12-26  
**ISO tested (M5.1 + M6.1 prototype):** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `e43b5cd5d77c4d0a3485e6e075068c92fd4af3cec25db9a847bb07200701e8a8`, commit `0ad464b`, 1,169 packages. M4 engine PASS was recorded on the preceding ISO `2433f4d1…` (commit `5956675`); the M4 engine source is unchanged in this ISO.  
**Status:** M5 has started. **G5 is not met.** M5.1 (recovery service + Recovery Manager) live test **PASS — 40/40 checks** in 704.15 s on ISO `e43b5cd5…` after the AppArmor `net_admin` and test-marker fixes. Earlier 38/40 on ISO `2433f4d1…` is superseded.

## 1. Verified in this cycle

| Test | Result | Evidence |
| --- | --- | --- |
| Rust workspace (`cargo test --workspace`) | **PASS** — 101 tests / 46 suites (including `mzansi-appd` 9 tests and `mzansi-recd` 9 tests: 8 unit + 1 private-bus D-Bus) | `/tmp/mzansi-ws-test.log`; clippy `-D warnings` and fmt clean |
| Host-level real Btrfs + restic integration (`tests/integration/m5_btrfs_restic.sh`) | **PASS** — loopback Btrfs with separate root/snapshot subvolumes; real `btrfs subvolume snapshot -r` captured read-only root data; prune deleted it; real restic encrypted backup/restore round trip verified; wrong passphrase failed without leaking secret | `docs/testing/evidence/m5/btrfs-restic-host.log` |
| Live `test_m5_recovery.py` on ISO `e43b5cd5…` | **PASS — 40/40** in 704.15 s | `docs/testing/evidence/m5/recovery-result.json`, `recovery-serial.log` |
| Live checks passed | packages present; `mzansi-recd` D-Bus activated, healthy, AppArmor-confined (`mzansi-recd (enforce)`); honest non-Btrfs status on live overlay root; non-root polkit denials for snapshot/diagnostics/backup/repair-boot/recovery-usb with no history side effects; authorized diagnostics bundle (0600 root, 755 directory inside 0700 state dir) with all expected members; non-Btrfs snapshot refused with reason; M6 hooks disabled; real restic backup (snapshot `ed56953b…`) and restore content match; wrong passphrase fails cleanly; history records outcomes with no passphrase; Recovery Manager GUI `mzansi-recovery-manager --screenshot` offscreen render 107,718 bytes with 0 QML warnings | `recovery-result.json` details |
| Live `test_m4_apps.py` (preceding ISO `2433f4d1…`, unchanged engine source) | **PASS — 58/58** in 342.0 s | `docs/testing/M4_TEST_REPORT.md`, `docs/testing/evidence/m4/apps-result.json` |
| Boot matrix (same ISO) | **PASS** — UEFI Secure Boot 75.77 s, UEFI 71.21 s, BIOS 78.26 s | `docs/testing/evidence/final-chain-summary.log`; boot result files were not copied before the chain was interrupted |
| M3 services and Explorer live reruns | **Not completed** on this ISO — the combined evidence chain was cancelled by a server restart while the M3 services test was running. M3 engine evidence remains as recorded in `M3_TEST_REPORT.md`; final re-verification is pending | — |

## 2. M5 application status

| WP | Deliverable | State |
| --- | --- | --- |
| M5.1 | `mzansi-recd` + `mzansi-recovery` CLI + Recovery Manager app | Implemented; host Btrfs/restic PASS; live **40/40 PASS** on ISO `e43b5cd5…`; Btrfs VM rollback/recovery-environment validation belongs to M6 |
| M5.2 | Software Centre | Not started |
| M5.3 | Security Centre (+ Security KCM) | Not started |
| M5.4 | Hardware Manager | Initial Qt/QML source and packaging prepared and offscreen-rendered cleanly; **not yet added to the ISO or live-tested** |
| M5.5 | Update Manager (+ Update KCM) | Not started; recd pre-update snapshot hook not wired into pkgd yet |
| M5.6 | Welcome | Not started |
| M5.7 | Full Settings/KCM coverage, accessibility, G5 report | Not started |

## 3. M5 defects / follow-ups

- Recovery service: fixed restic cache under `/root` AppArmor denial by setting child `HOME`/`XDG_CACHE_HOME` to `/var/lib/mzansi/recd`; fixed `journalctl` `capable net_admin` denial by allowing that capability in the recd profile. Verified live PASS 40/40 on ISO `e43b5cd5…`.
- M5 test harness: diagnostics bundle inspected with `sudo` because `/var/lib/mzansi/recd` is root-only; wrong-passphrase test uses `shell.run`; marker renamed.
- Live M3 services/Explorer final rerun still needs one clean pass on the latest ISO (the earlier combined chain was cancelled by the server restart during the M3 services test).
- Interactive polkit (`allow_interaction=true`) is still not enabled for desktop apps; `polkit-kde-agent-1` is now in the ISO seed. M3 non-root denial tests must be rechecked after switching.

## 4. G5 exit criteria — not met

All of G5.1–G5.5 remain open: no packaged Software Centre, Security Centre, Welcome, Update Manager or full Settings coverage; M5.1 is only the first application slice and requires its Btrfs VM validation in M6. Nothing in this report should be read as a G5 claim.

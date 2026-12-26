# M5 Applications Test Report (in progress — M5.1)

**Date:** 2026-12-26  
**ISO tested:** `Mzansi-OS-0.1.0-dev.20261226-amd64.iso`, SHA-256 `2433f4d15e0628e6d69b3253b2e6b48e6eb48c9c2d8f872d847a0c1733da01f1`, commit `5956675`, 1,150 packages.  
**Status:** M5 has started. **G5 is not met.** M5.1 (recovery service + Recovery Manager) is implemented; its live test scored 38/40 on this ISO. One failure was a test-output marker bug and one was a real but benign AppArmor capability probe from `journalctl` (`capable net_admin`) inside the diagnostics bundle command; both fixes are committed (`d8aa9ad`, profile now allows `net_admin`, test marker renamed) but a fresh ISO and a repeat of the 40-check live test were not run before this report was written.

## 1. Verified in this cycle

| Test | Result | Evidence |
| --- | --- | --- |
| Rust workspace (`cargo test --workspace`) | **PASS** — 101 tests / 46 suites (including `mzansi-appd` 9 tests and `mzansi-recd` 9 tests: 8 unit + 1 private-bus D-Bus) | `/tmp/mzansi-ws-test.log`; clippy `-D warnings` and fmt clean |
| Host-level real Btrfs + restic integration (`tests/integration/m5_btrfs_restic.sh`) | **PASS** — loopback Btrfs with separate root/snapshot subvolumes; real `btrfs subvolume snapshot -r` captured read-only root data; prune deleted it; real restic encrypted backup/restore round trip verified; wrong passphrase failed without leaking secret | `docs/testing/evidence/m5/btrfs-restic-host.log` |
| Live `test_m5_recovery.py` on the ISO | **38/40** — failures: `diagnostics_no_shadow_file` (test output marker itself contained the word "SHADOW"), `no_apparmor_denials` (1 benign `capable net_admin` denial from `journalctl` under the recd profile) | `docs/testing/evidence/m5/recovery-result.json`, `recovery-serial.log` |
| Live checks passed | packages present; `mzansi-recd` D-Bus activated, healthy, AppArmor-confined (`mzansi-recd (enforce)`); honest non-Btrfs status on live overlay root; non-root polkit denials for snapshot/diagnostics/backup/repair-boot/recovery-usb with no history side effects; authorized diagnostics bundle (0600 root, 755 directory inside 0700 state dir) with all expected members; non-Btrfs snapshot refused with reason; M6 hooks disabled; real restic backup (snapshot `ed56953b…`) and restore content match; wrong passphrase fails cleanly; history records outcomes with no passphrase; Recovery Manager GUI `mzansi-recovery-manager --screenshot` offscreen render 107,718 bytes with 0 QML warnings | `recovery-result.json` details |
| Live `test_m4_apps.py` (same ISO) | **PASS — 58/58** in 342.0 s | `docs/testing/M4_TEST_REPORT.md`, `docs/testing/evidence/m4/apps-result.json` |
| Boot matrix (same ISO) | **PASS** — UEFI Secure Boot 75.77 s, UEFI 71.21 s, BIOS 78.26 s | `docs/testing/evidence/final-chain-summary.log`; boot result files were not copied before the chain was interrupted |
| M3 services and Explorer live reruns | **Not completed** on this ISO — the combined evidence chain was cancelled by a server restart while the M3 services test was running. M3 engine evidence remains as recorded in `M3_TEST_REPORT.md`; final re-verification is pending | — |

## 2. M5 application status

| WP | Deliverable | State |
| --- | --- | --- |
| M5.1 | `mzansi-recd` + `mzansi-recovery` CLI + Recovery Manager app | Implemented; host Btrfs/restic PASS; live 38/40 with two fixes pending re-verification; Btrfs VM rollback/recovery-environment validation belongs to M6 |
| M5.2 | Software Centre | Not started |
| M5.3 | Security Centre (+ Security KCM) | Not started |
| M5.4 | Hardware Manager | Initial Qt/QML source and packaging prepared and offscreen-rendered cleanly; **not yet added to the ISO or live-tested** |
| M5.5 | Update Manager (+ Update KCM) | Not started; recd pre-update snapshot hook not wired into pkgd yet |
| M5.6 | Welcome | Not started |
| M5.7 | Full Settings/KCM coverage, accessibility, G5 report | Not started |

## 3. M5 defects / follow-ups

- Recovery service: fixed restic cache under `/root` AppArmor denial by setting child `HOME`/`XDG_CACHE_HOME` to `/var/lib/mzansi/recd`; fixed `journalctl` `capable net_admin` denial by allowing that capability in the recd profile (diagnostics bundle uses a local boot journal export).
- M5 test harness: diagnostics bundle must be inspected with `sudo` because `/var/lib/mzansi/recd` is intentionally root-only; wrong-passphrase test must use `shell.run` (not JSON-wrapped exit code); marker renamed to avoid the word "shadow". Fixes committed in `d8aa9ad`/`5956675`.
- Live M3 services/Explorer and M5.1 re-run still need one clean pass on a freshly built ISO with `d8aa9ad`+ included.
- Interactive polkit (`allow_interaction=true`) is still not enabled for desktop apps; `polkit-kde-agent-1` is now in the ISO seed. M3 non-root denial tests must be rechecked after switching.

## 4. G5 exit criteria — not met

All of G5.1–G5.5 remain open: no packaged Software Centre, Security Centre, Welcome, Update Manager or full Settings coverage; M5.1 is only the first application slice and requires its Btrfs VM validation in M6. Nothing in this report should be read as a G5 claim.

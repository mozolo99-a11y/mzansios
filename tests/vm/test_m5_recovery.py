#!/usr/bin/env python3
"""Interactive M5.1 test: mzansi-recd and the Recovery Manager on a live VM.

Boots the ISO under UEFI Secure Boot, logs in on the serial console as the
unprivileged live user and verifies:

* mzansi-recd starts via D-Bus activation, is healthy and AppArmor-confined;
* status is honest on the live ISO's non-Btrfs root (snapshots unavailable with
  the root-filesystem reason; M6 boot-repair/recovery-USB hooks disabled);
* non-root mutating calls are denied by polkit with no side effects;
* authorized diagnostics creation produces a root-only tar.gz with the expected
  bundle members and no /etc/shadow;
* an authorized restic backup/restore round trip works for test data, wrong
  passphrases fail cleanly, and no passphrase appears in history or replies;
* an authorized snapshot request on a non-Btrfs root fails with the honest
  reason and records the failed operation;
* the Recovery Manager GUI loads the real service status (offscreen screenshot).
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_start_menu import OVMF_CODE, OVMF_VARS, SerialConsole, log  # noqa: E402

ANSI_RE = re.compile(r"\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b\[[0-9;?]*[a-zA-Z]")


def clean(text: str) -> str:
    return ANSI_RE.sub("", text).replace("\r", "")


class Shell:
    def __init__(self, console: SerialConsole) -> None:
        self.console = console

    def run(self, command: str, timeout: float = 60.0) -> tuple[int | None, str]:
        marker = "__M5EXIT=$?"
        ok, raw = self.console.command(f"{{ {command} ; }} 2>&1; echo \"{marker}\"", timeout=timeout)
        text = clean(raw)
        match = re.findall(r"__M5EXIT=(\d+)", text)
        code = int(match[-1]) if match else None
        return code, text

    def text(self, command: str, timeout: float = 60.0) -> str:
        _, out = self.run(command, timeout)
        return out

    def json(self, command: str, timeout: float = 60.0) -> tuple[object | None, int | None, str]:
        code, out = self.run(f"echo __M5JSON__; {command}; echo __M5END__", timeout=timeout)
        match = re.search(r"__M5JSON__\s*(.*?)\s*__M5END__", out, re.S)
        payload = match.group(1).strip() if match else ""
        try:
            return json.loads(payload), code, out
        except Exception:  # noqa: BLE001
            return None, code, out


def main() -> int:
    parser = argparse.ArgumentParser(description="Interactive M5.1 recovery test")
    parser.add_argument("--iso", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--accel", choices=["kvm", "tcg"], default="kvm")
    args = parser.parse_args()

    iso = Path(args.iso).resolve()
    out_dir = Path(args.out_dir).resolve()
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    vars_copy = out_dir / "ovmf-vars.fd"
    shutil.copy2(OVMF_VARS, vars_copy)
    serial_sock = out_dir / "serial.sock"
    qemu_log = out_dir / "qemu.log"
    serial_log = out_dir / "serial.log"
    serial_sock.unlink(missing_ok=True)

    cmd = [
        "qemu-system-x86_64",
        "-name",
        "mzansi-m5-recovery-test",
        "-m",
        "3072",
        "-smp",
        "2",
        "-cdrom",
        str(iso),
        "-netdev",
        "user,id=net0",
        "-device",
        "virtio-net-pci,netdev=net0",
        "-audiodev",
        "none,id=snd0",
        "-device",
        "intel-hda",
        "-device",
        "hda-duplex,audiodev=snd0",
        "-device",
        "virtio-tablet-pci",
        "-device",
        "virtio-vga,xres=1280,yres=800",
        "-display",
        "none",
        "-serial",
        f"unix:{serial_sock},server=on,wait=off",
        "-monitor",
        "none",
        "-accel",
        args.accel,
        "-machine",
        "q35,smm=on",
        "-global",
        "driver=cfi.pflash01,property=secure,value=on",
        "-drive",
        f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
        "-drive",
        f"if=pflash,format=raw,file={vars_copy}",
    ]
    log(f"booting {iso.name} under UEFI Secure Boot for the M5.1 recovery test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name, "checks": {}, "details": {}}
    started = time.monotonic()
    qemu_out = qemu_log.open("wb")
    process = subprocess.Popen(cmd, stdout=qemu_out, stderr=subprocess.STDOUT)
    console: SerialConsole | None = None
    try:
        console = SerialConsole(serial_sock, serial_log)
        if not console.wait_for(b"login: ", 180):
            result["reason"] = "no serial login prompt within 180s"
            raise RuntimeError(result["reason"])
        console.send("mzansi\n")
        if not console.wait_for(b"mzansi@mzansi-live", 45):
            result["reason"] = "serial login as mzansi failed"
            raise RuntimeError(result["reason"])
        if not console.wait_for(b"MZANSI_SELFTEST_DONE", 180):
            log("warning: live self-test marker not seen")
        console.pump(1.0)
        console.send("stty -echo\n")
        console.pump(0.5)
        shell = Shell(console)
        checks: dict[str, bool] = result["checks"]
        details: dict[str, object] = result["details"]

        env_out = shell.text(
            "export XDG_RUNTIME_DIR=/run/user/1000; "
            "export DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; echo M5ENV",
            timeout=30,
        )
        checks["session_env"] = "M5ENV" in env_out
        packages = shell.text("dpkg-query -W mzansi-recd mzansi-recovery btrfs-progs restic polkit-kde-agent-1 2>&1")
        details["packages"] = packages.strip()
        checks["packages_installed"] = all(
            pkg in packages
            for pkg in ("mzansi-recd", "mzansi-recovery", "btrfs-progs", "restic", "polkit-kde-agent-1")
        )
        log(f"packages ok={checks['packages_installed']}")

        # Activate and check the service.
        status, code, raw = shell.json("mzansi-recovery status", timeout=45)
        details["status"] = status
        checks["status_json"] = code == 0 and isinstance(status, dict) and status.get("schema") == 1
        if isinstance(status, dict):
            checks["status_root_reported"] = status.get("root_filesystem") in ("overlay", "ext4", "btrfs", "unknown")
            checks["status_non_btrfs_refusal"] = status.get("snapshots_supported") is False and "not Btrfs" in status.get("snapshot_support_detail", "") if status.get("root_filesystem") != "btrfs" else status.get("snapshots_supported") is True
            checks["status_backup_restic"] = status.get("backup", {}).get("engine") == "restic" and status.get("backup", {}).get("available") is True and bool(status.get("backup", {}).get("version"))
            checks["status_diagnostics"] = status.get("diagnostics", {}).get("tar_available") is True
            checks["status_boot_repair_disabled"] = status.get("boot_repair", {}).get("available") is False and "M6" in status.get("boot_repair", {}).get("reason", "")
            checks["status_usb_disabled"] = status.get("recovery_usb", {}).get("available") is False and "M6" in status.get("recovery_usb", {}).get("reason", "")
            checks["status_caveat"] = any("not backups" in caveat for caveat in status.get("caveats", []))
        else:
            for key in ("status_root_reported", "status_non_btrfs_refusal", "status_backup_restic", "status_diagnostics", "status_boot_repair_disabled", "status_usb_disabled", "status_caveat"):
                checks[key] = False
        svc_out = shell.text("systemctl is-active mzansi-recd; pgrep -x mzansi-recd | head -1; p=$(pgrep -x mzansi-recd | head -1); cat /proc/$p/attr/current 2>/dev/null", timeout=30)
        details["service"] = svc_out.strip()
        checks["service_active"] = "active" in svc_out
        checks["service_apparmor"] = "mzansi-recd (enforce)" in svc_out
        snaps, scode, _ = shell.json("mzansi-recovery snapshots", timeout=30)
        hist0, hcode, _ = shell.json("mzansi-recovery history", timeout=30)
        checks["initial_snapshots_empty"] = isinstance(snaps, dict) and snaps.get("snapshots") == []
        checks["initial_history_empty"] = isinstance(hist0, dict) and hist0.get("history") == []
        log(f"status ok={checks['status_json']} restic={checks.get('status_backup_restic')} nonbtrfs={checks.get('status_non_btrfs_refusal')} active={checks['service_active']} apparmor={checks['service_apparmor']}")

        # Non-root mutations denied without side effects.
        shell.text("printf '%s\\n' 'mzansi-m5-passphrase-9f3a' > /home/mzansi/.m5-pass; chmod 600 /home/mzansi/.m5-pass", timeout=20)
        denied = {}
        for name, command in {
            "snapshot": "mzansi-recovery snapshot-create --reason unauthorized",
            "diagnostics": "mzansi-recovery diagnostics",
            "backup": "mzansi-recovery backup --repo /home/mzansi/unauth-repo --password-file /home/mzansi/.m5-pass /home/mzansi/Documents",
            "repair_boot": "mzansi-recovery repair-boot",
            "recovery_usb": "mzansi-recovery recovery-usb /dev/null",
        }.items():
            dcode, dout = shell.run(command, timeout=30)
            denied[name] = {"exit": dcode, "output": dout.strip()[-300:]}
        details["denied"] = denied
        checks["denied_all"] = all(entry["exit"] == 1 and ("AccessDenied" in entry["output"] or "polkit" in entry["output"]) for entry in denied.values())
        hist1, _, _ = shell.json("mzansi-recovery history", timeout=30)
        checks["denied_no_history"] = isinstance(hist1, dict) and hist1.get("history") == []
        checks["denied_no_repo"] = shell.run("test -e /home/mzansi/unauth-repo")[0] == 1
        log(f"denied all={checks['denied_all']} no_history={checks['denied_no_history']}")

        # Authorized diagnostics bundle.
        diag, dcode, draw = shell.json("sudo -n mzansi-recovery diagnostics", timeout=120)
        details["diagnostics"] = diag
        checks["diagnostics_created"] = dcode == 0 and isinstance(diag, dict) and isinstance(diag.get("path"), str) and diag.get("size_bytes", 0) > 0
        diag_path = diag.get("path", "") if isinstance(diag, dict) else ""
        if diag_path:
            bundle_out = shell.text(
                f"sudo -n stat -c '%a %U' '{diag_path}'; sudo -n tar -tzf '{diag_path}' | sort | tr '\\n' ' '; echo; "
                f"if sudo -n tar -xzOf '{diag_path}' | grep -qE '^root:[^:]*:0:0:'; then echo SHADOW_FOUND; else echo SHADOW_GREP_DONE; fi; "
                f"echo DIR_MODE=$(sudo -n stat -c '%a' /var/lib/mzansi/recd/diagnostics)",
                timeout=45,
            )
            details["diagnostics_bundle"] = bundle_out.strip()[-1200:]
            checks["diagnostics_private"] = "600 root" in bundle_out and "DIR_MODE=755" in bundle_out or ("600 root" in bundle_out and "DIR_MODE=700" in bundle_out)
            checks["diagnostics_members"] = all(name in bundle_out for name in ("./os-release.txt", "./health.txt", "./hardware-inventory.txt", "./security-status.txt", "./updates.txt", "./journal-boot.txt"))
            checks["diagnostics_no_shadow_file"] = "shadow" not in bundle_out.lower()
        else:
            checks["diagnostics_private"] = checks["diagnostics_members"] = checks["diagnostics_no_shadow_file"] = False
        log(f"diagnostics created={checks['diagnostics_created']} private={checks.get('diagnostics_private')} members={checks.get('diagnostics_members')}")

        # Authorized snapshot on a non-Btrfs live root fails honestly.
        snapcode, snapout = shell.run("sudo -n mzansi-recovery snapshot-create --reason live-root-test", timeout=45)
        details["snapshot_refusal"] = snapout.strip()[-500:]
        checks["snapshot_nonbtrfs_refused"] = snapcode == 1 and ("Btrfs" in snapout or "btrfs" in snapout) and "No snapshot was created" in snapout
        snaps2, _, _ = shell.json("mzansi-recovery snapshots", timeout=30)
        checks["snapshot_refusal_no_entry"] = isinstance(snaps2, dict) and snaps2.get("snapshots") == []
        log(f"non-btrfs snapshot refused={checks['snapshot_nonbtrfs_refused']}")

        # M6 hooks remain disabled even when authorized.
        rbcode, rbout = shell.run("sudo -n mzansi-recovery repair-boot", timeout=30)
        usbcode, usbout = shell.run("sudo -n mzansi-recovery recovery-usb /dev/null", timeout=30)
        details["m6_hooks"] = {"repair_boot": rbout.strip()[-400:], "recovery_usb": usbout.strip()[-400:]}
        checks["m6_hooks_disabled"] = rbcode == 1 and "M6" in rbout and usbcode == 1 and "M6" in usbout
        bootst, _, _ = shell.json("mzansi-recovery boot-status", timeout=30)
        usbst, _, _ = shell.json("mzansi-recovery usb-status", timeout=30)
        checks["m6_status_json"] = isinstance(bootst, dict) and bootst.get("boot_repair", {}).get("available") is False and isinstance(usbst, dict) and usbst.get("recovery_usb", {}).get("available") is False

        # Encrypted restic backup/restore round trip for test data.
        secret = "mzansi-m5-passphrase-9f3a"
        source_content = "Mzansi M5 backup round trip content\n"
        setup_out = shell.text(
            "mkdir -p /home/mzansi/Documents /home/mzansi/restore-wrong; "
            f"printf '{source_content}' > /home/mzansi/Documents/m5-restore-test.txt; "
            f"printf '%s\\n' '{secret}' > /home/mzansi/.m5-pass; chmod 600 /home/mzansi/.m5-pass; "
            "printf 'wrong-passphrase\\n' > /home/mzansi/.m5-pass-wrong; chmod 600 /home/mzansi/.m5-pass-wrong; echo SETUP_OK",
            timeout=30,
        )
        checks["backup_setup"] = "SETUP_OK" in setup_out
        backup, bcode, braw = shell.json(
            "sudo -n mzansi-recovery backup --repo /home/mzansi/m5-backup-repo --password-file /home/mzansi/.m5-pass /home/mzansi/Documents",
            timeout=180,
        )
        details["backup"] = backup
        checks["backup_created"] = bcode == 0 and isinstance(backup, dict) and bool(backup.get("snapshot_id")) and backup.get("repository") == "/home/mzansi/m5-backup-repo"
        checks["backup_repo_initialised"] = shell.run("test -f /home/mzansi/m5-backup-repo/config")[0] == 0
        restore, rcode, rraw = shell.json(
            "sudo -n mzansi-recovery restore --repo /home/mzansi/m5-backup-repo --target /home/mzansi/m5-restore --password-file /home/mzansi/.m5-pass",
            timeout=180,
        )
        details["restore"] = restore
        checks["restore_succeeded"] = rcode == 0 and isinstance(restore, dict) and restore.get("target") == "/home/mzansi/m5-restore"
        restored_out = shell.text("find /home/mzansi/m5-restore -name m5-restore-test.txt -type f | head -1 | xargs -r cat", timeout=30)
        checks["restore_content_matches"] = source_content.strip() in restored_out
        wcode, wraw = shell.run(
            "sudo -n mzansi-recovery restore --repo /home/mzansi/m5-backup-repo --target /home/mzansi/restore-wrong --password-file /home/mzansi/.m5-pass-wrong",
            timeout=90,
        )
        details["wrong_passphrase"] = {"exit": wcode, "output": wraw.strip()[-500:]}
        checks["wrong_passphrase_fails"] = wcode == 1 and "wrong password" in wraw.lower() and "restored" not in wraw.lower()
        checks["passphrase_not_in_error"] = secret not in wraw and "wrong-passphrase" not in wraw
        # Restored hierarchy is under target; repo is encrypted (config exists, data files).
        repo_list = shell.text("ls /home/mzansi/m5-backup-repo | tr '\\n' ' '; grep -c . /home/mzansi/.m5-pass", timeout=20)
        details["repo_list"] = repo_list.strip()
        checks["repo_encrypted_layout"] = "config" in repo_list and "data" in repo_list
        log(f"backup={checks['backup_created']} restore={checks['restore_succeeded']} content={checks['restore_content_matches']} wrongpass={checks['wrong_passphrase_fails']}")

        # History includes outcomes and never contains passphrases.
        history, _, hraw = shell.json("mzansi-recovery history", timeout=30)
        details["history"] = history
        if isinstance(history, dict):
            entries = history.get("history", [])
            checks["history_records"] = any(entry.get("action") == "diagnostics" and entry.get("success") for entry in entries) and any(entry.get("action") == "backup" and entry.get("success") for entry in entries) and any(entry.get("action") == "restore" and entry.get("success") for entry in entries) and any(entry.get("action") == "snapshot.create" and not entry.get("success") for entry in entries) and any(entry.get("action") == "boot.repair" and not entry.get("success") for entry in entries)
            checks["history_no_passphrase"] = secret not in json.dumps(history) and "wrong-passphrase" not in json.dumps(history)
        else:
            checks["history_records"] = checks["history_no_passphrase"] = False
        checks["reply_no_passphrase"] = secret not in braw and secret not in rraw
        log(f"history records={checks['history_records']} no_secret={checks['history_no_passphrase']}")

        # Recovery Manager GUI loads the real service offscreen.
        gui_out = shell.text(
            "rm -f /tmp/m5-recovery.png; sudo -u mzansi env XDG_RUNTIME_DIR=/run/user/1000 "
            "QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QML_DISABLE_DISK_CACHE=1 "
            "mzansi-recovery-manager --screenshot /tmp/m5-recovery.png > /tmp/m5-recovery-gui.log 2>&1; echo GUI_EXIT=$?; "
            "stat -c '%s' /tmp/m5-recovery.png 2>/dev/null; grep -c -iE 'qml.*error|ReferenceError|TypeError' /tmp/m5-recovery-gui.log 2>/dev/null || true; cat /tmp/m5-recovery-gui.log | head -5",
            timeout=60,
        )
        details["gui"] = gui_out.strip()[-800:]
        checks["gui_loaded"] = "GUI_EXIT=0" in gui_out and bool(re.search(r"GUI_EXIT=0\n(\d+)", gui_out)) and int(re.search(r"GUI_EXIT=0\n(\d+)", gui_out).group(1)) > 20000
        checks["gui_no_qml_errors"] = "qml" not in gui_out.lower() and "ReferenceError" not in gui_out and "TypeError" not in gui_out
        log(f"gui loaded={checks['gui_loaded']} clean={checks['gui_no_qml_errors']}")

        # Journal start-up line and no AppArmor denials for mzansi-recd.
        shell.text("journalctl -k -b --no-pager 2>/dev/null | grep -i 'apparmor.*DENIED.*mzansi-recd' | tail -3 > /home/mzansi/m5-denials.txt || true", timeout=30)
        log_out = shell.text("journalctl -u mzansi-recd -b --no-pager 2>/dev/null | grep -c 'recovery service ready'; journalctl -k -b --no-pager 2>/dev/null | grep -i 'apparmor.*DENIED.*mzansi-recd' | wc -l; echo DENIALS; cat /home/mzansi/m5-denials.txt", timeout=30)
        details["journal"] = log_out.strip()[-1200:]
        checks["journal_ready_line"] = bool(re.match(r"\s*[1-9]\d*", log_out))
        lines = [line.strip() for line in log_out.splitlines() if line.strip().isdigit()]
        checks["no_apparmor_denials"] = bool(lines) and lines[-1] == "0"

        failed = sorted(name for name, ok in checks.items() if not ok)
        result["failed_checks"] = failed
        if failed:
            result["reason"] = "failed checks: " + ", ".join(failed)
        elif not (checks["packages_installed"] and checks["status_json"]):
            result["reason"] = "preconditions not met"
        else:
            result["status"] = "PASS"
            result["reason"] = "all M5.1 recovery service and Recovery Manager checks passed"
    except Exception as error:  # noqa: BLE001
        result["reason"] = result["reason"] or f"exception: {error}"
    finally:
        result["duration_seconds"] = round(time.monotonic() - started, 2)
        if console is not None:
            try:
                console.pump(0.2)
            except Exception:  # noqa: BLE001
                pass
        try:
            process.terminate()
            process.wait(timeout=15)
        except Exception:  # noqa: BLE001
            try:
                process.kill()
            except Exception:  # noqa: BLE001
                pass
        qemu_out.close()
        (out_dir / "result.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
        log(f"M5.1 recovery test {result['status']}: {result['reason']} ({result['duration_seconds']}s)")
        print(json.dumps({"status": result["status"], "reason": result["reason"], "failed_checks": result.get("failed_checks", [])}))
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())

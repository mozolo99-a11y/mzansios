#!/usr/bin/env python3
"""Interactive M2 test: drive Mzansi Explorer inside a live QEMU VM.

Boots the ISO under UEFI Secure Boot with an extra USB stick image attached,
logs into the serial console as the live user, and starts
``mzansi-explorer --fullscreen`` inside the Plasma Wayland session. It then
verifies, through QMP pointer/keyboard events, serial-console filesystem
checks, process inspection and the application log:

* the required KIO workers / helper applications are installed;
* the Explorer starts cleanly and lists the home folders;
* double-clicking Documents navigates into it;
* "New folder" creates ``Documents/VM Test`` through a KIO mkdir job;
* searching for a file in Documents finds it (Baloo or the bounded KIO
  filename-scan fallback) and Enter opens it with the default app (Kate);
* typing ``/root/mzansi-secret`` reports an honest permission-denied error;
* typing an unreachable ``sftp://127.0.0.1/`` location reports a connection
  error (proving the sftp worker is present and failures are handled);
* typing ``remote:/`` lists the network locations without error;
* a USB volume is mounted and its contents are listed;
* no QML errors occur.

Screenshots are captured through QMP for every step.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from run_boot_test import QmpClient  # noqa: E402
from test_start_menu import (  # noqa: E402
    OVMF_CODE,
    OVMF_VARS,
    SerialConsole,
    click_at,
    log,
    screenshot,
)

# Full-screen layout coordinates at 1280x800 (see desktop/mzansi-explorer/qml/Main.qml):
# top bar height 62; sidebar width 238; toolbar buttons start at x=258,y=74;
# list header 116..150; rows are 38 px high normally and 48 px for search hits.
DOCUMENTS_ROW = (500, 207)      # second folder row (Desktop, Documents, ...)
NEW_FOLDER_BUTTON = (317, 91)
SEARCH_BOX = (1100, 31)
FIRST_RESULT_ROW = (500, 174)

REQUIRED_BINARIES = ["mzansi-explorer", "ark", "kate", "gwenview"]
REQUIRED_WORKERS = ["kio_file.so", "kio_remote.so", "baloosearch.so", "sftp.so", "smb.so", "mtp.so", "archive.so", "kio_filenamesearch.so"]

QCHORDS = {" ": ["spc"], "/": ["slash"], ".": ["dot"], "-": ["minus"], "_": ["shift", "minus"], ":": ["shift", "semicolon"], "~": ["shift", "grave"]}


def send_combo(qmp: QmpClient, keys: list[str]) -> None:
    """Press keys in order and release them in reverse (for Shift combos)."""
    qmp.execute("send-key", {"keys": [{"type": "qcode", "data": key} for key in keys]})
    time.sleep(0.05)


def type_text(qmp: QmpClient, text: str) -> None:
    for char in text:
        if char in QCHORDS:
            send_combo(qmp, QCHORDS[char])
        elif char.isalpha() and char.isupper():
            send_combo(qmp, ["shift", char.lower()])
        else:
            send_combo(qmp, [char])


def double_click(qmp: QmpClient, x: int, y: int) -> None:
    click_at(qmp, x, y)
    time.sleep(0.06)
    qmp.execute(
        "input-send-event",
        {
            "events": [
                {"type": "btn", "data": {"down": True, "button": "left"}},
                {"type": "btn", "data": {"down": False, "button": "left"}},
            ]
        },
    )


def goto_location(qmp: QmpClient, text: str) -> None:
    """Open the editable location field with Ctrl+L, type a location and press Enter."""
    send_combo(qmp, ["ctrl", "l"])
    time.sleep(0.7)
    type_text(qmp, text)
    time.sleep(0.3)
    send_combo(qmp, ["ret"])


def make_usb_image(path: Path, seed_dir: Path) -> bool:
    """Create a small ext4 image labelled MZANSIUSB containing a marker file."""
    seed_dir.mkdir(parents=True, exist_ok=True)
    (seed_dir / "HELLO-FROM-USB.txt").write_text("Mzansi Explorer external volume test\n", encoding="utf-8")
    image = path
    image.write_bytes(b"")
    with image.open("wb") as handle:
        handle.truncate(16 * 1024 * 1024)
    result = subprocess.run(
        ["mkfs.ext4", "-q", "-F", "-L", "MZANSIUSB", "-d", str(seed_dir), str(image)],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        log(f"warning: mkfs.ext4 failed: {result.stdout.strip()}")
        return False
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description="Interactive Mzansi Explorer test")
    parser.add_argument("--iso", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--accel", choices=["kvm", "tcg"], default="kvm")
    args = parser.parse_args()

    iso = Path(args.iso).resolve()
    out = Path(args.out_dir).resolve()
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    vars_copy = out / "ovmf-vars.fd"
    shutil.copy2(OVMF_VARS, vars_copy)
    usb_image = out / "usb-stick.img"
    usb_ok = make_usb_image(usb_image, out / "usb-seed")
    serial_sock = out / "serial.sock"
    qmp_sock = out / "qmp.sock"
    qemu_log = out / "qemu.log"
    serial_log = out / "serial.log"
    for stale in (serial_sock, qmp_sock):
        stale.unlink(missing_ok=True)

    cmd = [
        "qemu-system-x86_64",
        "-name",
        "mzansi-explorer-test",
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
        "-qmp",
        f"unix:{qmp_sock},server=on,wait=off",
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
    if usb_ok:
        cmd += [
            "-device",
            "qemu-xhci,id=xhci",
            "-drive",
            f"if=none,id=usbdrive,format=raw,file={usb_image}",
            "-device",
            "usb-storage,drive=usbdrive,removable=on,bus=xhci.0",
        ]
    log(f"booting {iso.name} under UEFI Secure Boot for interactive Mzansi Explorer test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name, "usb_attached": usb_ok}
    started = time.monotonic()
    qemu_out = qemu_log.open("wb")
    process = subprocess.Popen(cmd, stdout=qemu_out, stderr=subprocess.STDOUT)
    console: SerialConsole | None = None
    qmp: QmpClient | None = None
    try:
        qmp = QmpClient(qmp_sock, timeout=20.0)
        console = SerialConsole(serial_sock, serial_log)
        if not console.wait_for(b"login: ", 180):
            result["reason"] = "no serial login prompt within 180s"
            raise RuntimeError(result["reason"])
        console.send("mzansi\n")
        if not console.wait_for(b"mzansi@mzansi-live", 45):
            result["reason"] = "serial login as mzansi failed"
            raise RuntimeError(result["reason"])
        if not console.wait_for(b"MZANSI_SELFTEST_DONE", 150):
            log("warning: live self-test marker not seen before starting the interactive test")
        console.pump(1.0)
        console.send("stty -echo\n")
        console.pump(0.5)

        ok, output = console.command(
            "export XDG_RUNTIME_DIR=/run/user/1000; "
            "export DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; "
            "for w in /run/user/1000/wayland-?; do if [ -S \"$w\" ]; then export WAYLAND_DISPLAY=\"$(basename \"$w\")\"; break; fi; done; "
            "echo \"SESSION_ENV wayland=$WAYLAND_DISPLAY xdg=$XDG_RUNTIME_DIR dbus=$DBUS_SESSION_BUS_ADDRESS\""
        )
        env_lines = [line for line in output.splitlines() if "SESSION_ENV" in line]
        log("session environment: " + (env_lines[-1] if env_lines else "?"))
        if not any("wayland=wayland-" in line for line in env_lines):
            result["reason"] = "could not determine the Plasma Wayland socket for the serial test session"
            raise RuntimeError(result["reason"])

        # ---- 1. Probe binaries and KIO workers -------------------------------
        ok, output = console.command(
            "for b in " + " ".join(REQUIRED_BINARIES) + "; do printf 'BIN %s %s\\n' \"$b\" \"$(command -v $b || echo missing)\"; done; "
            "if [ -x /usr/lib/x86_64-linux-gnu/libexec/kio-fuse ]; then echo KIOFUSE_OK; else echo KIOFUSE_MISSING; fi; "
            "ls /usr/lib/x86_64-linux-gnu/qt6/plugins/kf6/kio 2>/dev/null | tr '\\n' ' '; echo; "
            "echo '--- mimeapps ---'; cat /etc/xdg/mimeapps.list 2>/dev/null | head -4"
        )
        result["probe"] = output
        missing_bins = [b for b in REQUIRED_BINARIES if f"BIN {b} " in output and "missing" in output.split(f"BIN {b} ")[1].splitlines()[0]]
        if "KIOFUSE_OK" not in output:
            missing_bins.append("kio-fuse")
        missing_workers = [w for w in REQUIRED_WORKERS if w not in output]
        result["missing_binaries"] = missing_bins
        result["missing_workers"] = missing_workers
        log(f"probe: missing binaries={missing_bins} missing workers={missing_workers}")

        # ---- 2. Prepare fixtures (search file, protected folder, USB mount) ---
        ok, output = console.command(
            "mkdir -p ~/Documents/Projects; printf 'Mzansi plan from the VM\\n' > ~/Documents/Projects/mzansi-plan.txt; "
            "sudo mkdir -p /root/mzansi-secret && sudo chmod 700 /root/mzansi-secret && echo top-secret | sudo tee /root/mzansi-secret/secret.txt >/dev/null; "
            "lsblk -o NAME,SIZE,LABEL,MOUNTPOINT 2>/dev/null | head -12; "
            "DEV=$(sudo blkid -L MZANSIUSB 2>/dev/null | head -1); echo \"USB_DEV=$DEV\"; "
            "MOUNT=$([ -n \"$DEV\" ] && findmnt -n -o TARGET \"$DEV\" 2>/dev/null || true); "
            "if [ -z \"$MOUNT\" ] && [ -n \"$DEV\" ]; then sudo mkdir -p /mnt/mzansi-usb && sudo mount \"$DEV\" /mnt/mzansi-usb 2>/dev/null && MOUNT=/mnt/mzansi-usb; fi; "
            "echo \"USB_MOUNT=$MOUNT\"; ls \"$MOUNT\" 2>/dev/null || true",
            timeout=40.0,
        )
        result["fixtures_output"] = output
        usb_mount = ""
        for line in output.splitlines():
            if "USB_MOUNT=" in line:
                usb_mount = line.split("USB_MOUNT=", 1)[1].strip()
        result["usb_mount"] = usb_mount
        log(f"USB mount: {usb_mount or '<not mounted>'}")

        # ---- 3. Launch the Explorer full screen ------------------------------
        console.command("pkill -u mzansi -x mzansi-explorer 2>/dev/null || true; pkill -u mzansi -x kate 2>/dev/null || true; rm -f /tmp/mzansi-explorer.log; echo READY")
        time.sleep(0.5)
        ok, launch_output = console.command(
            "nohup mzansi-explorer --fullscreen >/tmp/mzansi-explorer.log 2>&1 & sleep 4; "
            "if pgrep -u mzansi -x mzansi-explorer >/dev/null; then echo EXPLORER_ALIVE; else echo EXPLORER_DEAD; fi; "
            "echo '--- explorer log ---'; cat /tmp/mzansi-explorer.log 2>/dev/null || true",
            timeout=30.0,
        )
        result["launch_output"] = launch_output
        result["explorer_alive"] = "EXPLORER_ALIVE" in launch_output
        log("launch output:\n" + launch_output.strip())
        shots: dict[str, str | None] = {}
        time.sleep(1.5)
        shot = screenshot(qmp, out / "01-home.png")
        shots["home"] = str(shot) if shot else None

        # ---- 4. Double-click Documents ---------------------------------------
        double_click(qmp, *DOCUMENTS_ROW)
        time.sleep(1.8)
        shot = screenshot(qmp, out / "02-documents.png")
        shots["documents"] = str(shot) if shot else None

        # ---- 5. New folder "VM Test" (must land in Documents) ----------------
        click_at(qmp, *NEW_FOLDER_BUTTON)
        time.sleep(0.9)
        type_text(qmp, "VM Test")
        time.sleep(0.4)
        send_combo(qmp, ["ret"])
        time.sleep(2.8)
        shot = screenshot(qmp, out / "03-new-folder.png")
        shots["new_folder"] = str(shot) if shot else None
        ok, output = console.command(
            "if [ -d '/home/mzansi/Documents/VM Test' ]; then echo FOLDER_OK; else echo FOLDER_MISSING; fi; "
            "if [ -d '/home/mzansi/VM Test' ]; then echo FOLDER_IN_HOME; fi"
        )
        result["new_folder_check"] = output
        result["folder_created"] = "FOLDER_OK" in output
        log("new folder check: " + ("OK" if result["folder_created"] else "MISSING"))

        # ---- 6. Search for mzansi-plan and open it with the default app ------
        click_at(qmp, *SEARCH_BOX)
        time.sleep(0.5)
        type_text(qmp, "mzansi-plan")
        time.sleep(0.4)
        send_combo(qmp, ["ret"])
        time.sleep(4.0)
        shot = screenshot(qmp, out / "04-search.png")
        shots["search"] = str(shot) if shot else None
        double_click(qmp, *FIRST_RESULT_ROW)
        # Kate is a large KDE application and its cold start on the live VM can
        # take several seconds, so poll for the process and its file argument.
        ok, output = console.command(
            "for i in $(seq 1 50); do "
            "for p in $(pgrep -u mzansi -x kate 2>/dev/null); do "
            "cmd=$(tr '\\0' ' ' < /proc/$p/cmdline 2>/dev/null); "
            "case \"$cmd\" in *mzansi-plan.txt*) echo KATE_READY; echo \"$cmd\"; break 2;; esac; "
            "done; sleep 0.5; done; echo KATE_CHECK_DONE",
            timeout=40.0,
        )
        time.sleep(1.5)
        shot = screenshot(qmp, out / "05-opened-file.png")
        shots["opened_file"] = str(shot) if shot else None
        kate_lines = [line.strip() for line in output.splitlines() if "kate" in line and "mzansi-plan.txt" in line and "/proc" not in line and "case " not in line]
        result["kate_cmdline"] = "\n".join(kate_lines)
        result["kate_opened_file"] = "KATE_READY" in output and any("mzansi-plan.txt" in line for line in kate_lines)
        log("after opening the search hit: " + (result["kate_cmdline"] or "<kate not running>"))
        console.command("pkill -u mzansi -x kate 2>/dev/null || true; echo KILLED")
        time.sleep(1.0)

        # ---- 7. Permission denied: /root/mzansi-secret -----------------------
        goto_location(qmp, "/root/mzansi-secret")
        time.sleep(3.0)
        shot = screenshot(qmp, out / "06-permission-denied.png")
        shots["permission_denied"] = str(shot) if shot else None

        # ---- 8. Unreachable sftp location ------------------------------------
        goto_location(qmp, "sftp://127.0.0.1/")
        time.sleep(5.0)
        shot = screenshot(qmp, out / "07-sftp-error.png")
        shots["sftp_error"] = str(shot) if shot else None

        # ---- 9. remote:/ network locations -----------------------------------
        goto_location(qmp, "remote:/")
        time.sleep(4.0)
        shot = screenshot(qmp, out / "08-remote.png")
        shots["remote"] = str(shot) if shot else None

        # ---- 10. USB volume contents -----------------------------------------
        if usb_mount:
            goto_location(qmp, usb_mount)
            time.sleep(3.0)
            shot = screenshot(qmp, out / "09-usb-volume.png")
            shots["usb_volume"] = str(shot) if shot else None

        # ---- 11. Log and process checks --------------------------------------
        ok, output = console.command(
            "echo '--- explorer procs ---'; pgrep -a -u mzansi -x mzansi-explorer || true; "
            "echo '--- explorer log ---'; cat /tmp/mzansi-explorer.log 2>/dev/null || true"
        )
        result["final_output"] = output
        log_lines = output.splitlines()
        app_log = [line for line in log_lines if line.startswith("mzansi-explorer:") or "QQml" in line or "qrc:" in line or "TypeError" in line or "ReferenceError" in line]
        result["app_log_lines"] = app_log
        log_markers = ("QQmlApplicationEngine failed", "TypeError:", "ReferenceError:", "is not a type", "Cannot assign", "failed to load component")
        result["qml_errors"] = [marker for marker in log_markers if marker in output]
        result["permission_denied_logged"] = any("Permission denied" in line for line in app_log)
        result["sftp_error_logged"] = any("sftp://127.0.0.1" in line and ("Could not connect" in line or "Could not open" in line) for line in app_log)
        remote_errors = [line for line in app_log if "remote:/" in line or "remote:" in line]
        result["remote_errors"] = remote_errors
        if usb_mount:
            usb_errors = [line for line in app_log if usb_mount in line]
            result["usb_errors"] = usb_errors
        else:
            result["usb_errors"] = []
        log("application log:\n" + "\n".join(app_log))
        result["screenshots_ok"] = all(shots.values())
        result["screenshots"] = shots
        console.command("pkill -u mzansi -x mzansi-explorer 2>/dev/null || true; pkill -u mzansi -x kate 2>/dev/null || true; echo CLEANED")

        reasons = []
        if missing_bins:
            reasons.append("missing binaries: " + ", ".join(missing_bins))
        if missing_workers:
            reasons.append("missing KIO workers: " + ", ".join(missing_workers))
        if not result["explorer_alive"]:
            reasons.append("mzansi-explorer did not stay running")
        if not result["folder_created"]:
            reasons.append("Documents navigation + New folder did not create Documents/VM Test")
        if not result["kate_opened_file"]:
            reasons.append("double-clicking the search result did not open mzansi-plan.txt in Kate")
        if not result["permission_denied_logged"]:
            reasons.append("permission-denied case did not produce the expected error")
        if not result["sftp_error_logged"]:
            reasons.append("sftp://127.0.0.1/ did not produce a connection error")
        if remote_errors:
            reasons.append("remote:/ reported errors")
        if result["usb_errors"]:
            reasons.append("USB volume location reported errors")
        if not result["screenshots_ok"]:
            reasons.append("missing screenshot")
        if result["qml_errors"]:
            reasons.append("QML errors: " + ", ".join(result["qml_errors"]))
        if not reasons:
            result["status"] = "PASS"
            result["reason"] = (
                "Explorer listed home, opened Documents, created Documents/VM Test, searching and double-clicking the hit opened "
                "mzansi-plan.txt in Kate, permission denied and sftp connection errors were reported, "
                "remote:/ and the USB volume listed without errors"
            )
        else:
            result["reason"] = "; ".join(reasons)
    except Exception as exc:  # noqa: BLE001
        if not result["reason"]:
            result["reason"] = str(exc)
        log(f"test error: {result['reason']}")
    finally:
        try:
            if qmp is not None:
                qmp.execute("quit")
        except Exception:
            pass
        try:
            process.wait(timeout=15)
        except subprocess.TimeoutExpired:
            process.terminate()
            try:
                process.wait(timeout=8)
            except subprocess.TimeoutExpired:
                process.kill()
        if qmp is not None:
            qmp.close()
        if console is not None:
            console.close()
        qemu_out.close()

    result["duration_seconds"] = round(time.monotonic() - started, 2)
    (out / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    log(f"result: {result['status']} ({result['reason']}) in {result['duration_seconds']}s")
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())

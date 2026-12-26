#!/usr/bin/env python3
"""Interactive M2 test: drive the Mzansi Settings hub inside a live QEMU VM.

Boots the ISO under UEFI Secure Boot, logs into the serial console as the live
user, and starts ``mzansi-settings --fullscreen`` inside the Plasma Wayland
session (full screen gives deterministic click coordinates). It then verifies:

* the KCM backends required by the M2 settings coverage matrix are installed;
* the hub stays running with no QML errors;
* clicking the first module card on the Display page launches the real KDE
  module host with ``kcm_kscreen``;
* clicking the search box, typing ``wifi`` and pressing Enter opens the
  Network & Internet page, and clicking its first card launches
  ``kcm_networkmanagement``;
* a deep link (``mzansi-settings --page about --fullscreen``) opens cleanly.

Screenshots are captured through QMP for every step.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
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
    send_keys,
)

REQUIRED_KCMS = [
    "kcm_kscreen",
    "kcm_pulseaudio",
    "kcm_networkmanagement",
    "kcm_bluetooth",
    "kcm_keyboard",
    "kcm_mouse",
    "kcm_touchpad",
    "kcm_printer_manager",
    "kcm_users",
    "kcm_access",
    "kcm_powerdevilprofilesconfig",
    "kcm_screenlocker",
    "kcm_recentFiles",
    "kcm_baloofile",
]

# Full-screen layout coordinates at 1280x800:
# - search box: top bar (height 66), right-aligned before the user chip;
# - first module card on a page: content column x=308, cards start near y=345
#   and are 124 px tall, so (430, 400) is comfortably inside the first card.
SEARCH_BOX = (800, 33)
FIRST_CARD = (430, 400)

SETTINGS_CMDLINE = (
    "for p in $(pgrep -u mzansi -x systemsettings 2>/dev/null); do "
    "tr '\\0' ' ' < /proc/$p/cmdline; echo; done"
)


def systemsettings_cmdlines(console: SerialConsole) -> str:
    ok, output = console.command(SETTINGS_CMDLINE)
    return "\n".join(line for line in output.splitlines() if "systemsettings" in line)


def launch_settings(console: SerialConsole, extra_args: str) -> tuple[bool, str]:
    console.command(
        "pkill -u mzansi -x mzansi-settings 2>/dev/null || true; "
        "pkill -u mzansi -x systemsettings 2>/dev/null || true; "
        "rm -f /tmp/mzansi-settings.log; echo READY"
    )
    time.sleep(0.6)
    ok, output = console.command(
        f"nohup mzansi-settings {extra_args} >/tmp/mzansi-settings.log 2>&1 & sleep 4; "
        "if pgrep -u mzansi -x mzansi-settings >/dev/null; then echo MZSETTINGS_ALIVE; else echo MZSETTINGS_DEAD; fi; "
        "echo '--- mzansi-settings log ---'; cat /tmp/mzansi-settings.log 2>/dev/null || true",
        timeout=30.0,
    )
    return "MZSETTINGS_ALIVE" in output, output


def main() -> int:
    parser = argparse.ArgumentParser(description="Interactive Mzansi Settings hub test")
    parser.add_argument("--iso", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--accel", choices=["kvm", "tcg"], default="kvm")
    parser.add_argument("--timeout", type=int, default=360)
    args = parser.parse_args()

    iso = Path(args.iso).resolve()
    out = Path(args.out_dir).resolve()
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    vars_copy = out / "ovmf-vars.fd"
    shutil.copy2(OVMF_VARS, vars_copy)
    serial_sock = out / "serial.sock"
    qmp_sock = out / "qmp.sock"
    qemu_log = out / "qemu.log"
    serial_log = out / "serial.log"
    for stale in (serial_sock, qmp_sock):
        stale.unlink(missing_ok=True)

    cmd = [
        "qemu-system-x86_64",
        "-name",
        "mzansi-settings-hub-test",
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
    log(f"booting {iso.name} under UEFI Secure Boot for interactive Mzansi Settings test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name}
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

        # ---- 1. Required KCM backends are installed -------------------------
        ok, output = console.command(
            "for f in " + " ".join(REQUIRED_KCMS) + "; do "
            "if [ -r /usr/share/applications/$f.desktop ]; then echo \"KCM_OK $f\"; else echo \"KCM_MISSING $f\"; fi; done; "
            "echo \"WHICH_SETTINGS=$(command -v mzansi-settings || echo missing)\"; "
            "echo \"WHICH_SYSTEMSETTINGS=$(command -v systemsettings || echo missing)\""
        )
        result["kcm_probe"] = output
        missing = [name for name in REQUIRED_KCMS if f"KCM_OK {name}" not in output]
        result["missing_kcms"] = missing
        log("KCM probe: " + ("all present" if not missing else f"missing {missing}"))

        # ---- 2. Open the hub full screen on the default Display page --------
        alive, launch_output = launch_settings(console, "--fullscreen")
        result["first_launch_output"] = launch_output
        result["settings_alive"] = alive
        log("first launch output:\n" + launch_output.strip())
        shots: dict[str, str | None] = {}
        time.sleep(1.5)
        shot = screenshot(qmp, out / "01-settings-display.png")
        shots["settings_display"] = str(shot) if shot else None

        # ---- 3. Click the first Display module card -> kcm_kscreen ----------
        click_at(qmp, *FIRST_CARD)
        time.sleep(4.5)
        cmdline = systemsettings_cmdlines(console)
        result["display_kcm_cmdline"] = cmdline
        result["display_kcm_launched"] = "kcm_kscreen" in cmdline
        log("after clicking Display Configuration: " + (cmdline or "<systemsettings not running>"))
        shot = screenshot(qmp, out / "02-display-kcm-launched.png")
        shots["display_kcm_launched"] = str(shot) if shot else None
        console.command("pkill -u mzansi -x systemsettings 2>/dev/null || true; echo KILLED")
        time.sleep(1.2)

        # ---- 4. Search "wifi" + Enter -> Network page -> kcm_networkmanagement
        click_at(qmp, *SEARCH_BOX)
        time.sleep(0.6)
        send_keys(qmp, ["w", "i", "f", "i"])
        time.sleep(1.4)
        shot = screenshot(qmp, out / "03-search-wifi.png")
        shots["search_wifi"] = str(shot) if shot else None
        send_keys(qmp, ["ret"])
        time.sleep(1.6)
        shot = screenshot(qmp, out / "04-network-page.png")
        shots["network_page"] = str(shot) if shot else None
        click_at(qmp, *FIRST_CARD)
        time.sleep(4.5)
        cmdline = systemsettings_cmdlines(console)
        result["network_kcm_cmdline"] = cmdline
        result["network_kcm_launched"] = "kcm_networkmanagement" in cmdline
        log("after search + Enter + card click: " + (cmdline or "<systemsettings not running>"))
        shot = screenshot(qmp, out / "05-network-kcm-launched.png")
        shots["network_kcm_launched"] = str(shot) if shot else None
        console.command("pkill -u mzansi -x systemsettings 2>/dev/null || true; echo KILLED")
        time.sleep(1.2)

        # ---- 5. Deep link: --page about --------------------------------------
        alive_about, about_output = launch_settings(console, "--page about --fullscreen")
        result["about_launch_output"] = about_output
        result["about_alive"] = alive_about
        log("about launch output:\n" + about_output.strip())
        time.sleep(1.5)
        shot = screenshot(qmp, out / "06-about.png")
        shots["about"] = str(shot) if shot else None

        # ---- 6. Log and process checks ---------------------------------------
        ok, output = console.command(
            "echo '--- settings procs ---'; pgrep -a -u mzansi -x mzansi-settings || true; "
            "echo '--- settings log ---'; cat /tmp/mzansi-settings.log 2>/dev/null || true; "
            "echo '--- systemsettings procs ---'; pgrep -a -u mzansi -x systemsettings || true"
        )
        result["final_output"] = output
        result["screenshots_ok"] = all(shots.values())
        result["screenshots"] = shots
        combined_logs = launch_output + about_output + output
        log_markers = ("QQmlApplicationEngine failed", "TypeError:", "ReferenceError:", "is not a type", "Cannot assign", "failed to load component")
        result["qml_errors"] = [marker for marker in log_markers if marker in combined_logs]
        console.command("pkill -u mzansi -x mzansi-settings 2>/dev/null || true; pkill -u mzansi -x systemsettings 2>/dev/null || true; echo CLEANED")

        reasons = []
        if missing:
            reasons.append("missing KCM desktop files: " + ", ".join(missing))
        if not alive:
            reasons.append("mzansi-settings did not stay running")
        if "kcm_kscreen" not in result["display_kcm_cmdline"]:
            reasons.append("clicking Display Configuration did not launch kcm_kscreen")
        if "kcm_networkmanagement" not in result["network_kcm_cmdline"]:
            reasons.append("search + Enter + card click did not launch kcm_networkmanagement")
        if not alive_about:
            reasons.append("--page about deep link did not stay running")
        if not result["screenshots_ok"]:
            reasons.append("missing screenshot")
        if result["qml_errors"]:
            reasons.append("QML errors: " + ", ".join(result["qml_errors"]))
        if not reasons:
            result["status"] = "PASS"
            result["reason"] = "Settings hub opened, Display card launched kcm_kscreen, search+Enter+card launched kcm_networkmanagement, About deep link opened"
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

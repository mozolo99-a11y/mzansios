#!/usr/bin/env python3
"""Interactive M2 test: open Mzansi Start in a live QEMU VM and search/launch Dolphin.

Boots the ISO under UEFI Secure Boot, logs into the serial console as the live
user, launches mzansi-start inside the running Plasma Wayland session, captures
screenshots via QMP, then injects keystrokes to search for "dolphin" and press
Enter. The result verifies that the menu opens and launches the selected app.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from run_boot_test import QmpClient, ppm_to_png  # noqa: E402

OVMF_CODE = "/usr/share/OVMF/OVMF_CODE_4M.secboot.fd"
OVMF_VARS = "/usr/share/OVMF/OVMF_VARS_4M.ms.fd"


def log(message: str) -> None:
    print(f"[{dt.datetime.now().strftime('%H:%M:%S')}] {message}", flush=True)


class SerialConsole:
    def __init__(self, path: Path, log_path: Path) -> None:
        self.log_path = log_path
        deadline = time.monotonic() + 20.0
        self.sock: socket.socket | None = None
        while time.monotonic() < deadline:
            try:
                sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                sock.settimeout(0.3)
                sock.connect(str(path))
                self.sock = sock
                break
            except OSError:
                time.sleep(0.2)
        if self.sock is None:
            raise RuntimeError("could not connect to serial socket")
        self.file = log_path.open("wb")
        self.buffer = bytearray()
        self.marker_counter = 0

    def pump(self, seconds: float) -> None:
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            try:
                chunk = self.sock.recv(8192)
                if chunk:
                    self.buffer.extend(chunk)
                    self.file.write(chunk)
                    self.file.flush()
            except socket.timeout:
                pass
            except OSError:
                break

    def wait_for(self, needle: bytes, timeout: float) -> bool:
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            self.pump(0.4)
            if needle in bytes(self.buffer):
                return True
        return False

    def send(self, text: str) -> None:
        self.sock.sendall(text.encode("utf-8"))

    def command(self, command: str, timeout: float = 25.0) -> tuple[bool, str]:
        self.marker_counter += 1
        marker = f"__MZCMD_{self.marker_counter}__".encode()
        start_len = len(self.buffer)
        self.send(command + "\n")
        time.sleep(0.15)
        self.send(f"echo __MZCMD_{self.marker_counter}__\n")
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            self.pump(0.3)
            if marker in bytes(self.buffer[start_len:]) and bytes(self.buffer[start_len:]).count(marker) >= 1:
                # Make sure the marker is an actual output line. Bash shell
                # integration (OSC 3008) emits an ST terminator (ESC \) right
                # before the first output of a command, so accept that prefix
                # as a line boundary too.
                segment = bytes(self.buffer[start_len:])
                if (
                    b"\n" + marker in segment
                    or b"\x1b\\" + marker in segment
                    or b"\x07" + marker in segment
                    or segment.startswith(marker)
                ):
                    return True, segment.decode("utf-8", "replace")
        return False, bytes(self.buffer[start_len:]).decode("utf-8", "replace")

    def close(self) -> None:
        try:
            self.file.close()
        except Exception:
            pass
        try:
            self.sock.close()
        except Exception:
            pass


def screenshot(qmp: QmpClient, png: Path) -> Path | None:
    ppm = png.with_suffix(".ppm")
    try:
        qmp.execute("screendump", {"filename": str(ppm)})
        ppm_to_png(ppm, png)
        ppm.unlink(missing_ok=True)
        return png
    except Exception as exc:  # noqa: BLE001
        log(f"warning: screenshot failed: {exc}")
        return None


def send_keys(qmp: QmpClient, keys: list[str]) -> None:
    for key in keys:
        qmp.execute("send-key", {"keys": [{"type": "qcode", "data": key}]})
        time.sleep(0.08)


def click_at(qmp: QmpClient, x: int, y: int, width: int = 1280, height: int = 800) -> None:
    abs_x = int(round(x * 32767 / width))
    abs_y = int(round(y * 32767 / height))
    qmp.execute(
        "input-send-event",
        {
            "events": [
                {"type": "abs", "data": {"axis": "x", "value": abs_x}},
                {"type": "abs", "data": {"axis": "y", "value": abs_y}},
            ]
        },
    )
    time.sleep(0.15)
    qmp.execute(
        "input-send-event",
        {
            "events": [
                {"type": "btn", "data": {"down": True, "button": "left"}},
                {"type": "btn", "data": {"down": False, "button": "left"}},
            ]
        },
    )


def main() -> int:
    parser = argparse.ArgumentParser(description="Interactive Mzansi Start test")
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
        "mzansi-start-menu-test",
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
    log(f"booting {iso.name} under UEFI Secure Boot for interactive Mzansi Start test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name, "iso_sha256": None}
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
        # Wait for the live self-test/desktop settlement before touching the session.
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

        # Primary path: click the Mzansi Start button in the Plasma taskbar
        # (left edge, vertically centred in the 46-52 px bottom panel).
        console.command("pkill -u mzansi -x mzansi-start 2>/dev/null || true; rm -f /tmp/mzansi-start.log; echo READY")
        try:
            result["qmp_mice"] = qmp.execute("query-mice")
        except Exception as exc:  # noqa: BLE001
            result["qmp_mice_error"] = str(exc)
        ok, input_info = console.command("cat /proc/bus/input/devices | grep -iE -B1 -A7 'tablet|virtio|mouse' | head -60; ls /dev/input")
        result["input_devices"] = input_info
        click_at(qmp, 34, 776)
        # The first cold start of the Qt/QML menu can take several seconds on
        # the live VM (icon/font caches, KIO, baloo indexing), so poll instead
        # of checking after a fixed short delay.
        ok, output = console.command(
            "for i in $(seq 1 30); do if pgrep -u mzansi -x mzansi-start >/dev/null; then echo MZSTART_ALIVE; break; fi; sleep 0.5; done; "
            "if ! pgrep -u mzansi -x mzansi-start >/dev/null; then echo MZSTART_DEAD; fi; "
            "echo '--- mzansi-start log ---'; cat /tmp/mzansi-start.log 2>/dev/null || true",
            timeout=40.0,
        )
        result["serial_panel_click_output"] = output
        result["panel_click_launched"] = "MZSTART_ALIVE" in output
        result["start_running"] = result["panel_click_launched"]
        log("panel-click output:\n" + output.strip())

        if not result["panel_click_launched"]:
            shot_after_click = screenshot(qmp, out / "after-panel-click.png")
            result["screenshot_after_panel_click"] = str(shot_after_click) if shot_after_click else None
            ok, diag = console.command(
                "sudo -n journalctl -b --no-pager _UID=1000 --since '-45 seconds' | "
                "grep -iE 'mzansi|plasmoid|executable|qml|dataengine|error|fail|js:' | tail -40"
            )
            result["panel_click_journal"] = diag
            log("journal after panel click:\n" + diag.strip())
            log("panel Start button did not launch mzansi-start; starting it from the session shell for diagnostics")
            ok, fallback = console.command(
                "nohup mzansi-start >/tmp/mzansi-start.log 2>&1 & "
                "for i in $(seq 1 30); do if pgrep -u mzansi -x mzansi-start >/dev/null; then echo MZSTART_ALIVE; break; fi; sleep 0.5; done; "
                "if ! pgrep -u mzansi -x mzansi-start >/dev/null; then echo MZSTART_DEAD; fi; "
                "echo '--- mzansi-start log ---'; cat /tmp/mzansi-start.log 2>/dev/null || true",
                timeout=40.0,
            )
            result["serial_start_output"] = fallback
            result["start_running"] = "MZSTART_ALIVE" in fallback
            log("serial fallback output:\n" + fallback.strip())

        if not result["start_running"]:
            result["reason"] = "mzansi-start did not stay running in the Plasma Wayland session"
            raise RuntimeError(result["reason"])

        time.sleep(2.0)
        shot_menu = screenshot(qmp, out / "start-menu.png")
        result["screenshot_menu"] = str(shot_menu) if shot_menu else None

        # Inject keystrokes: the menu grabs keyboard focus and focuses search.
        send_keys(qmp, ["d", "o", "l", "p", "h", "i", "n"])
        time.sleep(1.5)
        shot_search = screenshot(qmp, out / "start-menu-search.png")
        result["screenshot_search"] = str(shot_search) if shot_search else None
        send_keys(qmp, ["ret"])
        time.sleep(5.0)
        shot_launched = screenshot(qmp, out / "after-launch.png")
        result["screenshot_after_launch"] = str(shot_launched) if shot_launched else None

        ok, output = console.command(
            "echo '--- procs ---'; pgrep -a -u mzansi -x dolphin || true; "
            "echo '--- start log ---'; cat /tmp/mzansi-start.log 2>/dev/null || true"
        )
        result["serial_after_launch"] = output
        log("after launch:\n" + output.strip())
        result["dolphin_running"] = any("dolphin" in line and "/dolphin" in line for line in output.splitlines())
        result["start_still_running"] = any("mzansi-start" in line for line in output.splitlines())
        result["screenshots_ok"] = all(shot is not None for shot in (shot_menu, shot_search, shot_launched))

        if result["screenshots_ok"] and result["dolphin_running"] and result["panel_click_launched"]:
            result["status"] = "PASS"
            result["reason"] = "Panel Start button opened Mzansi Start; search + Enter launched Dolphin"
        else:
            reasons = []
            if not result["panel_click_launched"]:
                reasons.append("panel Start button did not launch Mzansi Start")
            if not result["screenshots_ok"]:
                reasons.append("missing screenshot")
            if not result["dolphin_running"]:
                reasons.append("Dolphin did not launch via Start search + Enter")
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

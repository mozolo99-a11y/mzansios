#!/usr/bin/env python3
"""Boot a Mzansi OS ISO in QEMU and evaluate the development live self-test.

The harness captures the serial console, waits for the MZANSI_SELFTEST_DONE
marker, takes a QMP screenshot converted to PNG, shuts QEMU down and records a
JSON result. It supports UEFI Secure Boot, UEFI without Secure Boot and BIOS.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

OVMF_DIR = Path("/usr/share/OVMF")
FIRMWARE = {
    "uefi-sb": (OVMF_DIR / "OVMF_CODE_4M.secboot.fd", OVMF_DIR / "OVMF_VARS_4M.ms.fd"),
    "uefi": (OVMF_DIR / "OVMF_CODE_4M.fd", OVMF_DIR / "OVMF_VARS_4M.fd"),
}


def log(message: str) -> None:
    print(f"[{dt.datetime.now().strftime('%H:%M:%S')}] {message}", flush=True)


class QmpClient:
    def __init__(self, socket_path: Path, timeout: float = 20.0) -> None:
        deadline = time.monotonic() + timeout
        last_error: Exception | None = None
        self.sock: socket.socket | None = None
        while time.monotonic() < deadline:
            try:
                sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                sock.settimeout(1.0)
                sock.connect(str(socket_path))
                self.sock = sock
                break
            except OSError as exc:
                last_error = exc
                time.sleep(0.25)
        if self.sock is None:
            raise RuntimeError(f"could not connect to QMP socket {socket_path}: {last_error}")
        self.file = self.sock.makefile("rwb")
        greeting = self._read_json()
        if "QMP" not in greeting:
            raise RuntimeError(f"unexpected QMP greeting: {greeting!r}")
        self.execute("qmp_capabilities")

    def _read_json(self) -> dict:
        assert self.sock is not None
        self.sock.settimeout(10.0)
        while True:
            line = self.file.readline()
            if not line:
                raise RuntimeError("QMP connection closed")
            line = line.strip()
            if not line:
                continue
            return json.loads(line)

    def execute(self, command: str, arguments: dict | None = None) -> dict:
        self._counter = getattr(self, "_counter", 0) + 1
        payload: dict = {"execute": command, "id": self._counter}
        if arguments:
            payload["arguments"] = arguments
        self.file.write((json.dumps(payload) + "\n").encode("utf-8"))
        self.file.flush()
        while True:
            message = self._read_json()
            if message.get("id") == self._counter:
                if "error" in message:
                    raise RuntimeError(f"QMP command {command} failed: {message['error']}")
                return message.get("return", {})

    def close(self) -> None:
        try:
            self.file.close()
        except Exception:
            pass
        try:
            if self.sock is not None:
                self.sock.close()
        except Exception:
            pass


def ppm_to_png(ppm_path: Path, png_path: Path) -> None:
    data = ppm_path.read_bytes()
    if not data.startswith(b"P6"):
        raise ValueError(f"unsupported PPM header in {ppm_path}: {data[:16]!r}")

    # Parse P6 header: magic, width, height, maxval, separated by whitespace,
    # with optional # comments.
    index = 2
    tokens: list[bytes] = []
    length = len(data)
    while len(tokens) < 3:
        while index < length and data[index] in b" \t\r\n":
            index += 1
        if index < length and data[index] == ord("#"):
            while index < length and data[index] not in b"\r\n":
                index += 1
            continue
        start = index
        while index < length and data[index] not in b" \t\r\n":
            index += 1
        tokens.append(data[start:index])
    width, height, maxval = (int(token) for token in tokens)
    if maxval != 255:
        raise ValueError(f"unsupported PPM maxval {maxval}")
    if index < length and data[index] in b" \t\r\n":
        index += 1
    pixels = data[index:]
    expected = width * height * 3
    if len(pixels) < expected:
        raise ValueError(f"truncated PPM: expected {expected} bytes, got {len(pixels)}")

    raw = bytearray()
    stride = width * 3
    for row in range(height):
        raw.append(0)
        start = row * stride
        raw.extend(pixels[start : start + stride])

    def chunk(kind: bytes, payload: bytes) -> bytes:
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)

    png = bytearray(b"\x89PNG\r\n\x1a\n")
    png.extend(chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)))
    png.extend(chunk(b"IDAT", zlib.compress(bytes(raw), 6)))
    png.extend(chunk(b"IEND", b""))
    png_path.write_bytes(png)


def tail_lines(path: Path, count: int = 30) -> str:
    if not path.is_file():
        return ""
    return "\n".join(path.read_text(encoding="utf-8", errors="replace").splitlines()[-count:])


def build_command(args: argparse.Namespace, out: Path, mode: str) -> tuple[list[str], Path | None]:
    serial = out / "serial.log"
    qmp = out / "qmp.sock"
    cmd = [
        "qemu-system-x86_64",
        "-name",
        "mzansi-m1-boot-test",
        "-m",
        str(args.memory),
        "-smp",
        str(args.smp),
        "-no-reboot",
        "-boot",
        "order=d,menu=off",
        "-cdrom",
        str(Path(args.iso).resolve()),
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
        "virtio-vga,xres=1280,yres=800",
        "-display",
        "none",
        "-serial",
        f"file:{serial}",
        "-qmp",
        f"unix:{qmp},server=on,wait=off",
        "-monitor",
        "none",
        "-accel",
        args.accel,
    ]
    vars_copy: Path | None = None
    if mode == "bios":
        cmd += ["-machine", "pc"]
    else:
        code, vars_template = FIRMWARE[mode]
        if not code.is_file() or not vars_template.is_file():
            raise FileNotFoundError(f"OVMF firmware not found for {mode}: {code} / {vars_template}")
        vars_copy = out / "ovmf-vars.fd"
        shutil.copy2(vars_template, vars_copy)
        if mode == "uefi-sb":
            cmd += [
                "-machine",
                "q35,smm=on",
                "-global",
                "driver=cfi.pflash01,property=secure,value=on",
            ]
        else:
            cmd += ["-machine", "q35"]
        cmd += [
            "-drive",
            f"if=pflash,format=raw,readonly=on,file={code}",
            "-drive",
            f"if=pflash,format=raw,file={vars_copy}",
        ]
    return cmd, vars_copy


def run_test(args: argparse.Namespace) -> int:
    iso = Path(args.iso).resolve()
    if not iso.is_file():
        raise SystemExit(f"ISO not found: {iso}")
    out = Path(args.out_dir).resolve() / args.mode
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    serial = out / "serial.log"
    qmp_path = out / "qmp.sock"
    qemu_log = out / "qemu.log"
    cmds, _ = build_command(args, out, args.mode)
    log(f"mode={args.mode} accel={args.accel} iso={iso}")
    log("qemu: " + " ".join(cmds))

    started = time.monotonic()
    status = "FAIL"
    reason = ""
    checks: dict[str, str] = {}
    selftest_text = ""
    screenshot_png: Path | None = None
    qmp_client: QmpClient | None = None
    returncode: int | None = None

    with qemu_log.open("wb") as qemu_out:
        process = subprocess.Popen(cmds, stdout=qemu_out, stderr=subprocess.STDOUT)
        try:
            try:
                qmp_client = QmpClient(qmp_path, timeout=20.0)
            except Exception as exc:  # noqa: BLE001 - report startup failure with logs
                reason = f"QMP connection failed: {exc}"
                raise RuntimeError(reason) from exc

            deadline = time.monotonic() + args.timeout
            marker_seen = False
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    reason = f"QEMU exited early with code {process.returncode}"
                    break
                text = serial.read_text(encoding="utf-8", errors="replace") if serial.is_file() else ""
                if "MZANSI_SELFTEST_DONE" in text:
                    marker_seen = True
                    break
                time.sleep(2.0)

            # Give the first-run Plasma panel/applets time to finish rendering
            # before taking the evidence screenshot.
            time.sleep(args.screenshot_delay)
            ppm = out / "screenshot.ppm"
            try:
                qmp_client.execute("screendump", {"filename": str(ppm)})
                if ppm.is_file():
                    screenshot_png = out / "screenshot.png"
                    ppm_to_png(ppm, screenshot_png)
                    log(f"screenshot saved: {screenshot_png}")
                else:
                    log("warning: QMP screendump produced no file")
            except Exception as exc:  # noqa: BLE001
                log(f"warning: screenshot failed: {exc}")

            text = serial.read_text(encoding="utf-8", errors="replace") if serial.is_file() else ""
            begin = text.find("MZANSI_SELFTEST_BEGIN")
            end = text.find("MZANSI_SELFTEST_DONE")
            if begin != -1:
                selftest_text = text[begin : end + 120] if end != -1 else text[begin:]
                (out / "selftest.txt").write_text(selftest_text, encoding="utf-8")
            checks = dict(re.findall(r"MZANSI_SELFTEST_CHECK ([a-z0-9_]+)=(PASS|FAIL)", text))
            done = re.search(r"MZANSI_SELFTEST_DONE status=(PASS|FAIL) checks_failed=(\d+)", text)
            if marker_seen and done:
                status = done.group(1)
                reason = f"selftest status={done.group(1)} checks_failed={done.group(2)}"
            elif not reason:
                reason = f"timed out after {args.timeout}s waiting for MZANSI_SELFTEST_DONE"
            try:
                qmp_client.execute("quit")
            except Exception:  # noqa: BLE001
                pass
        except Exception as exc:  # noqa: BLE001
            if not reason:
                reason = str(exc)
            log(f"test error: {reason}")
        finally:
            try:
                returncode = process.wait(timeout=15)
            except subprocess.TimeoutExpired:
                process.terminate()
                try:
                    returncode = process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    returncode = process.wait(timeout=10)
            if qmp_client is not None:
                qmp_client.close()

    duration = round(time.monotonic() - started, 2)
    result = {
        "mode": args.mode,
        "accel": args.accel,
        "iso": str(iso),
        "iso_name": iso.name,
        "started_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "duration_seconds": duration,
        "status": status,
        "reason": reason,
        "checks": checks,
        "qemu_returncode": returncode,
        "screenshot": str(screenshot_png) if screenshot_png else None,
        "serial_log": str(serial),
        "qemu_log": str(qemu_log),
    }
    (out / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    log(f"result: {status} ({reason}) in {duration}s")
    if status != "PASS":
        log("serial tail:\n" + tail_lines(serial, 40))
        log("qemu log tail:\n" + tail_lines(qemu_log, 20))
    return 0 if status == "PASS" else 1


def main() -> int:
    parser = argparse.ArgumentParser(description="Mzansi OS M1 QEMU boot test")
    parser.add_argument("--iso", required=True)
    parser.add_argument("--mode", choices=["uefi-sb", "uefi", "bios"], required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--accel", choices=["kvm", "tcg"], default="kvm")
    parser.add_argument("--memory", type=int, default=3072)
    parser.add_argument("--smp", type=int, default=2)
    parser.add_argument("--timeout", type=int, default=900, help="seconds to wait for the self-test marker")
    parser.add_argument(
        "--screenshot-delay",
        type=float,
        default=12.0,
        help="seconds to wait after the self-test marker before taking the screenshot",
    )
    args = parser.parse_args()
    if os.geteuid() != 0:
        print("warning: run as root to access /dev/kvm", file=sys.stderr)
    return run_test(args)


if __name__ == "__main__":
    raise SystemExit(main())

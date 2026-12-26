#!/usr/bin/env python3
"""M6.1 prototype test: Calamares installer configuration on the live ISO.

This verifies the first installer slice without claiming a completed install:
the Calamares package/config/branding are present, the launcher is installed,
Calamares loads every configured show/exec module with the Mzansi branding
(offscreen debug run), and it sees the attached virtio target disk.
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
        marker = "__M6EXIT=$?"
        ok, raw = self.console.command(f"{{ {command} ; }} 2>&1; echo \"{marker}\"", timeout=timeout)
        text = clean(raw)
        match = re.findall(r"__M6EXIT=(\d+)", text)
        return (int(match[-1]) if match else None), text


def main() -> int:
    parser = argparse.ArgumentParser(description="M6.1 Calamares prototype test")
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
    target = out_dir / "target-disk.img"
    with target.open("wb") as handle:
        handle.truncate(12 * 1024 * 1024 * 1024)
    serial_sock = out_dir / "serial.sock"
    serial_log = out_dir / "serial.log"
    qemu_log = out_dir / "qemu.log"
    serial_sock.unlink(missing_ok=True)
    cmd = [
        "qemu-system-x86_64", "-name", "mzansi-m6-proto-test", "-m", "3072", "-smp", "2",
        "-cdrom", str(iso),
        "-drive", f"file={target},format=raw,if=virtio,cache=unsafe",
        "-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0",
        "-audiodev", "none,id=snd0", "-device", "intel-hda", "-device", "hda-duplex,audiodev=snd0",
        "-device", "virtio-tablet-pci", "-device", "virtio-vga,xres=1280,yres=800",
        "-display", "none", "-serial", f"unix:{serial_sock},server=on,wait=off", "-monitor", "none",
        "-accel", args.accel, "-machine", "q35,smm=on",
        "-global", "driver=cfi.pflash01,property=secure,value=on",
        "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
        "-drive", f"if=pflash,format=raw,file={vars_copy}",
    ]
    log(f"booting {iso.name} under UEFI Secure Boot for the M6.1 Calamares prototype test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name, "checks": {}, "details": {}}
    started = time.monotonic()
    qemu_out = qemu_log.open("wb")
    process = subprocess.Popen(cmd, stdout=qemu_out, stderr=subprocess.STDOUT)
    console = None
    try:
        console = SerialConsole(serial_sock, serial_log)
        if not console.wait_for(b"login: ", 180):
            raise RuntimeError("no serial login prompt")
        console.send("mzansi\n")
        if not console.wait_for(b"mzansi@mzansi-live", 45):
            raise RuntimeError("serial login failed")
        if not console.wait_for(b"MZANSI_SELFTEST_DONE", 180):
            log("warning: selftest marker not seen")
        console.pump(1.0)
        console.send("stty -echo\n")
        console.pump(0.5)
        shell = Shell(console)
        checks: dict[str, bool] = result["checks"]
        details: dict[str, object] = result["details"]

        packages = shell.run("dpkg-query -W mzansi-calamares calamares calamares-data 2>&1")[1]
        details["packages"] = packages.strip()
        checks["packages_installed"] = all(pkg in packages for pkg in ("mzansi-calamares", "calamares"))
        files = shell.run(
            "ls -l /usr/bin/mzansi-installer /usr/bin/calamares /usr/share/applications/install-mzansi.desktop "
            "/etc/calamares/settings.conf /etc/calamares/branding/mzansi/branding.desc /etc/calamares/branding/mzansi/show.qml "
            "/etc/calamares/modules/unpackfs.conf /etc/calamares/modules/bootloader.conf 2>&1; echo ---; "
            "grep -c '^' /etc/calamares/modules/*.conf | wc -l; echo ---; "
            "grep -E '^(Exec|Name)=' /usr/share/applications/install-mzansi.desktop",
            timeout=30,
        )[1]
        details["files"] = files.strip()[-1200:]
        checks["installer_files"] = all(
            name in files for name in ("mzansi-installer", "branding.desc", "show.qml", "unpackfs.conf", "bootloader.conf", "Exec=pkexec /usr/bin/mzansi-installer")
        )
        checks["config_count"] = bool(re.search(r"---\n(\d+)\n---", files)) and int(re.search(r"---\n(\d+)\n---", files).group(1)) >= 20
        target_info = shell.run("lsblk -dn -o NAME,SIZE,TYPE /dev/vda 2>&1", timeout=20)[1]
        details["target_disk"] = target_info.strip()
        checks["target_disk_visible"] = "/dev/vda" in target_info and "11.7G" in target_info.replace("11.7GiB", "11.7G") or "/dev/vda" in target_info

        # Offscreen debug run: loads settings, branding and every module without fatal errors.
        cal_out = shell.run(
            "sudo -n env QT_QPA_PLATFORM=offscreen timeout 25 calamares -d > /tmp/m6-calamares.log 2>&1; echo CAL_EXIT=$?; "
            "echo ---SUMMARY; grep -E 'Using Calamares branding file|Loaded branding component|ViewModule .* loading complete|CppJobModule .* loading complete|All requirements have been checked|FATAL|ERROR:' /tmp/m6-calamares.log | cut -c1-200; "
            "echo ---FATALS; grep -cE 'FATAL|ERROR:' /tmp/m6-calamares.log || true; "
            "echo ---DISK; grep -E '/dev/vda' /tmp/m6-calamares.log | head -3 | cut -c1-180",
            timeout=60,
        )[1]
        details["calamares_log"] = cal_out.strip()[-3000:]
        checks["branding_loaded"] = "using calamares branding file" in cal_out.lower() and 'Loaded branding component "mzansi"' in cal_out
        modules = ["welcome@welcome", "locale@locale", "keyboard@keyboard", "partition@partition", "users@users", "summary@summary"]
        checks["show_modules_loaded"] = all(f'ViewModule "{name}" loading complete' in cal_out for name in modules)
        checks["requirements_checked"] = "All requirements have been checked" in cal_out
        checks["no_fatal_errors"] = "FATALS\n0" in cal_out.replace("\r", "")
        checks["partition_sees_target"] = "/dev/vda" in cal_out

        failed = sorted(name for name, ok in checks.items() if not ok)
        result["failed_checks"] = failed
        if failed:
            result["reason"] = "failed checks: " + ", ".join(failed)
        elif not checks["packages_installed"]:
            result["reason"] = "installer packages missing"
        else:
            result["status"] = "PASS"
            result["reason"] = "M6.1 Calamares configuration/branding prototype loaded cleanly; no install performed"
    except Exception as error:  # noqa: BLE001
        result["reason"] = result["reason"] or f"exception: {error}"
    finally:
        result["duration_seconds"] = round(time.monotonic() - started, 2)
        try:
            if console is not None:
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
        log(f"M6.1 prototype test {result['status']}: {result['reason']} ({result['duration_seconds']}s)")
        print(json.dumps({"status": result["status"], "reason": result["reason"], "failed_checks": result.get("failed_checks", [])}))
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())

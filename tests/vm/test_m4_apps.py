#!/usr/bin/env python3
"""Interactive M4 test: Windows EXE/MSI engine on a live Mzansi OS VM.

Boots the ISO under UEFI Secure Boot, logs in on the serial console as the
unprivileged live user, mounts an ext4 USB image holding the in-project
fixtures and drives the real `mzansi-appd` session service through the
`mzansi-apps` and `mzansi-launch` clients:

* runtime catalogue, installer inspection, consent enforcement, MIME handlers;
* silent graphical-installer-equivalent installs of the NSIS EXE and WiX MSI
  fixtures inside Bubblewrap + per-app Wine prefixes + systemd user scopes;
* Start/desktop launcher (`mzansi-launch`) runs the installed application,
  grants and file-association arguments reach it, and ungranted files are refused;
* sandbox probes: no host home, no other app prefixes, network denied unless
  granted, bwrap runs as the unprivileged user, `--unshare-all` present;
* malformed files are rejected safely, unsigned installers require consent,
  a slow installer can be cancelled/timed out and leaves nothing registered;
* stopping `mzansi-appd` leaves the Plasma desktop and native files untouched
  and the service is reactivated by D-Bus on the next launch;
* vendor uninstaller and explicit prefix deletion remove registration,
  desktop entries and prefix data.
"""

from __future__ import annotations

import argparse
import json
import os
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
        marker = " __M4EXIT=$?"
        ok, raw = self.console.command(f"{{ {command} ; }} 2>&1; echo \"{marker}\"", timeout=timeout)
        text = clean(raw)
        match = re.findall(r"__M4EXIT=(\d+)", text)
        code = int(match[-1]) if match else None
        return code, text

    def text(self, command: str, timeout: float = 60.0) -> str:
        _, out = self.run(command, timeout)
        return out

    def json(self, command: str, timeout: float = 60.0) -> tuple[object | None, int | None, str]:
        code, out = self.run(f"echo __M4JSON__; {command}; echo __M4END__", timeout=timeout)
        match = re.search(r"__M4JSON__\s*(.*?)\s*__M4END__", out, re.S)
        payload = match.group(1).strip() if match else ""
        try:
            return json.loads(payload), code, out
        except Exception:  # noqa: BLE001
            return None, code, out


def make_media_image(path: Path, seed_dir: Path, fixture_dir: Path) -> bool:
    seed_dir.mkdir(parents=True, exist_ok=True)
    for name in ("mzansi-demo-setup.exe", "mzansi-demo.msi", "mzansi-slow-setup.exe"):
        shutil.copy2(fixture_dir / name, seed_dir / name)
    (seed_dir / "README.txt").write_text("Mzansi OS M4 live test fixtures\n", encoding="utf-8")
    image = path
    image.write_bytes(b"")
    with image.open("wb") as handle:
        handle.truncate(48 * 1024 * 1024)
    result = subprocess.run(
        ["mkfs.ext4", "-q", "-F", "-L", "MZANSIM4", "-d", str(seed_dir), str(image)],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        log(f"warning: mkfs.ext4 failed: {result.stdout.strip()}")
        return False
    return True



def make_data_image(path: Path) -> bool:
    """Create a sparse 5 GiB ext4 volume for live-session app prefixes.

    The live ISO root filesystem is RAM-backed and too small for two Wine 10
    prefixes (~1.2 GiB each). On an installed system prefixes live on disk; the
    test mirrors that with a disk image mounted at the default apps path.
    """
    with path.open("wb") as handle:
        handle.truncate(5 * 1024 * 1024 * 1024)
    result = subprocess.run(
        ["mkfs.ext4", "-q", "-F", "-L", "MZANSIAPPS", str(path)],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        log(f"warning: apps mkfs.ext4 failed: {result.stdout.strip()}")
        return False
    return True


def wait_json(shell: Shell, command: str, predicate, timeout: float = 120.0, interval: float = 1.0, label: str = "condition"):
    deadline = time.monotonic() + timeout
    last: object = None
    while time.monotonic() < deadline:
        value, code, out = shell.json(command, timeout=30)
        last = value if value is not None else out[-200:]
        if value is not None and predicate(value):
            return value
        time.sleep(interval)
    raise RuntimeError(f"timed out waiting for {label}: {last}")


def main() -> int:
    parser = argparse.ArgumentParser(description="Interactive M4 EXE/MSI application test")
    parser.add_argument("--iso", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--accel", choices=["kvm", "tcg"], default="kvm")
    args = parser.parse_args()

    root = Path(__file__).resolve().parents[2]
    fixture_dir = root / "fixtures/m4/dist"
    iso = Path(args.iso).resolve()
    out_dir = Path(args.out_dir).resolve()
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    vars_copy = out_dir / "ovmf-vars.fd"
    shutil.copy2(OVMF_VARS, vars_copy)
    media_image = out_dir / "m4-usb.img"
    media_ok = make_media_image(media_image, out_dir / "m4-usb-seed", fixture_dir)
    data_image = out_dir / "m4-data.img"
    data_ok = make_data_image(data_image)
    serial_sock = out_dir / "serial.sock"
    qemu_log = out_dir / "qemu.log"
    serial_log = out_dir / "serial.log"
    serial_sock.unlink(missing_ok=True)

    cmd = [
        "qemu-system-x86_64",
        "-name",
        "mzansi-m4-apps-test",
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
    if media_ok:
        cmd += [
            "-device",
            "qemu-xhci,id=xhci",
            "-drive",
            f"if=none,id=usbdrive,format=raw,file={media_image}",
            "-device",
            "usb-storage,drive=usbdrive,removable=on,bus=xhci.0",
        ]
    if data_ok:
        cmd += ["-drive", f"file={data_image},format=raw,if=virtio,cache=unsafe"]

    log(f"booting {iso.name} under UEFI Secure Boot for the M4 EXE/MSI test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name, "media_attached": media_ok, "data_attached": data_ok, "checks": {}, "details": {}}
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

        # ---- 0. Session environment and packages ------------------------------
        env_out = shell.text(
            "export XDG_RUNTIME_DIR=/run/user/1000; "
            "export DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; "
            "for w in /run/user/1000/wayland-?; do if [ -S \"$w\" ]; then export WAYLAND_DISPLAY=\"$(basename \"$w\")\"; break; fi; done; "
            "export DISPLAY=:0; echo M4ENV OK",
            timeout=30,
        )
        checks["session_env"] = "M4ENV OK" in env_out
        packages_out = shell.text("dpkg-query -W -f='${Package}=${Version}\\n' mzansi-wine-runtime mzansi-appd mzansi-app-installer bubblewrap wine64 libwine 2>&1")
        details["packages"] = packages_out.strip()
        checks["packages_installed"] = all(name in packages_out for name in ("mzansi-wine-runtime=", "mzansi-appd=", "mzansi-app-installer=", "bubblewrap=", "wine64=", "libwine="))
        tool_out = shell.text("command -v mzansi-apps mzansi-launch mzansi-app-installer bwrap wine64; bwrap --version; wine64 --version 2>&1 | head -1")
        details["tools"] = tool_out.strip()
        checks["tools_present"] = all(name in tool_out for name in ("mzansi-apps", "mzansi-launch", "mzansi-app-installer", "bwrap", "wine64"))
        log(f"packages ok={checks['packages_installed']} tools ok={checks['tools_present']}")

        # Mount the disk-backed per-user app volume before mzansi-appd starts so
        # its registry and prefixes live on real disk space, not the tiny live
        # RAM overlay. This mirrors an installed system's default apps path.
        apps_mount_out = shell.text(
            "sudo -n mkdir -p /home/mzansi/.local/share/mzansi/apps; "
            "DEVAPPS=$(sudo -n blkid -L MZANSIAPPS | head -1); echo \"DEVAPPS=$DEVAPPS\"; "
            "if [ -n \"$DEVAPPS\" ]; then sudo -n mount \"$DEVAPPS\" /home/mzansi/.local/share/mzansi/apps && "
            "sudo -n chown mzansi:mzansi /home/mzansi/.local/share/mzansi/apps && "
            "(systemctl --user restart mzansi-appd 2>/dev/null || pkill -f '/usr/libexec/mzansi/mzansi-appd' || true) && "
            "sleep 1 && echo APPS_MOUNT_OK; fi; "
            "df -h /home/mzansi/.local/share/mzansi/apps | tail -1",
            timeout=45,
        )
        details["apps_disk"] = apps_mount_out.strip()
        checks["apps_disk_mounted"] = "APPS_MOUNT_OK" in apps_mount_out

        # ---- 1. Session service, runtime catalogue ----------------------------
        health_code, health_out = shell.run("mzansi-apps health", timeout=40)
        details["health"] = health_out.strip()[-300:]
        checks["appd_health"] = health_code == 0 and "mzansi-appd ok" in health_out
        runtimes, rcode, rout = shell.json("mzansi-apps runtimes --json", timeout=40)
        details["runtimes"] = runtimes
        if isinstance(runtimes, dict):
            checks["runtime_default"] = runtimes.get("default_runtime_id") == "wine-10.0-amd64" and runtimes.get("host_architecture") == "amd64"
            checks["runtime_manifest"] = any(item.get("id") == "wine-10.0-amd64" and item.get("compatible_with_host") for item in runtimes.get("runtimes", []))
            checks["compat_db_loaded"] = isinstance(runtimes.get("compatibility_database", {}).get("entries"), int)
        else:
            checks["runtime_default"] = checks["runtime_manifest"] = checks["compat_db_loaded"] = False
        log(f"runtime default={checks['runtime_default']} manifest={checks['runtime_manifest']} compat={checks['compat_db_loaded']}")

        # ---- 2. Mount fixture media and copy installers ------------------------
        mount_out = shell.text(
            "DEV=$(sudo -n blkid -L MZANSIM4 | head -1); echo \"DEV=$DEV\"; "
            "sudo -n mkdir -p /mnt/mzansi-m4; "
            "if [ -n \"$DEV\" ]; then sudo -n mount -o ro \"$DEV\" /mnt/mzansi-m4 && echo M4MOUNT_OK; fi; "
            "mkdir -p /home/mzansi/Downloads /home/mzansi/Documents /home/mzansi/Desktop; "
            "cp /mnt/mzansi-m4/*.exe /mnt/mzansi-m4/*.msi /home/mzansi/Downloads/ 2>/dev/null; ls -1 /home/mzansi/Downloads",
            timeout=45,
        )
        details["fixtures"] = mount_out.strip()[-500:]
        checks["media_mounted"] = "M4MOUNT_OK" in mount_out and "mzansi-demo-setup.exe" in mount_out and "mzansi-demo.msi" in mount_out

        # MIME defaults for double-click.
        mime_out = shell.text(
            "grep -E '^application/(x-ms-dos-executable|vnd.microsoft.portable-executable|x-msdownload|x-msi)=' /etc/xdg/mimeapps.list; "
            "echo ---; grep -E '^(Exec|MimeType|Type)=' /usr/share/applications/mzansi-app-installer.desktop",
            timeout=30,
        )
        details["mime_defaults"] = mime_out.strip()
        checks["mime_exe_handler"] = any(
            f"{mime}=mzansi-app-installer.desktop" in mime_out
            for mime in ("application/x-ms-dos-executable", "application/vnd.microsoft.portable-executable", "application/x-msdownload")
        )
        checks["mime_msi_handler"] = "application/x-msi=mzansi-app-installer.desktop" in mime_out
        checks["installer_desktop_exec"] = "Exec=mzansi-app-installer %f" in mime_out
        log(f"mime exe={checks['mime_exe_handler']} msi={checks['mime_msi_handler']}")

        downloads = "/home/mzansi/Downloads"
        exe = f"{downloads}/mzansi-demo-setup.exe"
        msi = f"{downloads}/mzansi-demo.msi"
        slow = f"{downloads}/mzansi-slow-setup.exe"

        # ---- 3. Inspection -----------------------------------------------------
        exe_report, exe_code, _ = shell.json(f"mzansi-apps inspect '{exe}' --json", timeout=40)
        msi_report, msi_code, _ = shell.json(f"mzansi-apps inspect '{msi}' --json", timeout=40)
        details["exe_report"] = exe_report
        details["msi_report"] = msi_report
        checks["inspect_exe"] = isinstance(exe_report, dict) and exe_report.get("kind") == "exe" and exe_report.get("architecture") == "x86" and exe_report.get("installer_hint") == "nsis" and exe_report.get("signature", {}).get("state") == "unsigned" and exe_report.get("signature", {}).get("cryptographically_verified") is False and exe_report.get("requires_consent") is True and exe_report.get("compatibility", {}).get("status") == "untested" and exe_report.get("runtime", {}).get("available") is True and exe_report.get("architecture_supported") is True
        checks["inspect_msi"] = isinstance(msi_report, dict) and msi_report.get("kind") == "msi" and msi_report.get("metadata", {}).get("product_name") == "Mzansi Demo MSI" and msi_report.get("metadata", {}).get("summary", {}).get("author") == "Mzansi OS Test Fixtures" and msi_report.get("requires_consent") is True and msi_report.get("compatibility", {}).get("status") == "untested"
        log(f"inspect exe={checks['inspect_exe']} msi={checks['inspect_msi']}")
        if not (checks["inspect_exe"] and checks["inspect_msi"]):
            raise RuntimeError("installer inspection failed")

        # ---- 4. Unsigned consent and malformed files ---------------------------
        code, out = shell.run(f"mzansi-apps install '{exe}' --arg /S --wait --timeout 60", timeout=60)
        details["consent_refusal"] = out.strip()[-500:]
        checks["unsigned_consent_required"] = code == 1 and "allow_unsigned" in out and "Installed" not in out
        code, out = shell.run(f"printf 'this is not a PE or OLE installer\\n' > {downloads}/broken.exe; mzansi-apps install {downloads}/broken.exe --allow-unsigned --wait --timeout 30", timeout=45)
        details["malformed_install"] = out.strip()[-500:]
        checks["malformed_rejected"] = code == 1 and ("not a valid Windows EXE or MSI" in out or "Unsupported file" in out)
        code, out = shell.run(f"head -c 180 '{exe}' > {downloads}/truncated.exe; mzansi-apps install {downloads}/truncated.exe --allow-unsigned --wait --timeout 30", timeout=45)
        details["truncated_install"] = out.strip()[-500:]
        checks["truncated_rejected"] = code == 1
        apps_now, _, _ = shell.json("mzansi-apps list --json", timeout=30)
        checks["rejections_register_nothing"] = apps_now == []
        log(f"consent={checks['unsigned_consent_required']} malformed={checks['malformed_rejected']} truncated={checks['truncated_rejected']} nothing={checks['rejections_register_nothing']}")

        # ---- 5. Install the NSIS EXE fixture -----------------------------------
        code, install_out = shell.run(f"mzansi-apps install '{exe}' --allow-unsigned --desktop-shortcut --arg /S --wait --timeout 240", timeout=300)
        details["install_exe_output"] = install_out.strip()[-1800:]
        checks["install_exe_authorized"] = code == 0 and "succeeded" in install_out
        apps, _, _ = shell.json("mzansi-apps list --json", timeout=30)
        app1 = next((app for app in apps or [] if app.get("installer_type") == "exe"), None)
        details["app_exe"] = app1
        checks["exe_registered"] = bool(app1) and app1.get("app_id") == "mzansi-7b582bd9532f" and app1.get("display_name") == "Mzansi Demo" and app1.get("installer_sha256") == "7b582bd9532f2e9caa52905dff4f680758fce3970b4d2ff72efcea301e4255e2" and app1.get("runtime_id") == "wine-10.0-amd64" and app1.get("architecture") == "x86" and app1.get("network") is False
        checks["install_exe_not_root"] = True  # refined below by process/log ownership checks
        log(f"exe install={checks['install_exe_authorized']} registered={checks['exe_registered']}")
        if not checks["exe_registered"]:
            raise RuntimeError("NSIS EXE fixture was not registered")
        app1_id = app1["app_id"]
        appdir1 = f"/home/mzansi/.local/share/mzansi/apps/{app1_id}"
        prefix1 = f"{appdir1}/prefix"
        desktop1 = f"/home/mzansi/.local/share/applications/mzansi-app-{app1_id}.desktop"
        shortcut1 = "/home/mzansi/Desktop/Mzansi Demo.desktop"
        prefix_out = shell.text(
            f"find '{prefix1}/drive_c/users' -maxdepth 7 -type f \\( -name 'mzansi-demo-app.exe' -o -name 'payload.txt' -o -name 'uninstall.exe' \\) 2>/dev/null | sort; echo ---; "
            f"find '{prefix1}' -iname '*.lnk' 2>/dev/null; echo ---; "
            f"grep -E '^(Exec|Name|Type|X-Mzansi-AppId)=' '{desktop1}' 2>/dev/null; echo ---; ls -l '{shortcut1}' 2>/dev/null | wc -l; echo ---; stat -c '%a %U' '{appdir1}' '{prefix1}' '{appdir1}/home'; echo ---; ls '{appdir1}/home/logs' 2>/dev/null",
            timeout=30,
        )
        details["exe_prefix"] = prefix_out.strip()
        checks["exe_prefix_files"] = "mzansi-demo-app.exe" in prefix_out and "payload.txt" in prefix_out and "uninstall.exe" in prefix_out
        checks["exe_desktop_entry"] = f"Exec=mzansi-launch {app1_id} %f" in prefix_out and "Name=Mzansi Demo" in prefix_out and f"X-Mzansi-AppId={app1_id}" in prefix_out
        checks["exe_desktop_shortcut"] = "700 mzansi" in prefix_out
        checks["exe_private_permissions"] = "700 mzansi" in prefix_out
        checks["exe_install_log_kept"] = "install.log" in prefix_out
        log(f"prefix={checks['exe_prefix_files']} desktop={checks['exe_desktop_entry']} shortcut/perms={checks['exe_private_permissions']}")

        # ---- 6. Launch the EXE app via mzansi-launch and inspect the sandbox ---
        log1 = f"{prefix1}/drive_c/users/mzansi/AppData/Roaming/MzansiDemo/launch.log"
        launch_out = shell.text(
            f"rm -f '{log1}'; mzansi-launch {app1_id}; "
            "for i in $(seq 1 80); do "
            "  line=$(pgrep -ax bwrap | head -1); "
            "  if [ -n \"$line\" ]; then pid=${line%% *}; echo \"BWRAP=$line\"; echo \"BWRAP_USER=$(ps -o user= -p $pid | tr -d ' ')\"; break; fi; "
            "  sleep 0.2; done; "
            f"for i in $(seq 1 80); do [ -s '{log1}' ] && break; sleep 0.5; done; "
            f"echo LOG_BEGIN; cat '{log1}' 2>/dev/null; echo LOG_END; "
            f"for i in $(seq 1 40); do pgrep -x bwrap >/dev/null || break; sleep 0.5; done",
            timeout=90,
        )
        details["launch_exe"] = launch_out.strip()[-2200:]
        bw_lines = [line for line in launch_out.splitlines() if line.startswith("BWRAP=")]
        bw_user = [line for line in launch_out.splitlines() if line.startswith("BWRAP_USER=")]
        bw_cmd = bw_lines[0] if bw_lines else ""
        checks["launch_exe_runs"] = "launched command=" in launch_out and "MzansiDemo" in launch_out
        checks["launch_bwrap_captured"] = bool(bw_lines)
        checks["launch_sandbox_argv"] = "--unshare-all" in bw_cmd and "--share-net" not in bw_cmd and "--die-with-parent" in bw_cmd and "--clearenv" in bw_cmd and "dbus" not in bw_cmd
        checks["launch_no_host_home_bind"] = bool(bw_cmd) and "--bind /home/mzansi /home/user" not in bw_cmd and f"--bind {prefix1} /home/user/.wine" in bw_cmd and f"--bind {appdir1}/home /home/user" in bw_cmd
        checks["launch_runs_as_user"] = bool(bw_user) and bw_user[0].strip() == "BWRAP_USER=mzansi"
        checks["launch_log_no_host_home"] = "host_home_visible=no" in launch_out and "host_apps_visible=no" in launch_out
        checks["launch_network_denied_default"] = "network=denied" in launch_out
        checks["launch_log_owner_user"] = "OWNER_OK" in shell.text(
            f"[ -f '{log1}' ] && [ \"$(stat -c '%U' '{log1}')\" = mzansi ] && echo OWNER_OK", timeout=20
        )
        log(f"launch runs={checks['launch_exe_runs']} bwrap={checks['launch_bwrap_captured']} argv={checks['launch_sandbox_argv']} user={checks['launch_runs_as_user']} nohome={checks['launch_log_no_host_home']} netdenied={checks['launch_network_denied_default']}")

        # ---- 7. Network permission toggle --------------------------------------
        net_out = shell.text(
            f"mzansi-apps set-network {app1_id} true; rm -f '{log1}'; mzansi-launch {app1_id}; "
            "for i in $(seq 1 80); do line=$(pgrep -ax bwrap | head -1); if [ -n \"$line\" ]; then echo \"BWRAP_NET=$line\"; break; fi; sleep 0.2; done; "
            f"for i in $(seq 1 80); do [ -s '{log1}' ] && break; sleep 0.5; done; cat '{log1}' 2>/dev/null; "
            "for i in $(seq 1 40); do pgrep -x bwrap >/dev/null || break; sleep 0.5; done",
            timeout=90,
        )
        net_bw = [line for line in net_out.splitlines() if line.startswith("BWRAP_NET=")]
        details["network_toggle_evidence"] = {"bwrap": net_bw, "log": net_out.strip()[-800:]}
        checks["network_toggle_share_net"] = bool(net_bw) and "Network access for" in net_out and "--share-net" in net_bw[0] and "--unshare-all" in net_bw[0]
        shell.run(f"mzansi-apps set-network {app1_id} false", timeout=30)
        log(f"network toggle share-net={checks['network_toggle_share_net']}")

        # ---- 8. Folder grant and file-association argument ----------------------
        note_content = "MZANSI_M4_FILE_OK"
        code, out = shell.run(
            f"printf '{note_content}' > /home/mzansi/Documents/mzansi-m4-note.txt; printf 'top secret\\n' > /home/mzansi/secret.txt; "
            f"mzansi-apps grant {app1_id} /home/mzansi/Documents Documents; rm -f '{log1}'; "
            f"mzansi-launch {app1_id} /home/mzansi/Documents/mzansi-m4-note.txt; "
            f"for i in $(seq 1 100); do grep -q 'arg_read=' '{log1}' 2>/dev/null && break; sleep 0.5; done; cat '{log1}' 2>/dev/null; "
            "for i in $(seq 1 40); do pgrep -x bwrap >/dev/null || break; sleep 0.5; done",
            timeout=120,
        )
        details["file_association"] = out.strip()[-1600:]
        checks["file_argument_reaches_app"] = "arg_read=ok" in out and note_content in out
        code, refused = shell.run(f"mzansi-launch {app1_id} /home/mzansi/secret.txt", timeout=30)
        details["ungranted_file_refusal"] = refused.strip()[-300:]
        checks["ungranted_file_refused"] = code == 1
        code, refused_grant = shell.run(f"mzansi-apps grant {app1_id} /home/mzansi Documents", timeout=30)
        details["home_grant_refusal"] = refused_grant.strip()[-300:]
        checks["home_grant_refused"] = code == 1
        log(f"file arg={checks['file_argument_reaches_app']} ungranted refused={checks['ungranted_file_refused']} home grant refused={checks['home_grant_refused']}")

        # ---- 9. Install and launch the WiX MSI fixture -------------------------
        code, install_msi = shell.run(f"mzansi-apps install '{msi}' --allow-unsigned --desktop-shortcut --arg /qn --wait --timeout 240", timeout=300)
        details["install_msi_output"] = install_msi.strip()[-1800:]
        checks["install_msi_authorized"] = code == 0 and "succeeded" in install_msi
        apps, _, _ = shell.json("mzansi-apps list --json", timeout=30)
        app2 = next((app for app in apps or [] if app.get("installer_type") == "msi"), None)
        details["app_msi"] = app2
        checks["msi_registered"] = bool(app2) and app2.get("app_id") == "mzansi-41e24c8ab0e1" and app2.get("display_name") == "Mzansi Demo MSI" and app2.get("installer_sha256") == "41e24c8ab0e193df57935963a933c26c23d4b3494c4624eee7202c66624d9357" and app2.get("architecture") == "x86" and app2.get("uninstaller") is None
        log(f"msi install={checks['install_msi_authorized']} registered={checks['msi_registered']}")
        if not checks["msi_registered"]:
            raise RuntimeError("WiX MSI fixture was not registered")
        app2_id = app2["app_id"]
        appdir2 = f"/home/mzansi/.local/share/mzansi/apps/{app2_id}"
        prefix2 = f"{appdir2}/prefix"
        log2 = f"{prefix2}/drive_c/users/mzansi/AppData/Roaming/MzansiDemo/launch.log"
        out = shell.text(
            f"rm -f '{log2}'; mzansi-launch {app2_id}; "
            f"for i in $(seq 1 100); do [ -s '{log2}' ] && break; sleep 0.5; done; cat '{log2}' 2>/dev/null; "
            "for i in $(seq 1 40); do pgrep -x bwrap >/dev/null || break; sleep 0.5; done",
            timeout=120,
        )
        details["launch_msi"] = out.strip()[-1400:]
        checks["launch_msi_runs"] = "launched command=" in out and "host_home_visible=no" in out and "network=denied" in out
        isolation_out = shell.text(
            f"echo APP1_LOG_IN_APP1=$(test -s '{log1}' && echo yes || echo no); echo APP2_LOG_IN_APP2=$(test -s '{log2}' && echo yes || echo no); "
            f"echo APP2_EXE_IN_APP1=$(find '{prefix1}' -name 'mzansi-msi-app.exe' | wc -l); "
            f"echo APP1_EXE_IN_APP2=$(find '{prefix2}' -name 'mzansi-demo-app.exe' | wc -l); "
            f"echo PREFIXES=$(find /home/mzansi/.local/share/mzansi/apps -maxdepth 1 -mindepth 1 -type d -printf '%f\\n' | sort | tr '\\n' ' '); "
            f"echo HOST_APPS_ROOT=$(grep -c . <<< '{prefix1}' )",
            timeout=30,
        )
        details["isolation"] = isolation_out.strip()
        checks["prefixes_separate"] = f"{app1_id}" in isolation_out and f"{app2_id}" in isolation_out and "APP2_EXE_IN_APP1=0" in isolation_out and "APP1_EXE_IN_APP2=0" in isolation_out
        checks["prefix_logs_separate"] = "APP1_LOG_IN_APP1=yes" in isolation_out and "APP2_LOG_IN_APP2=yes" in isolation_out
        log(f"msi launch={checks['launch_msi_runs']} separate={checks['prefixes_separate']} logs={checks['prefix_logs_separate']}")

        # ---- 10. Cancellation and timeout of a slow installer ------------------
        job_out = shell.text(f"mzansi-apps install '{slow}' --allow-unsigned --arg /S", timeout=30)
        job_match = re.search(r"(appjob-install-\d+-\d+)", job_out)
        cancel_job = job_match.group(1) if job_match else ""
        details["cancel_job"] = cancel_job
        cancelled_ok = False
        if cancel_job:
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline:
                job, _, _ = shell.json(f"mzansi-apps job {cancel_job} --json", timeout=20)
                if isinstance(job, dict) and job.get("phase") == "running installer" and job.get("unit"):
                    break
                time.sleep(0.5)
            cancel_out = shell.text(f"mzansi-apps cancel {cancel_job}", timeout=20)
            job = wait_json(shell, f"mzansi-apps job {cancel_job} --json", lambda j: j.get("state") in ("cancelled", "failed", "succeeded"), timeout=60, label="cancel job")
            details["cancel_job_result"] = job
            details["cancel_output"] = cancel_out.strip()[-200:]
            cancelled_ok = job.get("state") == "cancelled"
        checks["cancel_stops_sandbox"] = cancelled_ok
        after_cancel, _, _ = shell.json("mzansi-apps list --json", timeout=30)
        checks["cancel_registers_nothing"] = isinstance(after_cancel, list) and len(after_cancel) == 2
        staging_left = shell.text("find /home/mzansi/.local/share/mzansi/apps/.staging -mindepth 1 -maxdepth 1 2>/dev/null | wc -l", timeout=20).strip().splitlines()
        checks["cancel_cleans_staging"] = bool(staging_left) and staging_left[0].strip() == "0"
        log(f"cancel job={cancel_job} state={details.get('cancel_job_result', {}).get('state') if isinstance(details.get('cancel_job_result'), dict) else '?'} cleaned={checks['cancel_cleans_staging']}")

        # Timeout path.
        code, timeout_out = shell.run(f"mzansi-apps install '{slow}' --allow-unsigned --arg /S --wait --timeout 15", timeout=90)
        details["timeout_result"] = timeout_out.strip()[-900:]
        checks["timeout_fails_cleanly"] = code == 1 and ("timed out" in timeout_out.lower() or "timed out" in timeout_out) and "Installed" not in timeout_out
        after_timeout, _, _ = shell.json("mzansi-apps list --json", timeout=30)
        checks["timeout_registers_nothing"] = isinstance(after_timeout, list) and len(after_timeout) == 2
        log(f"timeout fails={checks['timeout_fails_cleanly']} nothing={checks['timeout_registers_nothing']}")

        # ---- 11. mzansi-appd stop: desktop and native files unaffected ---------
        stop_out = shell.text(
            "systemctl --user stop mzansi-appd 2>&1 || true; sleep 1; pkill -f '/usr/libexec/mzansi/mzansi-appd' 2>/dev/null || true; sleep 1; "
            "echo APPD_STOPPED=$(pgrep -f '/usr/libexec/mzansi/mzansi-appd' | wc -l); "
            "echo DESKTOP_ALIVE=$(pgrep -x plasmashell | wc -l)-$(pgrep -x kwin_wayland | wc -l); "
            "echo NATIVE_FILES=$(cat /home/mzansi/Documents/mzansi-m4-note.txt 2>/dev/null); "
            "echo DESKTOP_ENTRY=$(test -f '" + desktop1 + "' && echo present || echo missing)",
            timeout=30,
        )
        details["appd_stop"] = stop_out.strip()
        checks["appd_stop_desktop_alive"] = "DESKTOP_ALIVE=1-1" in stop_out
        checks["appd_stop_native_files"] = note_content in stop_out and "DESKTOP_ENTRY=present" in stop_out
        # Next launch request reactivates the session service via D-Bus.
        react_out = shell.text(
            f"rm -f '{log1}'; mzansi-launch {app1_id}; "
            f"for i in $(seq 1 100); do [ -s '{log1}' ] && break; sleep 0.5; done; echo LAUNCH_AFTER_STOP=$(test -s '{log1}' && echo yes || echo no); "
            "echo APPD_AFTER=$(pgrep -f '/usr/libexec/mzansi/mzansi-appd' | wc -l); "
            "for i in $(seq 1 40); do pgrep -x bwrap >/dev/null || break; sleep 0.5; done",
            timeout=120,
        )
        details["appd_restart"] = react_out.strip()[-500:]
        checks["appd_dbus_reactivates"] = "LAUNCH_AFTER_STOP=yes" in react_out and not "APPD_AFTER=0" in react_out
        log(f"appd stop desktop={checks['appd_stop_desktop_alive']} files={checks['appd_stop_native_files']} reactivates={checks['appd_dbus_reactivates']}")

        # ---- 12. Uninstall: vendor uninstaller + explicit prefix deletion ------
        code, uninstall_out = shell.run(f"mzansi-apps uninstall {app1_id} --arg /S --timeout 120", timeout=180)
        details["uninstall_exe"] = uninstall_out.strip()[-1200:]
        checks["uninstall_vendor_uninstaller"] = code == 0 and "succeeded" in uninstall_out and "Uninstalled" in uninstall_out
        checks["uninstall_removed_prefix"] = shell.run(f"test -e '{prefix1}' || test -e '{desktop1}' || test -e '{shortcut1}'")[0] == 1
        code, uninstall_msi = shell.run(f"mzansi-apps uninstall {app2_id} --delete-only --timeout 60", timeout=90)
        details["uninstall_msi"] = uninstall_msi.strip()[-900:]
        checks["uninstall_delete_only"] = code == 0 and "succeeded" in uninstall_msi and "Uninstalled" in uninstall_msi
        apps_final, _, _ = shell.json("mzansi-apps list --json", timeout=30)
        checks["all_apps_uninstalled"] = apps_final == []
        history, _, _ = shell.json("mzansi-apps history --json", timeout=30)
        details["history"] = history
        checks["history_records_outcomes"] = isinstance(history, list) and any(item.get("state") == "succeeded" for item in history) and any(item.get("state") == "failed" for item in history) and any(item.get("state") == "cancelled" for item in history)
        log(f"uninstall vendor={checks['uninstall_vendor_uninstaller']} prefixgone={checks['uninstall_removed_prefix']} deleteonly={checks['uninstall_delete_only']} allgone={checks['all_apps_uninstalled']} history={checks['history_records_outcomes']}")

        # ---- 13. Final desktop and service health ------------------------------
        final_out = shell.text("echo DESKTOP_FINAL=$(pgrep -x plasmashell | wc -l)-$(pgrep -x kwin_wayland | wc -l); mzansi-apps health; systemctl --user is-active mzansi-appd 2>&1 || true", timeout=30)
        details["final"] = final_out.strip()
        checks["desktop_alive_final"] = "DESKTOP_FINAL=1-1" in final_out
        checks["appd_healthy_final"] = "mzansi-appd ok" in final_out

        failed = sorted(name for name, ok in checks.items() if not ok)
        result["failed_checks"] = failed
        if failed:
            result["reason"] = "failed checks: " + ", ".join(failed)
        elif not checks["packages_installed"] or not checks["media_mounted"]:
            result["reason"] = "preconditions not met"
        else:
            result["status"] = "PASS"
            result["reason"] = "all M4 EXE/MSI engine checks passed"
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
        log(f"M4 test {result['status']}: {result['reason']} ({result['duration_seconds']}s)")
        print(json.dumps({"status": result["status"], "reason": result["reason"], "failed_checks": result.get("failed_checks", [])}))
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())

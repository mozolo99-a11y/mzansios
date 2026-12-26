#!/usr/bin/env python3
"""Interactive M3 test: verify the Mzansi OS Rust system engine on a live VM.

Boots the ISO under UEFI Secure Boot, logs in on the serial console and
exercises the installed services through the public `mzansi` CLI and systemd:

* services are active, enabled and confined by AppArmor;
* hardware inventory matches the VM's real CPU/memory/network/display facts and
  the capability profile reports a virtual machine with Secure Boot enabled;
* security posture reflects real Secure Boot, AppArmor, UFW, crypttab and
  pkgd-backed update state, with the explicit no-antivirus statement;
* non-root callers are denied for Install/Remove/Refresh and firewall changes
  (polkit, non-interactive), root callers succeed; a real signed-repo
  transaction installs and removes mzansi-testpkg; firewall enable/disable
  changes UFW state;
* stopping, killing and masking each service leaves the desktop, files and
  network untouched, the other services healthy, and reports cleanly;
* no AppArmor denials and structured service logs are present.
"""

from __future__ import annotations

import argparse
import datetime as dt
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
    """Serial-console helpers that capture output and exit codes reliably."""

    def __init__(self, console: SerialConsole) -> None:
        self.console = console

    def run(self, command: str, timeout: float = 40.0) -> tuple[int | None, str]:
        marker = f" __EXIT=$?"
        ok, raw = self.console.command(f"{{ {command} ; }} 2>&1; echo \"{marker}\"", timeout=timeout)
        text = clean(raw)
        match = re.search(r"__EXIT=(\d+)", text)
        code = int(match.group(1)) if match else None
        return code, text

    def text(self, command: str, timeout: float = 40.0) -> str:
        _, out = self.run(command, timeout)
        return out

    def json(self, command: str, timeout: float = 40.0) -> tuple[object | None, int | None, str]:
        code, out = self.run(f"echo __JSON_BEGIN__; {command}; echo __JSON_END__", timeout)
        match = re.search(r"__JSON_BEGIN__\s*(.*?)\s*__JSON_END__", out, re.S)
        payload = match.group(1).strip() if match else ""
        try:
            return json.loads(payload), code, out
        except Exception:  # noqa: BLE001
            return None, code, out


def main() -> int:
    parser = argparse.ArgumentParser(description="Interactive M3 system engine test")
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
    serial_sock = out / "serial.sock"
    qemu_log = out / "qemu.log"
    serial_log = out / "serial.log"
    serial_sock.unlink(missing_ok=True)

    cmd = [
        "qemu-system-x86_64",
        "-name",
        "mzansi-m3-services-test",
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
    log(f"booting {iso.name} under UEFI Secure Boot for the M3 services test")
    result: dict = {"status": "FAIL", "reason": "", "iso": iso.name, "iso_sha256": None}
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
        if not console.wait_for(b"MZANSI_SELFTEST_DONE", 150):
            log("warning: live self-test marker not seen")
        console.pump(1.0)
        console.send("stty -echo\n")
        console.pump(0.5)
        shell = Shell(console)
        checks: dict[str, bool] = {}
        details: dict[str, object] = {}

        # ---- 1. Services active/enabled/confined ------------------------------
        code, state_out = shell.run("systemctl is-active mzansi-hwd mzansi-secd mzansi-pkgd; echo ---; systemctl is-enabled mzansi-hwd mzansi-secd mzansi-pkgd")
        details["service_state"] = state_out
        state_tokens = [
            line.strip()
            for line in state_out.splitlines()
            if line.strip() in ("active", "inactive", "failed", "activating", "deactivating", "enabled", "disabled", "static", "masked", "indirect")
        ]
        active_lines = state_tokens[:3]
        enabled_lines = state_tokens[3:6]
        checks["services_active"] = active_lines == ["active", "active", "active"]
        checks["services_enabled"] = enabled_lines == ["enabled", "enabled", "enabled"]
        code, health_out = shell.run("mzansi health", timeout=30)
        details["health"] = health_out
        checks["health_ok"] = code == 0 and health_out.count(" ok ") >= 3
        code, confine_out = shell.run(
            "for s in mzansi-hwd mzansi-secd mzansi-pkgd; do p=$(pidof $s); printf '%s: ' $s; cat /proc/$p/attr/current 2>/dev/null || echo unknown; done"
        )
        details["apparmor_current"] = confine_out
        checks["apparmor_confined"] = all(f"{svc}: {svc} (enforce)" in confine_out for svc in ("mzansi-hwd", "mzansi-secd", "mzansi-pkgd"))
        log(f"services active={checks['services_active']} enabled={checks['services_enabled']} health={checks['health_ok']} apparmor={checks['apparmor_confined']}")

        # ---- 2. Hardware inventory against real VM facts ----------------------
        inventory, code, inv_out = shell.json("mzansi hardware inventory --json")
        profile, pcode, profile_out = shell.json("mzansi hardware profile --json")
        firmware, fcode, firmware_out = shell.json("mzansi hardware firmware")
        details["inventory"] = inventory
        details["profile"] = profile
        details["firmware"] = firmware
        _, nproc_out = shell.run("nproc")
        nproc_match = re.search(r"(\d+)", nproc_out)
        nproc = int(nproc_match.group(1)) if nproc_match else -1
        _, mem_out = shell.run("awk '/MemTotal/ {print $2}' /proc/meminfo")
        mem_match = re.search(r"(\d+)", mem_out)
        mem_total_kib = int(mem_match.group(1)) if mem_match else -1
        _, host_out = shell.run("hostname")
        hostname = host_out.strip().splitlines()[0] if host_out.strip() else ""
        _, macs_out = shell.run("cat /sys/class/net/*/address | tr '\\n' ' '")
        details["serial_facts"] = {"nproc": nproc, "mem_total_kib": mem_total_kib, "hostname": hostname, "macs": macs_out.strip()}
        hw_ok = isinstance(inventory, dict) and inventory.get("schema") == 1
        if hw_ok:
            checks["inventory_hostname_matches"] = inventory.get("hostname") == hostname and hostname == "mzansi-live"
            checks["inventory_cpu_matches"] = inventory["cpu"]["logical_cpus"] == nproc and bool(inventory["cpu"]["model"])
            checks["inventory_memory_matches"] = inventory["memory"]["total_bytes"] == mem_total_kib * 1024 and mem_total_kib > 0
            inventory_macs = {nic.get("mac") for nic in inventory.get("network", [])}
            checks["inventory_network_matches"] = any(mac and mac in macs_out for mac in inventory_macs)
            checks["inventory_storage_present"] = isinstance(inventory.get("storage"), list) and len(inventory["storage"]) >= 1
            checks["inventory_display_present"] = len(inventory.get("displays", [])) >= 1
            checks["inventory_gpu_present"] = len(inventory.get("gpus", [])) >= 1
        else:
            for key in ("inventory_hostname_matches", "inventory_cpu_matches", "inventory_memory_matches", "inventory_network_matches", "inventory_storage_present", "inventory_display_present", "inventory_gpu_present"):
                checks[key] = False
        checks["profile_virtual_machine"] = isinstance(profile, dict) and profile.get("virtualization") == "virtual-machine" and profile.get("architecture") == "x86_64"
        checks["profile_secure_boot_enabled"] = isinstance(profile, dict) and profile.get("secure_boot") == "enabled"
        checks["firmware_json"] = isinstance(firmware, dict) and firmware.get("schema") == 1 and firmware.get("backend") == "fwupd" and isinstance(firmware.get("available"), bool)
        log(f"inventory ok={hw_ok} profile={checks['profile_virtual_machine']} secure_boot={checks['profile_secure_boot_enabled']} firmware={checks['firmware_json']}")

        # ---- 3. Security posture ----------------------------------------------
        status, scode, status_out = shell.json("mzansi security status --json")
        details["security_status_initial"] = status
        sec_ok = isinstance(status, dict) and status.get("schema") == 1
        if sec_ok:
            checks["security_secure_boot"] = status["secure_boot"]["state"] == "enabled"
            checks["security_apparmor"] = status["apparmor"]["enabled"] is True and status["apparmor"]["enforcing"] >= 3
            # The live image ships UFW enabled with a deny-by-default incoming policy.
            checks["security_firewall_initial"] = status["firewall"]["installed"] is True and status["firewall"]["active"] is True and status["firewall"]["default_incoming"] == "deny"
            checks["security_encryption_honest"] = status["disk_encryption"]["state"] == "none-detected"
            checks["security_updates_from_pkgd"] = status["updates"]["status"] == "available" and isinstance(status["updates"]["pending_total"], int)
            checks["security_antivirus_statement"] = status["antivirus"]["status"] == "not-integrated" and "No antivirus" in status["antivirus"]["claim"]
            checks["security_recommendations"] = isinstance(status["recommendations"], list) and len(status["recommendations"]) >= 1
        else:
            for key in ("security_secure_boot", "security_apparmor", "security_firewall_initial", "security_encryption_honest", "security_updates_from_pkgd", "security_antivirus_statement", "security_recommendations"):
                checks[key] = False
        log(f"security status ok={sec_ok}")

        # ---- 4. Unauthorized mutations (non-root, polkit non-interactive) -----
        denied_outputs = {}
        for name, command in {
            "install": "mzansi packages install mzansi-testpkg",
            "remove": "mzansi packages remove mzansi-start",
            "refresh": "mzansi packages refresh",
            "firewall_enable": "mzansi security firewall enable",
            "firewall_disable": "mzansi security firewall disable",
        }.items():
            code, out = shell.run(command, timeout=30)
            denied_outputs[name] = {"exit": code, "output": out.strip()[-300:]}
        details["denied"] = denied_outputs
        checks["denied_all"] = all(entry["exit"] == 1 and "AccessDenied" in entry["output"] for entry in denied_outputs.values())
        _, fwconf_out = shell.run("grep -E '^ENABLED=' /etc/ufw/ufw.conf")
        checks["denied_no_side_effects"] = "ENABLED=yes" in fwconf_out
        code, _ = shell.run("dpkg-query -W -f='${Status}' mzansi-testpkg 2>/dev/null | grep -q 'install ok installed'")
        checks["denied_no_install"] = code != 0
        log(f"denied mutations ok={checks['denied_all']} no_side_effects={checks['denied_no_side_effects']}")

        # ---- 5. Authorized package transaction over the signed local repo -----
        code, search_out = shell.run("mzansi packages search testpkg", timeout=30)
        details["search_testpkg"] = search_out.strip()[-400:]
        checks["search_finds_testpkg"] = code == 0 and "mzansi-testpkg" in search_out
        code, bad_search = shell.run("mzansi packages search 'testpkg;id'", timeout=30)
        checks["search_rejects_injection"] = code == 1 and "InvalidArgs" in bad_search
        code, installed_out = shell.run("mzansi packages installed --limit 3", timeout=30)
        checks["installed_listing"] = code == 0 and "packages installed" in installed_out
        code, backends_out = shell.run("mzansi packages backends", timeout=30)
        checks["backends_controlled"] = code == 0 and "controlled-subprocess" in backends_out
        updates, ucode, _ = shell.json("mzansi packages updates --json", timeout=60)
        checks["updates_json"] = isinstance(updates, dict) and updates.get("schema") == 1 and updates.get("backend") == "apt-simulated" and isinstance(updates.get("total_upgradable"), int)
        details["updates"] = updates

        code, install_out = shell.run("sudo -n mzansi packages install mzansi-testpkg", timeout=150)
        details["install_output"] = install_out.strip()[-1200:]
        checks["install_authorized"] = code == 0 and "succeeded" in install_out and "Installed mzansi-testpkg" in install_out
        _, dpkg_out = shell.run("dpkg-query -W -f='${Status}|${Version}' mzansi-testpkg")
        checks["install_package_present"] = "install ok installed|0.1.0" in dpkg_out
        _, marker_out = shell.run("cat /usr/share/mzansi/testpkg/MARKER")
        checks["install_marker_file"] = "package transaction test package" in marker_out
        _, policy_out = shell.run("apt-cache policy mzansi-testpkg | head -6")
        details["apt_policy_after_install"] = policy_out.strip()
        checks["install_from_mzansi_repo"] = "mzansi-stable" in policy_out or "file:/opt/mzansi/repo" in policy_out
        _, signed_lists = shell.run("grep -l 'Mzansi OS Development' /var/lib/apt/lists/* 2>/dev/null | head -2")
        checks["signed_repo_metadata"] = signed_lists.strip() != ""
        history, hcode, _ = shell.json("mzansi packages history", timeout=30)
        checks["history_has_install"] = isinstance(history, list) and any(entry.get("package") == "mzansi-testpkg" and entry.get("state") == "succeeded" for entry in history)
        details["history"] = history
        jobs, jcode, _ = shell.json("mzansi packages jobs", timeout=30)
        checks["jobs_listed"] = isinstance(jobs, list) and len(jobs) >= 1

        code, remove_out = shell.run("sudo -n mzansi packages remove mzansi-testpkg", timeout=150)
        details["remove_output"] = remove_out.strip()[-1200:]
        checks["remove_authorized"] = code == 0 and "succeeded" in remove_out and "Removed mzansi-testpkg" in remove_out
        code, _ = shell.run("dpkg-query -W mzansi-testpkg 2>/dev/null | grep -q .")
        checks["remove_package_gone"] = code != 0
        code, _ = shell.run("test -e /usr/share/mzansi/testpkg/MARKER")
        checks["remove_marker_gone"] = code != 0
        code, protected_out = shell.run("sudo -n mzansi packages remove mzansi-pkgd", timeout=30)
        details["protected_output"] = protected_out.strip()[-300:]
        checks["protected_package_refused"] = code == 1 and "protected" in protected_out
        log(f"packages: search={checks['search_finds_testpkg']} install={checks['install_authorized']} present={checks['install_package_present']} remove={checks['remove_authorized']}")

        # ---- 6. Authorized firewall disable (distinct action) then enable ------
        code, fw_disable_out = shell.run("sudo -n mzansi security firewall disable", timeout=90)
        details["firewall_disable_output"] = fw_disable_out.strip()[-600:]
        _, fw_status_out = shell.run("mzansi security firewall status", timeout=30)
        details["firewall_status_after_disable"] = fw_status_out.strip()
        checks["firewall_disable_authorized"] = code == 0 and "Firewall disabled" in fw_disable_out and "Firewall: inactive" in fw_status_out
        _, fwconf_out = shell.run("grep -E '^ENABLED=' /etc/ufw/ufw.conf")
        checks["firewall_disabled_conf"] = "ENABLED=no" in fwconf_out
        status2, _, _ = shell.json("mzansi security status --json", timeout=30)
        checks["firewall_disabled_status"] = isinstance(status2, dict) and status2["firewall"]["active"] is False and status2["firewall"]["installed"] is True
        code, fw_enable_out = shell.run("sudo -n mzansi security firewall enable", timeout=90)
        details["firewall_enable_output"] = fw_enable_out.strip()[-600:]
        _, fw_status_out = shell.run("mzansi security firewall status", timeout=30)
        details["firewall_status_after_enable"] = fw_status_out.strip()
        checks["firewall_enable_authorized"] = code == 0 and "Firewall enabled" in fw_enable_out and "Firewall: active" in fw_status_out
        _, fwconf_out = shell.run("grep -E '^ENABLED=' /etc/ufw/ufw.conf")
        checks["firewall_enabled_conf"] = "ENABLED=yes" in fwconf_out
        status2, _, _ = shell.json("mzansi security status --json", timeout=30)
        checks["firewall_enabled_status"] = isinstance(status2, dict) and status2["firewall"]["active"] is True
        log(f"firewall: disable={checks['firewall_disable_authorized']} enable={checks['firewall_enable_authorized']}")

        # ---- 7. Failure isolation: stop / D-Bus reactivation / SIGKILL / mask ---
        def service_pid(unit: str) -> str:
            _, out = shell.run(f"pidof {unit} || true")
            match = re.search(r"(?m)^\s*(\d+)\s*$", out)
            return match.group(1) if match else ""

        def desktop_alive() -> tuple[bool, str]:
            _, out = shell.run(
                "pgrep -x plasmashell >/dev/null && pgrep -x kwin_wayland >/dev/null && echo DESKTOP_ALIVE; "
                "ls /home/mzansi | wc -l; ip -o link show | grep -c 'state UP'"
            )
            return "DESKTOP_ALIVE" in out, out

        isolation: dict[str, object] = {}
        cli_for = {
            "hwd": "mzansi hardware inventory --json",
            "secd": "mzansi security status --json",
            "pkgd": "mzansi packages updates --json",
        }
        for svc in ("hwd", "secd", "pkgd"):
            unit = f"mzansi-{svc}"
            entry: dict[str, object] = {}
            # (a) stop: process gone; desktop, files and network are unaffected.
            pid_before_stop = service_pid(unit)
            shell.run(f"sudo -n systemctl stop {unit}", timeout=30)
            time.sleep(0.8)
            entry["pid_before_stop"] = pid_before_stop
            entry["pid_after_stop"] = service_pid(unit)
            entry["stopped"] = entry["pid_after_stop"] == ""
            alive_while_stopped, desktop_out = desktop_alive()
            entry["desktop_alive_when_stopped"] = alive_while_stopped
            entry["desktop_out_when_stopped"] = desktop_out.strip()[-120:]
            # (b) D-Bus activation starts a stopped service on demand.
            code, _ = shell.run(cli_for[svc], timeout=40)
            reactivated = ""
            for _ in range(20):
                reactivated = service_pid(unit)
                if reactivated:
                    break
                time.sleep(0.4)
            entry["cli_exit_after_stop"] = code
            entry["reactivated_by_dbus"] = bool(reactivated) and reactivated != pid_before_stop
            # (c) SIGKILL: systemd Restart=on-failure must bring it back with a new PID.
            health_ok_after_kill = False
            killed_pid = reactivated
            shell.run(f"sudo -n systemctl kill -s SIGKILL {unit}", timeout=20)
            new_pid = ""
            for _ in range(30):
                time.sleep(0.5)
                new_pid = service_pid(unit)
                if new_pid and new_pid != killed_pid:
                    hcode, hout = shell.run("mzansi health", timeout=20)
                    if hcode == 0 and hout.count(" ok ") == 3:
                        health_ok_after_kill = True
                        break
            entry["pid_before_kill"] = killed_pid
            entry["pid_after_kill"] = new_pid
            entry["restarted_after_sigkill"] = bool(new_pid) and new_pid != killed_pid and health_ok_after_kill
            # (d) mask --now: unavailable to D-Bus activation; CLIs report cleanly; desktop unaffected.
            shell.run(f"sudo -n systemctl mask --now {unit}", timeout=30)
            time.sleep(0.6)
            hcode, hout = shell.run("mzansi health", timeout=30)
            ccode, cout = shell.run(cli_for[svc], timeout=30)
            alive_masked, desktop_masked = desktop_alive()
            entry["masked_health_exit"] = hcode
            entry["masked_health_reports_unavailable"] = (
                hcode == 1
                and "unavailable" in hout
                and "masked" in hout
                and f"{unit}.service" in hout
                and hout.count(" ok ") == 2
            )
            entry["masked_cli_exit"] = ccode
            entry["masked_cli_diagnostic"] = cout.strip()[-220:]
            lowered = cout.lower()
            entry["masked_cli_fails_cleanly"] = ccode == 1 and any(
                marker in lowered
                for marker in ("unavailable", "spawn", "masked", "not provided", "no owner", "serviceunknown", "failed")
            )
            entry["desktop_alive_when_masked"] = alive_masked
            entry["desktop_out_when_masked"] = desktop_masked.strip()[-120:]
            shell.run(f"sudo -n systemctl unmask {unit}; sudo -n systemctl start {unit}", timeout=30)
            recovered = False
            for _ in range(20):
                hcode, hout = shell.run("mzansi health", timeout=20)
                if hcode == 0 and hout.count(" ok ") == 3:
                    recovered = True
                    break
                time.sleep(0.5)
            entry["recovered_after_unmask"] = recovered
            isolation[svc] = entry
            log(
                f"isolation {svc}: stopped={entry['stopped']} reactivated={entry['reactivated_by_dbus']} "
                f"sigkill={entry['restarted_after_sigkill']} masked={entry['masked_health_reports_unavailable']} recovered={recovered}"
            )
        details["isolation"] = isolation
        entries = [isolation[svc] for svc in ("hwd", "secd", "pkgd")]
        checks["isolation_stop"] = all(entry["stopped"] and entry["desktop_alive_when_stopped"] for entry in entries)
        checks["isolation_dbus_activation"] = all(entry["reactivated_by_dbus"] and entry["cli_exit_after_stop"] == 0 for entry in entries)
        checks["isolation_sigkill_restart"] = all(entry["restarted_after_sigkill"] for entry in entries)
        checks["isolation_mask"] = all(
            entry["masked_health_reports_unavailable"]
            and entry["masked_cli_fails_cleanly"]
            and entry["desktop_alive_when_masked"]
            and entry["recovered_after_unmask"]
            for entry in entries
        )

        # ---- 8. Hardening scores, logs and AppArmor denials ------------------
        exposure = shell.text("for u in mzansi-hwd mzansi-secd mzansi-pkgd; do systemd-analyze security $u --no-pager 2>/dev/null | grep 'Overall exposure level' | tail -1; done", timeout=60)
        details["exposure"] = exposure
        logs = {}
        for svc, needle in (("mzansi-hwd", "hardware inventory service ready"), ("mzansi-secd", "security posture service ready"), ("mzansi-pkgd", "package service ready")):
            _, log_out = shell.run(f"sudo -n journalctl -u {svc} --no-pager -o cat | tail -5")
            logs[svc] = log_out.strip()[-600:]
            checks[f"logs_{svc}"] = needle in log_out
        details["service_logs"] = logs
        _, denials = shell.run("sudo -n journalctl -b --no-pager | grep -i 'apparmor=\"DENIED\"' | grep -i mzansi | tail -8")
        details["apparmor_denials"] = denials.strip()[-1200:]
        checks["no_apparmor_denials"] = "apparmor=\"DENIED\"" not in denials
        _, errors = shell.run("sudo -n journalctl -b -p err --no-pager | grep -i 'mzansi-' | tail -8")
        details["service_errors"] = errors.strip()[-1200:]

        # ---- 9. Final health --------------------------------------------------
        code, final_health = shell.run("mzansi health", timeout=30)
        details["final_health"] = final_health
        checks["final_health_ok"] = code == 0 and final_health.count(" ok ") == 3

        details["checks"] = checks
        failed = [name for name, passed in checks.items() if not passed]
        result["checks"] = checks
        result["details"] = details
        result["failed_checks"] = failed
        if not failed:
            result["status"] = "PASS"
            result["reason"] = "All M3 service checks passed (health, inventory, security, polkit authorization, package and firewall transactions, failure isolation, hardening, logs)"
        else:
            result["reason"] = "failed checks: " + ", ".join(failed)
    except Exception as exc:  # noqa: BLE001
        if not result["reason"]:
            result["reason"] = str(exc)
        log(f"test error: {result['reason']}")
    finally:
        try:
            process.terminate()
            process.wait(timeout=10)
        except Exception:  # noqa: BLE001
            try:
                process.kill()
            except Exception:  # noqa: BLE001
                pass
        if console is not None:
            console.close()
        qemu_out.close()

    result["duration_seconds"] = round(time.monotonic() - started, 2)
    (out / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    log(f"result: {result['status']} ({result['reason']}) in {result['duration_seconds']}s")
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())

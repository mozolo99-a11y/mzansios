#!/usr/bin/env python3
"""Mzansi OS Milestone 1 AMD64 development image builder.

This is the direct casper + squashfs + GRUB + xorriso pipeline described as the
fallback in ADR-0006. It builds a live image from a pinned Ubuntu 26.04 archive
snapshot, a signed local Mzansi test repository and the files in this repository.

It is intended to run as root inside the Ubuntu 26.04 WSL2 builder (Linux only).
Final artifacts are written to an out-of-tree directory; the repository is not
modified by a build.
"""

from __future__ import annotations

import argparse
import contextlib
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Iterable

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_ENV_FILE = REPO_ROOT / "image" / "m1" / "build.env"
DEFAULT_PACKAGES_FILE = REPO_ROOT / "image" / "m1" / "packages.list"
UBUNTU_KEYRING = Path("/usr/share/keyrings/ubuntu-archive-keyring.gpg")


class BuildError(RuntimeError):
    """A build step failed."""


def log(message: str) -> None:
    now = dt.datetime.now(dt.timezone.utc).strftime("%H:%M:%S")
    print(f"[{now}] {message}", flush=True)


def load_env_file(path: Path) -> dict[str, str]:
    values: dict[str, str] = {}
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        if "=" not in line:
            raise BuildError(f"invalid line in {path}: {raw_line!r}")
        key, value = line.split("=", 1)
        values[key.strip()] = value.strip().strip('"').strip("'")
    return values


def load_package_list(path: Path) -> list[str]:
    packages: list[str] = []
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.split("#", 1)[0].strip()
        if line:
            packages.append(line)
    if not packages:
        raise BuildError(f"package list is empty: {path}")
    return packages


def capture(cmd: list[str], *, cwd: Path | None = None, env: dict[str, str] | None = None) -> str:
    result = subprocess.run(
        cmd,
        cwd=str(cwd) if cwd else None,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise BuildError(f"command failed ({result.returncode}): {' '.join(cmd)}\n{result.stdout[-4000:]}")
    return result.stdout


def command_version(cmd: list[str]) -> str:
    try:
        result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False, timeout=30)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return f"unavailable ({exc})"
    first_line = result.stdout.strip().splitlines()[0] if result.stdout.strip() else "no output"
    return first_line.strip()


def git_commit() -> str:
    try:
        result = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "rev-parse", "HEAD"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            check=False,
            timeout=10,
        )
    except (OSError, subprocess.TimeoutExpired):
        return "uncommitted"
    commit = result.stdout.strip()
    return commit if result.returncode == 0 and commit else "uncommitted"


class Builder:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.env = load_env_file(args.env_file)
        self.packages = load_package_list(args.packages_file)
        self.build_root = Path(args.build_root or self.env["MZANSI_BUILD_ROOT_DEFAULT"]).resolve()
        self.rootfs = self.build_root / "rootfs"
        self.repo_dir = self.build_root / "repo"
        self.repo_work = self.build_root / "repo-work"
        self.work_dir = self.build_root / "work"
        self.logs_dir = self.build_root / "logs"
        self.iso_dir = self.build_root / "iso"
        self.out_dir = Path(args.out_dir).resolve() if args.out_dir else self.build_root / "out"
        self.version = self.env["MZANSI_VERSION"]
        self.version_id = self.env["MZANSI_VERSION_ID"]
        self.edition = self.env["MZANSI_EDITION"]
        self.arch = self.env["MZANSI_ARCH"]
        self.series = self.env["MZANSI_UBUNTU_SERIES"]
        self.snapshot = self.env["MZANSI_UBUNTU_SNAPSHOT"]
        self.mirror = self.env["MZANSI_UBUNTU_MIRROR"]
        self.ubuntu_components = self.env["MZANSI_UBUNTU_COMPONENTS"]
        self.repo_suite = self.env["MZANSI_REPO_SUITE"]
        self.repo_component = self.env["MZANSI_REPO_COMPONENT"]
        self.build_time = dt.datetime.now(dt.timezone.utc)
        self.build_date = self.build_time.strftime("%Y-%m-%dT%H:%M:%SZ")
        self.date_compact = self.build_time.strftime("%Y%m%d")
        self.source_commit = git_commit()
        self.iso_name = f"Mzansi-OS-{self.version}-dev.{self.date_compact}-{self.arch}.iso"
        self.iso_path = self.out_dir / self.iso_name
        self.manifest_entries: list[tuple[str, str, str]] = []
        self.step_log_counter = 0

    # ------------------------------------------------------------------ logging

    def step_log(self) -> Path:
        self.step_log_counter += 1
        return self.logs_dir / f"{self.step_log_counter:02d}-{self.current_step}.log"

    def run_logged(
        self,
        step: str,
        cmd: list[str],
        *,
        cwd: Path | None = None,
        env: dict[str, str] | None = None,
        tail_on_failure: int = 60,
    ) -> None:
        self.current_step = step
        self.logs_dir.mkdir(parents=True, exist_ok=True)
        log_path = self.step_log()
        log(f"{step}: {' '.join(cmd)}")
        with log_path.open("wb") as log_file:
            result = subprocess.run(
                cmd,
                cwd=str(cwd) if cwd else None,
                env=env,
                stdout=log_file,
                stderr=subprocess.STDOUT,
                check=False,
            )
        if result.returncode != 0:
            tail = log_path.read_text(encoding="utf-8", errors="replace").splitlines()[-tail_on_failure:]
            raise BuildError(
                f"step '{step}' failed with exit code {result.returncode}; log: {log_path}\n" + "\n".join(tail)
            )
        log(f"{step}: done (log: {log_path})")

    # ------------------------------------------------------------- chroot helpers

    @contextlib.contextmanager
    def chroot_mounts(self):
        mounted: list[Path] = []

        def bind(source: str, target: Path, fstype: str | None = None) -> None:
            target.mkdir(parents=True, exist_ok=True)
            if fstype:
                cmd = ["mount", "-t", fstype, source, str(target)]
            else:
                cmd = ["mount", "--bind", source, str(target)]
            result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
            if result.returncode != 0:
                raise BuildError(f"mount failed: {' '.join(cmd)}: {result.stdout.strip()}")
            mounted.append(target)

        try:
            bind("/proc", self.rootfs / "proc")
            bind("/sys", self.rootfs / "sys")
            bind("/dev", self.rootfs / "dev")
            bind("/dev/pts", self.rootfs / "dev/pts")
            bind("tmpfs", self.rootfs / "run", fstype="tmpfs")
            yield
        finally:
            for target in reversed(mounted):
                subprocess.run(["umount", "-l", str(target)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)

    def chroot_cmd(self, cmd: list[str], **extra_env: str) -> list[str]:
        prefix = [
            "chroot",
            str(self.rootfs),
            "/usr/bin/env",
            "-i",
            "HOME=/root",
            "PATH=/usr/sbin:/usr/bin:/sbin:/bin",
            "DEBIAN_FRONTEND=noninteractive",
            "LC_ALL=C",
            "LANG=C",
            "APT_LISTCHANGES_FRONTEND=none",
        ]
        prefix.extend(f"{key}={value}" for key, value in extra_env.items())
        return prefix + cmd

    def chroot_run(self, step: str, cmd: list[str], **extra_env: str) -> None:
        self.run_logged(step, self.chroot_cmd(cmd, **extra_env))

    def chroot_capture(self, cmd: list[str]) -> str:
        return capture(self.chroot_cmd(cmd))

    # --------------------------------------------------------------- validations

    def validate(self) -> None:
        if os.geteuid() != 0:
            raise BuildError("build_image.py must run as root inside the Linux builder")
        if self.arch != "amd64":
            raise BuildError("Milestone 1 builder only supports amd64")
        required_commands = [
            "debootstrap",
            "chroot",
            "mount",
            "umount",
            "mksquashfs",
            "xorriso",
            "grub-mkimage",
            "mkfs.vfat",
            "mmd",
            "mcopy",
            "apt-ftparchive",
        ]
        missing = [name for name in required_commands if shutil.which(name) is None]
        if missing:
            raise BuildError(f"missing build commands: {', '.join(missing)}")
        if not self.repo_dir.is_dir():
            raise BuildError(f"development repository not found: {self.repo_dir} (run scripts/build/dev-repo.sh first)")
        in_release = self.repo_dir / "dists" / self.repo_suite / "InRelease"
        if not in_release.is_file():
            raise BuildError(f"signed repository metadata missing: {in_release}")
        if not UBUNTU_KEYRING.is_file():
            raise BuildError(f"Ubuntu archive keyring not found: {UBUNTU_KEYRING}")
        for package in ("mzansi-release", "mzansi-theme"):
            matches = list(self.repo_dir.glob(f"pool/main/*/{package}/{package}_*.deb"))
            if not matches:
                raise BuildError(f"package {package} not found in {self.repo_dir}/pool")
        log(f"validated inputs: version={self.version} arch={self.arch} snapshot={self.snapshot} commit={self.source_commit[:12]}")
        log(f"repository: {self.repo_dir}")

    # --------------------------------------------------------------- rootfs build

    def write_ubuntu_sources(self) -> None:
        sources = self.rootfs / "etc" / "apt" / "sources.list"
        sources.parent.mkdir(parents=True, exist_ok=True)
        lines = ["# Pinned Ubuntu archive snapshot for Mzansi OS builds."]
        for pocket in (self.series, f"{self.series}-updates", f"{self.series}-security"):
            lines.append(f"deb {self.mirror} {pocket} {self.ubuntu_components}")
        sources.write_text("\n".join(lines) + "\n", encoding="utf-8")
        # Remove debootstrap's deb822 source files to avoid duplicate/current-archive entries.
        for extra in (self.rootfs / "etc" / "apt" / "sources.list.d").glob("*.sources"):
            extra.unlink(missing_ok=True)
        for extra in (self.rootfs / "etc" / "apt" / "sources.list.d").glob("*.list"):
            extra.unlink(missing_ok=True)

    def copy_mzansi_repo(self) -> None:
        destination = self.rootfs / "opt" / "mzansi" / "repo"
        if destination.exists():
            shutil.rmtree(destination)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(self.repo_dir, destination, symlinks=False)
        # Install the public keyring and APT source before apt-get update. These
        # paths match what the mzansi-release package ships, so package
        # installation later simply replaces identical files.
        keyring = self.repo_work / "mzansi-archive-keyring.gpg"
        if not keyring.is_file():
            keyring = self.repo_dir / "mzansi-archive-keyring.gpg"
        if not keyring.is_file():
            raise BuildError("public development archive keyring not found")
        target_keyring = self.rootfs / "usr" / "share" / "keyrings" / "mzansi-archive-keyring.gpg"
        target_keyring.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(keyring, target_keyring)
        target_keyring.chmod(0o644)
        source_template = REPO_ROOT / "packaging" / "mzansi-release" / "rootfs" / "etc" / "apt" / "sources.list.d" / "mzansi.sources"
        target_source = self.rootfs / "etc" / "apt" / "sources.list.d" / "mzansi.sources"
        target_source.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source_template, target_source)
        target_source.chmod(0o644)

    def debootstrap(self) -> None:
        log("=== Stage: debootstrap pinned Ubuntu snapshot ===")
        self.rootfs.mkdir(parents=True, exist_ok=True)
        cmd = [
            "debootstrap",
            "--arch=amd64",
            "--variant=minbase",
            "--keyring",
            str(UBUNTU_KEYRING),
            "--components=main,universe,restricted,multiverse",
            self.series,
            str(self.rootfs),
            self.mirror,
        ]
        self.run_logged("debootstrap", cmd, tail_on_failure=80)
        self.write_ubuntu_sources()
        self.copy_mzansi_repo()

    def install_packages(self) -> None:
        log("=== Stage: install Mzansi OS package seed from pinned snapshot + signed local repo ===")
        # A cleaned rootfs has /etc/resolv.conf pointing at systemd-resolved's
        # runtime stub, which is not running inside the chroot. Temporarily
        # install a working resolver and restore the symlink afterwards.
        resolv_conf = self.rootfs / "etc" / "resolv.conf"
        restore_symlink: str | None = None
        if resolv_conf.is_symlink():
            restore_symlink = os.readlink(resolv_conf)
            resolv_conf.unlink()
            host_resolv = Path("/etc/resolv.conf")
            try:
                shutil.copy2(host_resolv, resolv_conf)
            except OSError:
                resolv_conf.write_text("nameserver 1.1.1.1\nnameserver 9.9.9.9\n", encoding="utf-8")
            if not resolv_conf.read_text(encoding="utf-8").strip():
                resolv_conf.write_text("nameserver 1.1.1.1\nnameserver 9.9.9.9\n", encoding="utf-8")

        policy = self.rootfs / "usr" / "sbin" / "policy-rc.d"
        policy.write_text("#!/bin/sh\nexit 101\n", encoding="utf-8")
        policy.chmod(0o755)
        try:
            with self.chroot_mounts():
                self.chroot_run("apt-update", ["apt-get", "update"])
                base_packages = [p for p in self.packages if not p.startswith("mzansi-")]
                mzansi_packages: list[str] = []
                for package in [*self.packages, "mzansi-release", "mzansi-theme"]:
                    if package.startswith("mzansi-") and package not in mzansi_packages:
                        mzansi_packages.append(package)
                common_options = [
                    "install",
                    "-y",
                    "--no-install-recommends",
                    "-o",
                    "Dpkg::Options::=--force-confdef",
                    "-o",
                    "Dpkg::Options::=--force-confold",
                    "-o",
                    "Acquire::Retries=3",
                ]
                self.run_logged("apt-install", self.chroot_cmd(["apt-get", *common_options, *base_packages]), tail_on_failure=100)
                if mzansi_packages:
                    # Always install and then reinstall the Mzansi-built packages:
                    # development rebuilds reuse the same package version, so APT
                    # would otherwise keep an older locally built .deb in place.
                    self.run_logged(
                        "apt-install-mzansi",
                        self.chroot_cmd(["apt-get", *common_options, *mzansi_packages]),
                        tail_on_failure=100,
                    )
                    self.run_logged(
                        "apt-install-mzansi-reinstall",
                        self.chroot_cmd(["apt-get", *common_options, "--reinstall", *mzansi_packages]),
                        tail_on_failure=100,
                    )
        finally:
            policy.unlink(missing_ok=True)
            if restore_symlink is not None:
                if resolv_conf.exists() or resolv_conf.is_symlink():
                    resolv_conf.unlink()
                resolv_conf.symlink_to(restore_symlink)

    def refresh_repo_in_rootfs(self) -> None:
        destination = self.rootfs / "opt" / "mzansi" / "repo"
        if destination.exists():
            shutil.rmtree(destination)
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(self.repo_dir, destination, symlinks=False)

    def stage_hooks(self) -> tuple[Path, Path]:
        hooks_dst = self.rootfs / "opt" / "mzansi-build-hooks"
        overlay_dst = self.rootfs / "opt" / "mzansi-build-overlay"
        for destination in (hooks_dst, overlay_dst):
            if destination.exists():
                shutil.rmtree(destination)
        hooks_src = REPO_ROOT / "image" / "m1" / "hooks"
        overlay_src = REPO_ROOT / "image" / "m1" / "overlay"
        hooks_dst.mkdir(parents=True, exist_ok=True)
        overlay_dst.mkdir(parents=True, exist_ok=True)
        for source_file in sorted(hooks_src.rglob("*")):
            if source_file.is_file():
                relative = source_file.relative_to(hooks_src)
                target = hooks_dst / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source_file, target)
                target.chmod(0o755 if source_file.suffix == ".sh" else 0o644)
        if overlay_src.is_dir():
            for source_file in sorted(overlay_src.rglob("*")):
                if source_file.is_file():
                    relative = source_file.relative_to(overlay_src)
                    target = overlay_dst / relative
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(source_file, target)
                    # Source files may come from a Windows filesystem with
                    # synthetic modes; never propagate world-writable bits into
                    # the image. Only live executables are mode 0755.
                    is_executable = relative.as_posix().startswith(("usr/local/sbin/", "usr/local/bin/"))
                    target.chmod(0o755 if is_executable else 0o644)
        return hooks_dst, overlay_dst

    def run_live_hook(self) -> None:
        log("=== Stage: Mzansi live configuration hook ===")
        hooks_dst, overlay_dst = self.stage_hooks()
        try:
            with self.chroot_mounts():
                self.chroot_run(
                    "live-hook",
                    ["/bin/bash", "/opt/mzansi-build-hooks/90-mzansi-live.sh"],
                    MZANSI_VERSION=self.version,
                    MZANSI_VERSION_ID=self.version_id,
                    MZANSI_EDITION=self.edition,
                    MZANSI_ARCH=self.arch,
                    MZANSI_UBUNTU_SERIES=self.series,
                    MZANSI_UBUNTU_SNAPSHOT=self.snapshot,
                    MZANSI_BUILD_DATE=self.build_date,
                    MZANSI_BUILD_HOOKS="/opt/mzansi-build-hooks",
                    MZANSI_BUILD_OVERLAY="/opt/mzansi-build-overlay",
                    MZANSI_REPO_SUITE=self.repo_suite,
                    MZANSI_REPO_COMPONENT=self.repo_component,
                )
        finally:
            for destination in (hooks_dst, overlay_dst):
                if destination.exists():
                    shutil.rmtree(destination)

    def cleanup_rootfs(self) -> None:
        log("=== Stage: clean rootfs for live image ===")
        # Apt caches/lists are not needed in the live rootfs; the signed offline
        # repository remains at /opt/mzansi/repo.
        for relative in ("var/lib/apt/lists", "var/cache/apt/archives", "tmp", "var/tmp"):
            directory = self.rootfs / relative
            if directory.exists():
                for child in directory.iterdir():
                    if child.name == "lock":
                        continue
                    if child.is_dir() and not child.is_symlink():
                        shutil.rmtree(child)
                    else:
                        child.unlink(missing_ok=True)
            else:
                directory.mkdir(parents=True, exist_ok=True)
            if relative in ("tmp", "var/tmp"):
                directory.chmod(0o1777)
            elif relative == "var/cache/apt/archives":
                (directory / "partial").mkdir(exist_ok=True)
                (directory / "partial").chmod(0o700)

        for relative in (
            "usr/sbin/policy-rc.d",
            "opt/mzansi-build-hooks",
            "opt/mzansi-build-overlay",
            "etc/apt/sources.list.d/mzansi-build.sources",
            "var/lib/dbus/machine-id",
            "var/lib/systemd/random-seed",
            "var/log/installer",
        ):
            target = self.rootfs / relative
            if target.is_dir() and not target.is_symlink():
                shutil.rmtree(target)
            elif target.exists() or target.is_symlink():
                target.unlink(missing_ok=True)

        # Clear volatile logs that may contain build-host paths but keep directories.
        for relative in ("var/log/apt", "var/log/aptitude", "var/log/alternatives.log", "var/log/dpkg.log"):
            target = self.rootfs / relative
            if target.is_dir():
                shutil.rmtree(target, ignore_errors=True)
                target.mkdir(parents=True, exist_ok=True)
            elif target.exists():
                target.write_text("", encoding="utf-8")

        machine_id = self.rootfs / "etc" / "machine-id"
        machine_id.write_text("", encoding="utf-8")
        machine_id.chmod(0o444)

        # Use systemd-resolved at runtime; during chroot builds a static file was
        # needed for package downloads.
        resolv_conf = self.rootfs / "etc" / "resolv.conf"
        if resolv_conf.is_symlink() or resolv_conf.exists():
            resolv_conf.unlink()
        resolv_conf.symlink_to("../run/systemd/resolve/stub-resolv.conf")

        self.refresh_repo_in_rootfs()

    def collect_manifest(self) -> None:
        log("=== Stage: collect package manifest ===")
        output = self.chroot_capture(
            ["dpkg-query", "-W", "-f=${Package}\\t${Version}\\t${Architecture}\\n"]
        )
        entries: list[tuple[str, str, str]] = []
        for line in output.splitlines():
            parts = line.split("\t")
            if len(parts) != 3:
                continue
            name, version, arch = (part.strip() for part in parts)
            if name and version:
                entries.append((name, version, arch))
        self.manifest_entries = sorted(set(entries), key=lambda item: (item[0], item[1], item[2]))
        if len(self.manifest_entries) < 50:
            raise BuildError(f"unexpectedly small package manifest ({len(self.manifest_entries)} entries)")
        log(f"manifest contains {len(self.manifest_entries)} packages")

    # --------------------------------------------------------------------- ISO

    def locate_grub_modules(self) -> list[str]:
        module_dir = Path("/usr/lib/grub/i386-pc")
        required = [
            "biosdisk",
            "iso9660",
            "part_gpt",
            "part_msdos",
            "normal",
            "configfile",
            "linux",
            "search",
            "search_fs_file",
            "search_label",
            "echo",
            "test",
        ]
        optional = ["all_video", "video", "video_fb", "vbe", "vga", "gfxterm", "png", "font", "gfxmenu"]
        modules = list(required)
        for name in optional:
            if (module_dir / f"{name}.mod").is_file():
                modules.append(name)
        missing = [name for name in required if not (module_dir / f"{name}.mod").is_file()]
        if missing:
            raise BuildError(f"GRUB i386-pc modules missing: {', '.join(missing)}")
        return modules

    def write_grub_config(self) -> None:
        config = f"""# Mzansi OS {self.version} ({self.edition}) development live image.
set timeout=3
set default=0

# When loaded from the EFI El Torito FAT image, root initially points at that
# image. Locate the ISO filesystem by its marker so kernel, initrd and theme
# paths resolve correctly for both UEFI and BIOS boot.
search --no-floppy --file --set=root /.disk/mzansi-release

insmod all_video
insmod png
if loadfont /boot/grub/fonts/unicode.pf2; then
    insmod gfxterm
    if terminal_output gfxterm; then
        set theme=($root)/boot/grub/themes/mzansi/theme.txt
    fi
fi

menuentry "Start Mzansi OS {self.version} ({self.edition})" {{
    set gfxpayload=keep
    linux /casper/vmlinuz boot=casper quiet splash console=tty0 console=ttyS0,115200n8 ---
    initrd /casper/initrd
}}

menuentry "Start Mzansi OS (safe graphics, debug console)" {{
    set gfxpayload=keep
    linux /casper/vmlinuz boot=casper nomodeset console=tty0 console=ttyS0,115200n8 ---
    initrd /casper/initrd
}}

menuentry "Boot from next volume" {{
    exit 1
}}

menuentry "UEFI firmware settings" {{
    fwsetup
}}
"""
        targets = [
            self.iso_dir / "boot" / "grub" / "grub.cfg",
            self.iso_dir / "EFI" / "BOOT" / "grub.cfg",
            self.iso_dir / "EFI" / "ubuntu" / "grub.cfg",
        ]
        for target in targets:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(config, encoding="utf-8")

    def prepare_iso_tree(self, kernel: Path, initrd: Path) -> None:
        log("=== Stage: prepare ISO tree and boot files ===")
        if self.iso_dir.exists():
            shutil.rmtree(self.iso_dir)
        for relative in (
            "casper",
            "boot/grub/fonts",
            "boot/grub/themes/mzansi",
            "boot/grub/i386-pc",
            "EFI/BOOT",
            "EFI/ubuntu",
            ".disk",
        ):
            (self.iso_dir / relative).mkdir(parents=True, exist_ok=True)

        theme_source = self.rootfs / "usr" / "share" / "grub" / "themes" / "mzansi"
        if not (theme_source / "theme.txt").is_file():
            raise BuildError(f"GRUB theme files missing in rootfs: {theme_source}")
        shutil.copytree(theme_source, self.iso_dir / "boot" / "grub" / "themes" / "mzansi", dirs_exist_ok=True)
        font_source = Path("/usr/share/grub/unicode.pf2")
        if font_source.is_file():
            shutil.copy2(font_source, self.iso_dir / "boot" / "grub" / "fonts" / "unicode.pf2")

        shutil.copy2(kernel, self.iso_dir / "casper" / "vmlinuz")
        shutil.copy2(initrd, self.iso_dir / "casper" / "initrd")
        (self.iso_dir / "casper" / "vmlinuz").chmod(0o644)
        (self.iso_dir / "casper" / "initrd").chmod(0o644)
        self.write_grub_config()

        info = f"Mzansi OS {self.version} ({self.edition}) - {self.arch} - {self.date_compact}"
        (self.iso_dir / ".disk" / "info").write_text(info + "\n", encoding="utf-8")
        disk_meta = [
            f"PROJECT=Mzansi OS",
            f"VERSION={self.version}",
            f"EDITION={self.edition}",
            f"ARCH={self.arch}",
            f"BUILD_DATE={self.build_date}",
            f"UBUNTU_SERIES={self.series}",
            f"UBUNTU_SNAPSHOT={self.snapshot}",
        ]
        (self.iso_dir / ".disk" / "mzansi-release").write_text("\n".join(disk_meta) + "\n", encoding="utf-8")

        # UEFI Secure Boot chain: Canonical-signed shim -> Canonical-signed GRUB.
        shim_candidates = [Path("/usr/lib/shim/shimx64.efi.signed"), Path("/usr/lib/shim/shimx64.efi.signed.latest")]
        shim = next((path for path in shim_candidates if path.is_file()), None)
        signed_grub = Path("/usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed")
        if shim is None or not signed_grub.is_file():
            raise BuildError("signed shim/GRUB EFI binaries not found; install shim-signed and grub-efi-amd64-signed")
        shutil.copy2(shim, self.iso_dir / "EFI" / "BOOT" / "BOOTX64.EFI")
        for relative in ("EFI/BOOT/grubx64.efi", "EFI/ubuntu/grubx64.efi"):
            shutil.copy2(signed_grub, self.iso_dir / relative)
        # The Canonical-signed GRUB image is modular and uses the prefix
        # /EFI/ubuntu, so its module directory must be reachable at that path
        # for graphics/theme modules (insmod all_video, gfxterm, png, ...).
        shutil.copytree(
            Path("/usr/lib/grub/x86_64-efi"),
            self.iso_dir / "EFI" / "ubuntu" / "x86_64-efi",
            dirs_exist_ok=True,
        )
        mok_manager = Path("/usr/lib/shim/mmx64.efi.signed")
        if mok_manager.is_file():
            shutil.copy2(mok_manager, self.iso_dir / "EFI" / "BOOT" / "mmx64.efi")
            shutil.copy2(mok_manager, self.iso_dir / "EFI" / "ubuntu" / "mmx64.efi")

        # OVMF's El Torito driver expects the UEFI boot image to be a FAT
        # filesystem image, not a bare PE/COFF executable. Build a small FAT16
        # image containing the Canonical-signed shim, GRUB, config copies and
        # the MOK manager. The same files also remain in the ISO9660 tree.
        efi_img = self.iso_dir / "boot" / "grub" / "efi.img"
        with efi_img.open("wb") as handle:
            handle.truncate(16 * 1024 * 1024)
        self.run_logged("mkfs-vfat-efi", ["mkfs.vfat", "-F", "16", "-n", "MZANSIEFI", str(efi_img)], tail_on_failure=20)
        efi_directories = ["::/EFI", "::/EFI/BOOT", "::/EFI/ubuntu", "::/boot", "::/boot/grub"]
        for directory in efi_directories:
            capture(["mmd", "-i", str(efi_img), directory])
        efi_content: list[tuple[str, Path]] = [
            ("EFI/BOOT/BOOTX64.EFI", shim),
            ("EFI/BOOT/grubx64.efi", signed_grub),
            ("EFI/ubuntu/grubx64.efi", signed_grub),
            ("EFI/BOOT/grub.cfg", self.iso_dir / "EFI" / "BOOT" / "grub.cfg"),
            ("EFI/ubuntu/grub.cfg", self.iso_dir / "EFI" / "ubuntu" / "grub.cfg"),
            ("boot/grub/grub.cfg", self.iso_dir / "boot" / "grub" / "grub.cfg"),
        ]
        if mok_manager.is_file():
            efi_content.append(("EFI/BOOT/mmx64.efi", mok_manager))
            efi_content.append(("EFI/ubuntu/mmx64.efi", mok_manager))
        for destination, source in efi_content:
            capture(["mcopy", "-i", str(efi_img), str(source), f"::{destination}"])
        efi_img.chmod(0o644)
        log(f"built UEFI El Torito FAT image: {efi_img.name} ({efi_img.stat().st_size} bytes)")

        # BIOS El Torito GRUB core image with an embedded early config that
        # searches for the ISO marker and loads /boot/grub/grub.cfg.
        early_config = self.work_dir / "grub-early.cfg"
        early_config.write_text(
            "search --no-floppy --file --set=root /.disk/mzansi-release\n"
            "set prefix=($root)/boot/grub\n"
            "configfile ($root)/boot/grub/grub.cfg\n",
            encoding="utf-8",
        )
        modules = self.locate_grub_modules()
        efi_img = self.iso_dir / "boot" / "grub" / "i386-pc" / "eltorito.img"
        self.run_logged(
            "grub-mkimage-bios",
            [
                "grub-mkimage",
                "-O",
                "i386-pc-eltorito",
                "-o",
                str(efi_img),
                "-p",
                "/boot/grub",
                "-c",
                str(early_config),
                "-d",
                "/usr/lib/grub/i386-pc",
                *modules,
            ],
        )

    def find_kernel_and_initrd(self) -> tuple[Path, Path]:
        kernels = sorted(
            (path for path in (self.rootfs / "boot").glob("vmlinuz-*") if path.is_file()),
            key=lambda path: path.stat().st_mtime,
            reverse=True,
        )
        if not kernels:
            raise BuildError("no kernel image found under rootfs/boot/vmlinuz-*")
        kernel = kernels[0]
        version_suffix = kernel.name.removeprefix("vmlinuz-")
        initrd = self.rootfs / "boot" / f"initrd.img-{version_suffix}"
        if not initrd.is_file():
            raise BuildError(f"initrd for {kernel.name} not found at {initrd}")
        return kernel, initrd

    def write_squashfs_and_metadata(self) -> None:
        log("=== Stage: build squashfs root filesystem ===")
        squashfs = self.iso_dir / "casper" / "filesystem.squashfs"
        processors = str(max(1, min(os.cpu_count() or 1, 4)))
        self.run_logged(
            "mksquashfs",
            [
                "mksquashfs",
                str(self.rootfs),
                str(squashfs),
                "-noappend",
                "-comp",
                "zstd",
                "-Xcompression-level",
                "15",
                "-b",
                "1M",
                "-processors",
                processors,
                "-no-progress",
            ],
            tail_on_failure=30,
        )
        squashfs.chmod(0o644)

        size_bytes = int(capture(["du", "-sx", "--block-size=1", str(self.rootfs)]).split()[0])
        (self.iso_dir / "casper" / "filesystem.size").write_text(f"{size_bytes}\n", encoding="utf-8")
        manifest_lines = [f"{name}\t{version}" for name, version, _arch in self.manifest_entries]
        (self.iso_dir / "casper" / "filesystem.manifest").write_text("\n".join(manifest_lines) + "\n", encoding="utf-8")

        log(
            f"kernel: {self.kernel_name}; initrd: {self.initrd_name}; "
            f"squashfs: {squashfs.stat().st_size} bytes; rootfs.size={size_bytes}"
        )

    def write_iso_md5sums(self) -> None:
        """Write /md5sum.txt for casper-md5check.

        The list covers every file in the ISO tree at this point. xorriso may
        add its own boot catalog afterwards; casper-md5check only verifies
        files listed here.
        """
        log("=== Stage: write ISO md5sum manifest for casper-md5check ===")
        lines: list[str] = []
        files = sorted(
            path for path in self.iso_dir.rglob("*") if path.is_file() and path.name != "md5sum.txt"
        )
        for path in files:
            digest = hashlib.md5(usedforsecurity=False)
            with path.open("rb") as handle:
                for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                    digest.update(chunk)
            relative = path.relative_to(self.iso_dir).as_posix()
            lines.append(f"{digest.hexdigest()}  {relative}")
        (self.iso_dir / "md5sum.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
        log(f"md5sum.txt covers {len(lines)} ISO files")

    def build_iso(self) -> None:
        log("=== Stage: master hybrid BIOS/UEFI ISO with xorriso ===")
        self.out_dir.mkdir(parents=True, exist_ok=True)
        self.iso_path.unlink(missing_ok=True)
        grub_mbr = Path("/usr/lib/grub/i386-pc/boot_hybrid.img")
        if not grub_mbr.is_file():
            raise BuildError(f"GRUB hybrid MBR image not found: {grub_mbr}")
        cmd = [
            "xorriso",
            "-as",
            "mkisofs",
            "-r",
            "-V",
            "MZANSI_OS",
            "-J",
            "-joliet-long",
            "-l",
            "-iso-level",
            "3",
            "--grub2-mbr",
            str(grub_mbr),
            "-c",
            "boot/boot.cat",
            "-b",
            "boot/grub/i386-pc/eltorito.img",
            "-no-emul-boot",
            "-boot-load-size",
            "4",
            "-boot-info-table",
            "--grub2-boot-info",
            "-eltorito-alt-boot",
            "-eltorito-platform",
            "efi",
            "-e",
            "boot/grub/efi.img",
            "-no-emul-boot",
            "-isohybrid-gpt-basdat",
            "-o",
            str(self.iso_path),
            str(self.iso_dir),
        ]
        self.run_logged("xorriso", cmd, tail_on_failure=40)
        if not self.iso_path.is_file() or self.iso_path.stat().st_size < 100 * 1024 * 1024:
            raise BuildError(f"ISO output missing or implausibly small: {self.iso_path}")

    # ------------------------------------------------------------------ outputs

    def sha256_file(self, path: Path) -> str:
        digest = hashlib.sha256()
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
        return digest.hexdigest()

    def write_package_manifest(self) -> None:
        lines = ["# package\tversion\tarchitecture"]
        lines.extend(f"{name}\t{version}\t{arch}" for name, version, arch in self.manifest_entries)
        (self.out_dir / "package-manifest.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")

    def build_sbom(self) -> dict:
        iso_spdx_id = "SPDXRef-ISO-Mzansi-OS"
        packages = [
            {
                "SPDXID": iso_spdx_id,
                "name": self.iso_name,
                "versionInfo": self.version,
                "downloadLocation": "NOASSERTION",
                "filesAnalyzed": False,
                "licenseConcluded": "NOASSERTION",
                "licenseDeclared": "NOASSERTION",
                "copyrightText": "NOASSERTION",
                "primaryPackagePurpose": "OPERATING-SYSTEM",
                "checksums": [
                    {"algorithm": "SHA256", "checksumValue": self.sha256_file(self.iso_path)},
                ],
            }
        ]
        relationships = [
            {
                "spdxElementId": "SPDXRef-DOCUMENT",
                "relationshipType": "DESCRIBES",
                "relatedSpdxElement": iso_spdx_id,
            }
        ]
        seen_ids: set[str] = {iso_spdx_id}
        for name, version, arch in self.manifest_entries:
            safe_name = re.sub(r"[^A-Za-z0-9.-]", "-", name)
            safe_version = re.sub(r"[^A-Za-z0-9.-]", "-", version)
            base_id = f"SPDXRef-Package-{safe_name}-{safe_version}"
            spdx_id = base_id
            suffix = 2
            while spdx_id in seen_ids:
                spdx_id = f"{base_id}-{suffix}"
                suffix += 1
            seen_ids.add(spdx_id)
            namespace = "mzansi" if name.startswith("mzansi-") else "ubuntu"
            purl = f"pkg:deb/{namespace}/{name}@{version}?arch={arch}"
            if namespace == "ubuntu":
                purl += f"&distro={self.series}"
            packages.append(
                {
                    "SPDXID": spdx_id,
                    "name": name,
                    "versionInfo": version,
                    "downloadLocation": "NOASSERTION",
                    "filesAnalyzed": False,
                    "licenseConcluded": "NOASSERTION",
                    "licenseDeclared": "NOASSERTION",
                    "copyrightText": "NOASSERTION",
                    "primaryPackagePurpose": "LIBRARY",
                    "externalRefs": [
                        {
                            "referenceCategory": "PACKAGE-MANAGER",
                            "referenceType": "purl",
                            "referenceLocator": purl,
                        }
                    ],
                }
            )
            relationships.append(
                {
                    "spdxElementId": iso_spdx_id,
                    "relationshipType": "CONTAINS",
                    "relatedSpdxElement": spdx_id,
                }
            )
        return {
            "spdxVersion": "SPDX-2.3",
            "dataLicense": "CC0-1.0",
            "SPDXID": "SPDXRef-DOCUMENT",
            "name": iso_spdx_id,
            "documentNamespace": f"https://mzansi.invalid/spdx/{self.iso_name}/{self.version}/{self.date_compact}",
            "creationInfo": {
                "created": self.build_date,
                "creators": [
                    "Tool: tools/mzansi_image/build_image.py",
                    "Organization: Mzansi OS",
                ],
                "comment": "SBOM seed from installed dpkg database. License fields are NOASSERTION pending the M7 license audit; this is not a legal clearance.",
            },
            "packages": packages,
            "relationships": relationships,
        }

    def write_outputs(self) -> dict:
        log("=== Stage: write checksums, manifests, SBOM and build info ===")
        self.write_package_manifest()
        sbom = self.build_sbom()
        sbom_path = self.out_dir / "sbom.spdx.json"
        sbom_path.write_text(json.dumps(sbom, indent=2) + "\n", encoding="utf-8")

        iso_sha256 = self.sha256_file(self.iso_path)
        squashfs = self.iso_dir / "casper" / "filesystem.squashfs"
        dev_fingerprint_path = self.repo_work / "MZANSI_DEV_KEY_FINGERPRINT"
        dev_fingerprint = dev_fingerprint_path.read_text(encoding="utf-8").strip() if dev_fingerprint_path.is_file() else "unknown"
        build_info = {
            "project": "Mzansi OS",
            "slogan": "Our OS. Our Way.",
            "version": self.version,
            "version_id": self.version_id,
            "edition": self.edition,
            "build_date_utc": self.build_date,
            "architecture": self.arch,
            "iso_filename": self.iso_name,
            "iso_size_bytes": self.iso_path.stat().st_size,
            "iso_sha256": iso_sha256,
            "squashfs_sha256": self.sha256_file(squashfs),
            "source_commit": self.source_commit,
            "ubuntu": {
                "series": self.series,
                "snapshot": self.snapshot,
                "mirror": self.mirror,
                "components": self.ubuntu_components,
            },
            "mzansi_repository": {
                "suite": self.repo_suite,
                "component": self.repo_component,
                "development_key_fingerprint": dev_fingerprint,
                "key_status": "NON-PRODUCTION development key; release artifacts are not signed with this key",
            },
            "packages": {
                "count": len(self.manifest_entries),
                "manifest": "package-manifest.txt",
                "sbom": "sbom.spdx.json",
                "sbom_format": "SPDX-2.3 JSON (seed; license audit pending)",
            },
            "boot": {
                "firmware": ["UEFI Secure Boot via Canonical-signed shim and GRUB", "BIOS El Torito GRUB"],
                "live_layer": "casper",
                "kernel": self.kernel_name,
                "initrd": self.initrd_name,
            },
            "tools": {
                "rustc": command_version(["rustc", "--version"]),
                "cargo": command_version(["cargo", "--version"]),
                "cmake": command_version(["cmake", "--version"]),
                "mksquashfs": command_version(["mksquashfs", "-version"]),
                "xorriso": command_version(["xorriso", "--version"]),
                "debootstrap": command_version(["debootstrap", "--version"]),
                "qemu-system-x86_64": command_version(["qemu-system-x86_64", "--version"]),
            },
            "notes": [
                "Development image. Not a production release and not signed with a production key.",
                "M1 scope: bootable foundation only; no installer, Mzansi applications, Rust services or EXE/MSI engine are included.",
            ],
        }
        (self.out_dir / "build-info.json").write_text(json.dumps(build_info, indent=2) + "\n", encoding="utf-8")

        checksum_targets = [self.iso_name, "package-manifest.txt", "sbom.spdx.json", "build-info.json"]
        checksum_lines = [f"{self.sha256_file(self.out_dir / name)}  {name}" for name in checksum_targets]
        (self.out_dir / "SHA256SUMS").write_text("\n".join(checksum_lines) + "\n", encoding="utf-8")
        log(f"ISO SHA-256: {iso_sha256}")
        return build_info


# The build flow needs kernel/initrd paths before mksquashfs, while squashfs
# must be written into the prepared ISO tree. Keep the two steps explicit.
def execute(builder: Builder) -> None:
    builder.current_step = "init"
    builder.validate()
    builder.logs_dir.mkdir(parents=True, exist_ok=True)
    builder.work_dir.mkdir(parents=True, exist_ok=True)
    builder.out_dir.mkdir(parents=True, exist_ok=True)

    if builder.args.reuse_rootfs:
        if not builder.rootfs.is_dir():
            raise BuildError(f"--reuse-rootfs requested but rootfs does not exist: {builder.rootfs}")
        log("reusing existing rootfs (skipping debootstrap)")
        builder.refresh_repo_in_rootfs()
        if builder.args.install_packages:
            builder.install_packages()
    else:
        if builder.rootfs.exists():
            log(f"removing previous rootfs: {builder.rootfs}")
            shutil.rmtree(builder.rootfs)
        builder.debootstrap()
        builder.install_packages()

    builder.run_live_hook()
    builder.cleanup_rootfs()
    builder.collect_manifest()

    kernel, initrd = builder.find_kernel_and_initrd()
    builder.kernel_name = kernel.name
    builder.initrd_name = initrd.name

    builder.prepare_iso_tree(kernel, initrd)
    builder.write_squashfs_and_metadata()
    builder.write_iso_md5sums()
    builder.build_iso()
    build_info = builder.write_outputs()
    log("=== BUILD COMPLETE ===")
    log(f"ISO: {builder.iso_path}")
    log(f"SHA-256: {build_info['iso_sha256']}")
    log(f"Artifacts: {builder.out_dir}")


def parse_args(argv: Iterable[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Build the Mzansi OS M1 AMD64 development ISO")
    parser.add_argument("--build-root", default=None, help="ext4 build workspace (default from image/m1/build.env)")
    parser.add_argument("--out-dir", default=None, help="artifact output directory (default: <build-root>/out)")
    parser.add_argument("--env-file", type=Path, default=DEFAULT_ENV_FILE)
    parser.add_argument("--packages-file", type=Path, default=DEFAULT_PACKAGES_FILE)
    parser.add_argument(
        "--reuse-rootfs",
        action="store_true",
        help="reuse an existing rootfs and skip debootstrap; re-run hooks and rebuild the ISO",
    )
    parser.add_argument(
        "--install-packages",
        action="store_true",
        help="with --reuse-rootfs: refresh the repo, run apt-get update/install for packages.list + Mzansi packages before rebuilding",
    )
    args = parser.parse_args(list(argv))
    if args.install_packages and not args.reuse_rootfs:
        parser.error("--install-packages requires --reuse-rootfs")
    return args


def main(argv: Iterable[str] | None = None) -> int:
    args = parse_args(argv if argv is not None else sys.argv[1:])
    started = time.monotonic()
    try:
        builder = Builder(args)
        execute(builder)
    except BuildError as exc:
        print(f"\nBUILD FAILED: {exc}", file=sys.stderr, flush=True)
        return 1
    log(f"total build time: {time.monotonic() - started:.1f}s")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

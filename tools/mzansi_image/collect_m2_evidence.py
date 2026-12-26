#!/usr/bin/env python3
"""Collect M2 desktop-foundation evidence into docs/testing/evidence/m2."""

from __future__ import annotations

import argparse
import shutil
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
BUILD_ROOT = Path("/home/mzansi/mzansi-build/m1")
DEFAULT_DEST = REPO_ROOT / "docs" / "testing" / "evidence" / "m2"


def copy(source: Path, target: Path) -> None:
    if not source.is_file():
        print(f"warning: evidence missing: {source}")
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, target)
    print(f"collected {source} -> {target}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--boot-dir", type=Path, required=True, help="directory containing uefi-sb/uefi/bios result dirs")
    parser.add_argument("--start-dir", type=Path, required=True, help="result directory of test_start_menu.py")
    parser.add_argument("--build-log", type=Path, default=None)
    parser.add_argument("--start-log", type=Path, default=None)
    parser.add_argument("--dest", type=Path, default=DEFAULT_DEST)
    args = parser.parse_args()

    dest = args.dest
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)

    for name in ("build-info.json", "SHA256SUMS", "package-manifest.txt", "sbom.spdx.json"):
        copy(BUILD_ROOT / "out" / name, dest / name)

    for mode in ("uefi-sb", "uefi", "bios"):
        mode_dir = args.boot_dir / mode
        if not mode_dir.is_dir():
            continue
        for name in ("result.json", "selftest.txt", "screenshot.png"):
            copy(mode_dir / name, dest / "boot" / mode / name)

    for name in ("result.json", "start-menu.png", "start-menu-search.png", "after-launch.png", "after-panel-click.png"):
        copy(args.start_dir / name, dest / "start-menu" / name)

    if args.build_log:
        copy(args.build_log, dest / "build.log")
    if args.start_log:
        copy(args.start_log, dest / "start-menu-test.log")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

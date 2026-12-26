#!/usr/bin/env python3
"""Collect M1 build and QEMU test evidence into docs/testing/evidence/m1.

Copies only small text/JSON/PNG evidence, not the ISO. Run after the final
build and QEMU matrix have completed.
"""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
BUILD_ROOT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/home/mzansi/mzansi-build/m1")
VM_ROOT = Path(sys.argv[2]) if len(sys.argv) > 2 else BUILD_ROOT / "vm-tests-final"
DEST = REPO_ROOT / "docs" / "testing" / "evidence" / "m1"

OUT_FILES = ["build-info.json", "package-manifest.txt", "SHA256SUMS", "sbom.spdx.json"]
VM_FILES = ["result.json", "selftest.txt", "screenshot.png"]
MODES = ["uefi-sb", "uefi", "bios"]
LOG_FILES = {
    BUILD_ROOT.parent / "verify-artifacts.log": "verify-artifacts.json",
    BUILD_ROOT.parent / "build-final.log": "build-final.log",
    BUILD_ROOT.parent / "vm-final-matrix.log": "vm-final-matrix.log",
    BUILD_ROOT.parent / "live-build-spike" / "lb-config.log": "live-build-config-spike.log",
    BUILD_ROOT / "logs" / "01-live-hook.log": "live-hook.log",
}


def copy(source: Path, target: Path) -> None:
    if not source.is_file():
        raise SystemExit(f"missing evidence file: {source}")
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, target)
    print(f"collected {source} -> {target}")


def main() -> int:
    if DEST.exists():
        shutil.rmtree(DEST)
    DEST.mkdir(parents=True)
    for name in OUT_FILES:
        copy(BUILD_ROOT / "out" / name, DEST / name)
    for mode in MODES:
        for name in VM_FILES:
            copy(VM_ROOT / mode / name, DEST / "qemu" / mode / name)
    for source, name in LOG_FILES.items():
        if source.is_file():
            copy(source, DEST / name)
        else:
            print(f"warning: optional evidence missing: {source}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

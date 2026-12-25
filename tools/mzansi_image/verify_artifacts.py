#!/usr/bin/env python3
"""Verify the internal consistency of a Mzansi OS M1 artifact directory."""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify(out_dir: Path) -> tuple[bool, list[str], dict]:
    errors: list[str] = []
    details: dict = {"out_dir": str(out_dir.resolve())}

    required = ["SHA256SUMS", "build-info.json", "package-manifest.txt", "sbom.spdx.json"]
    for name in required:
        if not (out_dir / name).is_file():
            errors.append(f"missing required artifact: {name}")
    if errors:
        return False, errors, details

    build_info = json.loads((out_dir / "build-info.json").read_text(encoding="utf-8"))
    iso_name = build_info.get("iso_filename", "")
    iso_path = out_dir / iso_name
    if not iso_name or not iso_path.is_file():
        errors.append(f"ISO named in build-info.json is missing: {iso_name!r}")
        return False, errors, details

    # Verify all checksums listed in SHA256SUMS.
    checksum_entries: dict[str, str] = {}
    for line in (out_dir / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        parts = line.split(None, 1)
        if len(parts) != 2:
            errors.append(f"malformed SHA256SUMS line: {line!r}")
            continue
        expected, name = parts[0], parts[1].strip().lstrip("*")
        checksum_entries[name] = expected
        target = out_dir / name
        if not target.is_file():
            errors.append(f"SHA256SUMS references missing file: {name}")
            continue
        actual = sha256_file(target)
        if actual != expected:
            errors.append(f"checksum mismatch for {name}: expected {expected}, got {actual}")
    for name in [iso_name, "package-manifest.txt", "sbom.spdx.json", "build-info.json"]:
        if name not in checksum_entries:
            errors.append(f"SHA256SUMS does not cover required artifact: {name}")

    actual_iso_sha = sha256_file(iso_path)
    if build_info.get("iso_sha256") != actual_iso_sha:
        errors.append("build-info.json iso_sha256 does not match the ISO on disk")
    if build_info.get("iso_size_bytes") != iso_path.stat().st_size:
        errors.append("build-info.json iso_size_bytes does not match the ISO on disk")
    if build_info.get("architecture") != "amd64":
        errors.append(f"unexpected architecture: {build_info.get('architecture')!r}")
    if "uncommitted" == build_info.get("source_commit"):
        errors.append("build-info.json records an uncommitted source tree (not a clean, traceable build)")
    key_status = str(build_info.get("mzansi_repository", {}).get("key_status", ""))
    if "NON-PRODUCTION" not in key_status:
        errors.append("M1 build-info must identify the development key as NON-PRODUCTION")

    # ISO9660 primary volume descriptor magic at byte offset 32769.
    with iso_path.open("rb") as handle:
        handle.seek(32769)
        magic = handle.read(5)
    if magic != b"CD001":
        errors.append(f"ISO9660 volume descriptor magic missing (found {magic!r})")

    manifest_rows = []
    for line in (out_dir / "package-manifest.txt").read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 3:
            errors.append(f"malformed package-manifest line: {line!r}")
            continue
        manifest_rows.append(parts)
    package_count = build_info.get("packages", {}).get("count")
    if package_count != len(manifest_rows):
        errors.append(f"package count mismatch: build-info {package_count} vs manifest {len(manifest_rows)}")

    sbom = json.loads((out_dir / "sbom.spdx.json").read_text(encoding="utf-8"))
    sbom_packages = sbom.get("packages", [])
    if sbom.get("spdxVersion") != "SPDX-2.3":
        errors.append("SBOM is not SPDX-2.3")
    if len(sbom_packages) != len(manifest_rows) + 1:
        errors.append(
            f"SBOM package count mismatch: {len(sbom_packages)} vs expected {len(manifest_rows) + 1} (manifest + ISO)"
        )
    document_ids = {package.get("SPDXID") for package in sbom_packages}
    for relationship in sbom.get("relationships", []):
        for field in ("spdxElementId", "relatedSpdxElement"):
            target = relationship.get(field)
            if target != "SPDXRef-DOCUMENT" and target not in document_ids:
                errors.append(f"SBOM relationship references unknown id: {target!r}")

    # El Torito boot record sanity via xorriso when available.
    xorriso = subprocess.run(["sh", "-c", "command -v xorriso"], stdout=subprocess.PIPE, text=True, check=False)
    if xorriso.returncode == 0:
        report = subprocess.run(
            ["xorriso", "-indev", str(iso_path), "-report_el_torito", "plain"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
        )
        report_text = report.stdout
        if "El Torito boot img :   1" not in report_text:
            errors.append("xorriso found no BIOS El Torito boot image")
        if "El Torito boot img :   2" not in report_text:
            errors.append("xorriso found no secondary (EFI) El Torito boot image")
        if "efi" not in report_text.lower():
            errors.append("xorriso report does not identify an EFI boot image")
        details["xorriso_el_torito"] = [
            line for line in report_text.splitlines() if "El Torito" in line or "Platform" in line or "efi" in line.lower()
        ]

    details.update(
        {
            "iso": iso_name,
            "iso_size_bytes": iso_path.stat().st_size,
            "iso_sha256": actual_iso_sha,
            "package_count": len(manifest_rows),
            "sbom_package_count": len(sbom_packages),
            "bios_efi_checks": len(errors) == 0,
        }
    )
    return len(errors) == 0, errors, details


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify Mzansi OS M1 artifact consistency")
    parser.add_argument("out_dir", nargs="?", default="/home/mzansi/mzansi-build/m1/out")
    args = parser.parse_args()
    ok, errors, details = verify(Path(args.out_dir))
    print(json.dumps({"ok": ok, "errors": errors, "details": details}, indent=2))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())

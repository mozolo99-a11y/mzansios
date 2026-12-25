"""Tests for tools/mzansi_image/verify_artifacts.py using synthetic artifacts."""

from __future__ import annotations

import contextlib
import hashlib
import importlib.util
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

REPO_ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


verify_artifacts = load_module("mzansi_verify_artifacts", REPO_ROOT / "tools" / "mzansi_image" / "verify_artifacts.py")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


@contextlib.contextmanager
def path_without_xorriso():
    with tempfile.TemporaryDirectory() as directory:
        bin_dir = Path(directory)
        (bin_dir / "sh").symlink_to("/bin/sh")
        with mock.patch.dict(os.environ, {"PATH": str(bin_dir)}):
            yield


def make_valid_artifacts(out: Path) -> None:
    iso_name = "Mzansi-OS-0.1.0-dev.20261225-amd64.iso"
    iso = out / iso_name
    iso.write_bytes(b"\0" * 32769 + b"CD001" + b"\0" * 64)
    (out / "package-manifest.txt").write_text("# package\tversion\tarchitecture\nbash\t5.2-1\tamd64\n", encoding="utf-8")
    iso_sha = sha256(iso)
    build_info = {
        "project": "Mzansi OS",
        "version": "0.1.0",
        "architecture": "amd64",
        "iso_filename": iso_name,
        "iso_size_bytes": iso.stat().st_size,
        "iso_sha256": iso_sha,
        "source_commit": "0123456789abcdef0123456789abcdef01234567",
        "mzansi_repository": {"key_status": "NON-PRODUCTION development key; not for release"},
        "packages": {"count": 1},
    }
    (out / "build-info.json").write_text(json.dumps(build_info) + "\n", encoding="utf-8")
    sbom = {
        "spdxVersion": "SPDX-2.3",
        "SPDXID": "SPDXRef-DOCUMENT",
        "packages": [
            {"SPDXID": "SPDXRef-ISO-Mzansi-OS", "name": iso_name},
            {"SPDXID": "SPDXRef-Package-bash", "name": "bash"},
        ],
        "relationships": [
            {"spdxElementId": "SPDXRef-DOCUMENT", "relationshipType": "DESCRIBES", "relatedSpdxElement": "SPDXRef-ISO-Mzansi-OS"},
            {"spdxElementId": "SPDXRef-ISO-Mzansi-OS", "relationshipType": "CONTAINS", "relatedSpdxElement": "SPDXRef-Package-bash"},
        ],
    }
    (out / "sbom.spdx.json").write_text(json.dumps(sbom) + "\n", encoding="utf-8")
    lines = []
    for name in [iso_name, "package-manifest.txt", "sbom.spdx.json", "build-info.json"]:
        lines.append(f"{sha256(out / name)}  {name}")
    (out / "SHA256SUMS").write_text("\n".join(lines) + "\n", encoding="utf-8")


class ArtifactVerificationTests(unittest.TestCase):
    def test_valid_synthetic_artifacts_pass_without_xorriso(self) -> None:
        with tempfile.TemporaryDirectory() as directory, path_without_xorriso():
            out = Path(directory)
            make_valid_artifacts(out)
            ok, errors, details = verify_artifacts.verify(out)
            self.assertTrue(ok, errors)
            self.assertEqual(details["package_count"], 1)
            self.assertEqual(details["sbom_package_count"], 2)

    def test_checksum_tampering_is_detected(self) -> None:
        with tempfile.TemporaryDirectory() as directory, path_without_xorriso():
            out = Path(directory)
            make_valid_artifacts(out)
            (out / "package-manifest.txt").write_text("tampered\n", encoding="utf-8")
            ok, errors, _details = verify_artifacts.verify(out)
            self.assertFalse(ok)
            self.assertTrue(any("checksum mismatch" in error for error in errors))

    def test_uncommitted_source_and_production_key_claim_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as directory, path_without_xorriso():
            out = Path(directory)
            make_valid_artifacts(out)
            info_path = out / "build-info.json"
            info = json.loads(info_path.read_text(encoding="utf-8"))
            info["source_commit"] = "uncommitted"
            info["mzansi_repository"]["key_status"] = "production"
            info_path.write_text(json.dumps(info) + "\n", encoding="utf-8")
            # Update the checksum line so only the semantic checks are under test.
            lines = []
            for name in [info["iso_filename"], "package-manifest.txt", "sbom.spdx.json", "build-info.json"]:
                lines.append(f"{sha256(out / name)}  {name}")
            (out / "SHA256SUMS").write_text("\n".join(lines) + "\n", encoding="utf-8")
            ok, errors, _details = verify_artifacts.verify(out)
            self.assertFalse(ok)
            self.assertTrue(any("uncommitted" in error for error in errors))
            self.assertTrue(any("NON-PRODUCTION" in error for error in errors))

    def test_missing_efi_magic_is_detected(self) -> None:
        with tempfile.TemporaryDirectory() as directory, path_without_xorriso():
            out = Path(directory)
            make_valid_artifacts(out)
            iso_name = next(out.glob("*.iso")).name
            iso = out / iso_name
            iso.write_bytes(b"\0" * (32769 + 6 + 64))
            info_path = out / "build-info.json"
            info = json.loads(info_path.read_text(encoding="utf-8"))
            info["iso_sha256"] = sha256(iso)
            info["iso_size_bytes"] = iso.stat().st_size
            info_path.write_text(json.dumps(info) + "\n", encoding="utf-8")
            lines = []
            for name in [iso_name, "package-manifest.txt", "sbom.spdx.json", "build-info.json"]:
                lines.append(f"{sha256(out / name)}  {name}")
            (out / "SHA256SUMS").write_text("\n".join(lines) + "\n", encoding="utf-8")
            ok, errors, _details = verify_artifacts.verify(out)
            self.assertFalse(ok)
            self.assertTrue(any("ISO9660" in error for error in errors))


if __name__ == "__main__":
    unittest.main()

"""Unit tests for M1 image/harness helper functions (stdlib unittest only)."""

from __future__ import annotations

import importlib.util
import struct
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]


def load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


harness = load_module("mzansi_vm_boot_test", REPO_ROOT / "tests" / "vm" / "run_boot_test.py")
image = load_module("mzansi_build_image", REPO_ROOT / "tools" / "mzansi_image" / "build_image.py")


class PpmToPngTests(unittest.TestCase):
    def test_converts_tiny_image_with_png_signature_and_dimensions(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            ppm = Path(directory) / "tiny.ppm"
            png = Path(directory) / "tiny.png"
            # 2x2 RGB image, with a comment in the header.
            ppm.write_bytes(b"P6\n# test comment\n2 2\n255\n" + bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0]))
            harness.ppm_to_png(ppm, png)
            data = png.read_bytes()
            self.assertTrue(data.startswith(b"\x89PNG\r\n\x1a\n"))
            width, height, bit_depth, color_type = struct.unpack(">IIBB", data[16:26])
            self.assertEqual((width, height, bit_depth, color_type), (2, 2, 8, 2))
            self.assertIn(b"IEND", data[-12:])

    def test_rejects_non_ppm_data(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            ppm = Path(directory) / "bad.ppm"
            png = Path(directory) / "bad.png"
            ppm.write_bytes(b"not a ppm")
            with self.assertRaises(ValueError):
                harness.ppm_to_png(ppm, png)


class BuildInputTests(unittest.TestCase):
    def test_m1_env_parses_pinned_snapshot_and_quoted_components(self) -> None:
        env = image.load_env_file(REPO_ROOT / "image" / "m1" / "build.env")
        self.assertEqual(env["MZANSI_ARCH"], "amd64")
        self.assertEqual(env["MZANSI_UBUNTU_SERIES"], "resolute")
        self.assertEqual(env["MZANSI_UBUNTU_SNAPSHOT"], "20261224T000000Z")
        self.assertEqual(env["MZANSI_UBUNTU_COMPONENTS"], "main universe restricted multiverse")
        self.assertIn("MZANSI_REPO_SUITE", env)

    def test_package_seed_is_nonempty_unique_and_comments_ignored(self) -> None:
        packages = image.load_package_list(REPO_ROOT / "image" / "m1" / "packages.list")
        self.assertGreater(len(packages), 20)
        self.assertEqual(len(packages), len(set(packages)))
        self.assertIn("plasma-desktop", packages)
        self.assertIn("casper", packages)
        # Mzansi packages are appended by the builder from the local signed repository.
        self.assertNotIn("mzansi-theme", packages)
        self.assertFalse(any(package.startswith("#") for package in packages))

    def test_install_packages_requires_reuse_rootfs(self) -> None:
        with self.assertRaises(SystemExit):
            image.parse_args(["--install-packages"])
        args = image.parse_args(["--reuse-rootfs", "--install-packages"])
        self.assertTrue(args.reuse_rootfs)
        self.assertTrue(args.install_packages)
        default_args = image.parse_args([])
        self.assertFalse(default_args.reuse_rootfs)
        self.assertFalse(default_args.install_packages)


if __name__ == "__main__":
    unittest.main()

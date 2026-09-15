"""Verify lock-derived native dependency setup without an online installer."""

from pathlib import Path
import importlib.util
import subprocess
import sys
import tempfile
import tomllib
import unittest
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "scripts/prepare_native_import_wheelhouse.py"


class NativeImportWheelhouseTests(unittest.TestCase):
    def test_missing_cache_and_wrong_platform_have_no_fallback(self):
        with tempfile.TemporaryDirectory() as temporary:
            result = subprocess.run(
                [sys.executable, str(HELPER), "--output", temporary, "--offline"],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("absent from offline wheelhouse", result.stderr)
            self.assertEqual(list(Path(temporary).iterdir()), [])
        spec = importlib.util.spec_from_file_location("wheelhouse", HELPER)
        helper = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(helper)
        with self.assertRaisesRegex(ValueError, "unsupported native wheel platform"):
            helper.native_wheel((ROOT / "uv.lock").read_bytes(), "Linux", "riscv64")
        for system, machine, suffix in [
            ("Linux", "x86_64", "manylinux2014_x86_64.whl"),
            ("Linux", "aarch64", "manylinux2014_aarch64.whl"),
            ("Darwin", "arm64", "macosx_10_9_universal2.whl"),
        ]:
            self.assertTrue(
                helper.native_wheel((ROOT / "uv.lock").read_bytes(), system, machine)[
                    "url"
                ].endswith(suffix)
            )

    def test_corrupt_cached_wheel_is_refused_without_replacement(self):
        package = next(
            item
            for item in tomllib.loads((ROOT / "uv.lock").read_text())["package"]
            if item["name"] == "protobuf"
        )
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary)
            expected = {}
            for wheel in package["wheels"]:
                path = output / Path(urlsplit(wheel["url"]).path).name
                expected[path] = b"x" * wheel["size"]
                path.write_bytes(expected[path])
            result = subprocess.run(
                [sys.executable, str(HELPER), "--output", str(output), "--offline"],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("checksum/size mismatch", result.stderr)
            self.assertEqual({path: path.read_bytes() for path in output.iterdir()}, expected)


if __name__ == "__main__":
    unittest.main()

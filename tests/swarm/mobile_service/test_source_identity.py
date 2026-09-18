"""Installed service source changes invalidate the native implementation cut."""

import hashlib
import importlib.util
from pathlib import Path
import shutil
import tempfile
import unittest

from engram_swarm.sim import gateway_checkpoint


class ServiceSourceIdentityTests(unittest.TestCase):
    def test_service_controller_and_geometry_are_bound_and_hash_sensitive(self):
        package = Path(gateway_checkpoint.__file__).resolve().parents[1]
        baseline = gateway_checkpoint.implementation_identity()
        sources = ("controllers/battery_service.py", "sim/batteries.py")
        for relative in sources:
            path = package / relative
            self.assertIn(path.name, baseline["source_sha256"])
            self.assertEqual(
                baseline["source_sha256"][path.name], hashlib.sha256(path.read_bytes()).hexdigest()
            )
        # Exercise real source files in an isolated copy; never modify a live
        # checkout or replace the identity helper with a mock.
        with tempfile.TemporaryDirectory(prefix="sw-service-source-") as directory:
            copied = Path(directory) / "engram_swarm"
            shutil.copytree(package, copied, ignore=shutil.ignore_patterns("__pycache__"))
            spec = importlib.util.spec_from_file_location(
                "engram_swarm.sim.service_source_fixture", copied / "sim/gateway_checkpoint.py"
            )
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            self.assertEqual(module.implementation_identity(), baseline)
            for relative in sources:
                with self.subTest(source=relative):
                    path = copied / relative
                    original = path.read_bytes()
                    path.write_bytes(original + b"\n# isolated source identity fault\n")
                    changed = module.implementation_identity()
                    self.assertNotEqual(changed["source_set_sha256"], baseline["source_set_sha256"])
                    self.assertEqual(
                        [
                            name
                            for name in baseline["source_sha256"]
                            if changed["source_sha256"][name] != baseline["source_sha256"][name]
                        ],
                        [path.name],
                    )
                    path.write_bytes(original)

"""Both transport implementations are independently bound in native cuts."""

import hashlib
import importlib.util
from pathlib import Path
import shutil
import tempfile
import unittest

from engram_swarm.sim import gateway_checkpoint


class TransportSourceIdentityTests(unittest.TestCase):
    def test_each_transport_source_changes_only_its_own_identity(self):
        package = Path(gateway_checkpoint.__file__).resolve().parents[1]
        baseline = gateway_checkpoint.implementation_identity()
        sources = (
            ("sim/transport.py", "transport.py"),
            ("controllers/transport.py", "controllers/transport.py"),
        )
        with tempfile.TemporaryDirectory(prefix="sw-transport-source-") as directory:
            copied = Path(directory) / "engram_swarm"
            shutil.copytree(package, copied, ignore=shutil.ignore_patterns("__pycache__"))
            spec = importlib.util.spec_from_file_location(
                "engram_swarm.sim.transport_source_fixture", copied / "sim/gateway_checkpoint.py"
            )
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            self.assertEqual(module.implementation_identity(), baseline)
            for relative, key in sources:
                with self.subTest(source=relative):
                    path = copied / relative
                    original = path.read_bytes()
                    path.write_bytes(original + b"\n# isolated transport source identity fault\n")
                    changed = module.implementation_identity()
                    path.write_bytes(original)
                    self.assertNotEqual(changed["source_set_sha256"], baseline["source_set_sha256"])
                    self.assertEqual(set(changed["source_sha256"]), set(baseline["source_sha256"]))
                    self.assertEqual(
                        [
                            name
                            for name in baseline["source_sha256"]
                            if changed["source_sha256"][name] != baseline["source_sha256"][name]
                        ],
                        [key],
                    )
                    self.assertEqual(
                        baseline["source_sha256"][key], hashlib.sha256(original).hexdigest()
                    )
            self.assertEqual(module.implementation_identity(), baseline)

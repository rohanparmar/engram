"""Runtime CAD value types do not require the geometry toolchain."""

from pathlib import Path
import os
import subprocess
import sys
import unittest


class CadImportTests(unittest.TestCase):
    def test_runtime_values_import_without_geometry_toolchain(self):
        root = Path(__file__).resolve().parents[3]
        code = """
import importlib.abc
import sys
class NoGeometry(importlib.abc.MetaPathFinder):
    def find_spec(self, fullname, path=None, target=None):
        if fullname.split('.')[0] in {'cadquery', 'OCP', 'vtk', 'vtkmodules'}:
            raise ImportError('geometry toolchain unavailable')
sys.meta_path.insert(0, NoGeometry())
from engram_swarm.cad import CadError, Pose, PlanTask, WorkerCapability
from engram_swarm.cad.types import Part
assert Pose((1.0, 2.0, 3.0), (0.0, 0.0, 0.0, 1.0)).xyz_m == (1.0, 2.0, 3.0)
"""
        result = subprocess.run(
            [sys.executable, "-B", "-c", code],
            cwd=root,
            env={**os.environ, "PYTHONPATH": str(root / "python")},
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertEqual(result.returncode, 0, result.stderr)

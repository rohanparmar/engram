"""Public offline authoring/import seam; fixtures never establish live evidence."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]


class AuthoredWorksite(unittest.TestCase):
    def test_original_world_imports_with_rights_and_no_download_permission(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary).resolve()
            source = base / "scene"
            made = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "demo/swarm/assets/author_worksite.py"),
                    "--output",
                    str(source),
                    "--robot-visuals",
                    str(ROOT / "demo/swarm/assets/authored-worksite-v1/robot-visuals.glb"),
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(made.returncode, 0, made.stderr)
            config = base / "config.json"
            config.write_text(
                json.dumps(
                    {
                        "workspace": str(base / "cache"),
                        "scene_root": str(source),
                        "allow_dependency_download": False,
                        "max_asset_bytes": 16_000_000,
                        "max_total_asset_bytes": 20_000_000,
                        "max_scene_extent_m": 100,
                    }
                )
            )
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tools/swarm/import_assets.py"),
                    str(source / "scene-package.json"),
                    str(config),
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            manifest = json.loads((source / "scene-package.json").read_text())
            self.assertEqual(manifest["source_kind"], "AUTHORED")
            self.assertEqual(
                {a["kind"] for a in manifest["assets"]},
                {
                    "SPLAT_RAD",
                    "MESH_GLB",
                    "LIGHT_PROBES",
                    "NAVIGATION",
                    "PHYSICS_RECIPE",
                    "RIGHTS_DOCUMENT",
                },
            )


if __name__ == "__main__":
    unittest.main()

"""Actual native/GLB agreement; this does not establish mission completion."""

from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import struct
import shutil
import tempfile
import unittest

from engram_swarm.sim import World, load_profile
from engram_swarm.sim.construction import Construction, MANIFEST_SHA256
from tools.swarm.import_assets import ImportFailure, import_assets


ROOT = Path(__file__).resolve().parents[3]
PACKAGE = ROOT / "demo/swarm/assets/construction-worksite-v1"
STOCK = ROOT / "demo/swarm/physics/construction-v1"


class ConstructionAssets(unittest.TestCase):
    def test_importer_publishes_exact_bounded_local_package_and_refuses_changed_mesh(self):
        with tempfile.TemporaryDirectory(prefix="engram-construction-assets-") as temporary:
            root = Path(temporary).resolve()
            source = root / "source"
            shutil.copytree(PACKAGE, source)
            config = root / "run.json"
            config.write_text(
                json.dumps(
                    {
                        "scene_root": str(source),
                        "workspace": str(root / "workspace"),
                        "allow_dependency_download": False,
                        "max_asset_bytes": 16 * 1024**2,
                        "max_total_asset_bytes": 32 * 1024**2,
                        "max_scene_extent_m": 100,
                    }
                )
            )
            receipt = import_assets(source / "scene-package.json", config)
            self.assertEqual(receipt["assets_verified"], 8)
            imported = Path(receipt["asset_root"])
            self.assertEqual(
                hashlib.sha256((imported / "scene-package.json").read_bytes()).hexdigest(),
                receipt["scene_hash"],
            )
            self.assertFalse((imported / "native-visuals.json").exists())
            self.assertEqual(
                (imported / "robot-visuals.glb").read_bytes(),
                (PACKAGE / "robot-visuals.glb").read_bytes(),
            )
            visual = source / "robot-visuals.glb"
            changed = bytearray(visual.read_bytes())
            changed[-1] ^= 1
            visual.write_bytes(changed)
            with self.assertRaisesRegex(ImportFailure, "ASSET_DIGEST_MISMATCH"):
                import_assets(source / "scene-package.json", config)

    def test_native_body_frames_and_all_compiled_triangles_match_importable_glb(self):
        raw = (PACKAGE / "native-visuals.json").read_bytes()
        metadata = json.loads(raw)
        scene = (PACKAGE / "scene.xml").read_bytes()
        world = World(
            "deterministic-visual-agreement",
            profile=load_profile(STOCK / "profile.json"),
            static_scene_mjcf=scene.decode(),
            static_scene_sha256=hashlib.sha256(scene).hexdigest(),
            construction=Construction.load(
                ROOT / "demo/swarm/cad/design-v1/export",
                manifest_sha256=MANIFEST_SHA256,
                stock=(STOCK / "stock.json").read_bytes(),
                stock_sha256="24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b",
            ),
        )
        self.assertEqual(metadata["source_model_sha256"], world.model_sha256)
        self.assertEqual(metadata["source_profile_sha256"], world.profile.sha256)
        self.assertEqual(
            metadata["meshes"], json.loads(json.dumps([asdict(m) for m in world.visual_meshes()]))
        )
        names = {body.body_name for body in world.snapshot().presentation}
        self.assertEqual(len(names), 49)
        primitives = [asdict(g) for g in world.visual_geometry() if g.body_name in names]
        self.assertEqual(metadata["geometries"], json.loads(json.dumps(primitives)))
        data = (PACKAGE / "robot-visuals.glb").read_bytes()
        self.assertEqual(data[:4], b"glTF")
        size = struct.unpack_from("<I", data, 12)[0]
        doc = json.loads(data[20 : 20 + size])
        binary = data[28 + size :]
        bodies = {
            node["extras"]["bodyName"]: node
            for node in doc["nodes"]
            if "bodyName" in node.get("extras", {})
        }
        self.assertEqual(set(bodies), names)
        self.assertEqual(
            doc["asset"]["extras"]["sourceVisualMetadataSha256"], hashlib.sha256(raw).hexdigest()
        )
        for mesh in world.visual_meshes():
            body = bodies[mesh.body_name]
            self.assertFalse({"translation", "rotation", "matrix", "scale"}.intersection(body))
            node = doc["nodes"][body["children"][0]]
            self.assertEqual(node["name"], mesh.name)
            self.assertEqual(
                node.get("translation", [0, 0, 0]),
                [mesh.local_pose.x_m, mesh.local_pose.y_m, mesh.local_pose.z_m],
            )
            self.assertEqual(
                node.get("rotation", [0, 0, 0, 1]), list(mesh.local_pose.quaternion_xyzw)
            )
            primitive = doc["meshes"][node["mesh"]]["primitives"][0]
            for key, expected, component, width in (
                (primitive["attributes"]["POSITION"], mesh.vertices_m, "f", 4),
                (primitive["indices"], mesh.triangles, "H", 2),
            ):
                accessor = doc["accessors"][key]
                self.assertEqual(accessor["componentType"], 5126 if component == "f" else 5123)
                view = doc["bufferViews"][accessor["bufferView"]]
                offset = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
                values = tuple(value for row in expected for value in row)
                actual = struct.unpack_from(f"<{len(values)}{component}", binary, offset)
                self.assertEqual(actual, values)
                self.assertEqual(view["byteLength"], len(values) * width)
        original = ROOT / "demo/swarm/assets/authored-worksite-v1"
        for name in (
            "world.rad",
            "collider.glb",
            "light-probes.json",
            "navigation.json",
            "scene.xml",
            "RIGHTS.txt",
        ):
            self.assertEqual((PACKAGE / name).read_bytes(), (original / name).read_bytes())


if __name__ == "__main__":
    unittest.main()

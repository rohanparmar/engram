"""Exact native geometry and real asset importer/bootstrap; no dispatch."""

import base64
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import shutil
import struct
import tempfile
import unittest
import xml.etree.ElementTree as ET

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim import World
from engram_swarm.sim.bootstrap import validate_scene
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components
from tools.swarm.import_assets import ImportFailure, import_assets
from tools.swarm.launch import new_identity
from tools.swarm.prepare_construction import prepare_material

ROOT = Path(__file__).resolve().parents[3]
PACKAGE = ROOT / "demo/swarm/assets/construction-full-worksite-v10"


def glb_document(path):
    raw = path.read_bytes()
    return json.loads(raw[20 : 20 + struct.unpack_from("<I", raw, 12)[0]])


class FullSceneTests(unittest.TestCase):
    def test_all_streamed_bodies_and_fixed_service_geometry_match_native(self):
        world = World(
            "full-visual-check",
            **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
        )
        names = {body.body_name for body in world.presentation_poses()}
        self.assertEqual(len(names), 81)
        original = {
            g.attrib.get("name")
            for g in ET.fromstring((PACKAGE / "scene.xml").read_bytes()).iter("geom")
        }
        for filename, expected in (
            (
                "native-visuals.json",
                [asdict(g) for g in world.visual_geometry() if g.body_name in names],
            ),
            (
                "native-fixed-visuals.json",
                [
                    asdict(g)
                    for g in world.visual_geometry()
                    if g.body_name == "world" and g.name not in original
                ],
            ),
        ):
            metadata = json.loads((PACKAGE / filename).read_bytes())
            if filename.startswith("native-fixed"):
                self.assertEqual(len(expected), 9)
            self.assertEqual(metadata["geometries"], json.loads(json.dumps(expected)))
            self.assertEqual(metadata["source_model_sha256"], world.model_sha256)
            self.assertEqual(metadata["source_profile_sha256"], FULL_PROFILE_SHA256)
        metadata = json.loads((PACKAGE / "native-visuals.json").read_bytes())
        self.assertEqual(
            metadata["meshes"], json.loads(json.dumps([asdict(g) for g in world.visual_meshes()]))
        )
        doc = glb_document(PACKAGE / "robot-visuals.glb")
        bodies = {
            n["extras"]["bodyName"] for n in doc["nodes"] if "bodyName" in n.get("extras", {})
        }
        self.assertEqual(bodies, names)
        for stem, metadata_name in (
            ("robot-visuals", "native-visuals"),
            ("fixed-visuals", "native-fixed-visuals"),
        ):
            doc = glb_document(PACKAGE / (stem + ".glb"))
            self.assertEqual(
                doc["asset"]["extras"]["sourceVisualMetadataSha256"],
                hashlib.sha256((PACKAGE / (metadata_name + ".json")).read_bytes()).hexdigest(),
            )
        self.assertEqual(world.tick, 0)

    def test_real_imported_full_scene_passes_bootstrap_and_tampering_fails(self):
        material = prepare_material(new_identity("full-scene-check", valid_for_seconds=3600))
        initialize = wire.GatewayInitialize.FromString(
            base64.b64decode(material["native_initialize"])
        )
        with tempfile.TemporaryDirectory(prefix="engram-full-scene-") as temporary:
            root = Path(temporary).resolve()
            source = root / "source"
            shutil.copytree(PACKAGE, source)
            config = root / "run.json"
            config.write_text(
                json.dumps(
                    dict(
                        scene_root=str(source),
                        workspace=str(root / "workspace"),
                        allow_dependency_download=False,
                        max_asset_bytes=16 * 1024**2,
                        max_total_asset_bytes=32 * 1024**2,
                        max_scene_extent_m=100,
                    )
                )
            )
            receipt = import_assets(source / "scene-package.json", config)
            self.assertEqual(receipt["assets_verified"], 9)
            self.assertEqual(
                validate_scene(
                    Path(receipt["asset_root"]),
                    initialize,
                    hashlib.sha256(initialize.SerializeToString(deterministic=True)).digest(),
                ).sha256,
                FULL_PROFILE_SHA256,
            )
            fixed = source / "fixed-visuals.glb"
            raw = bytearray(fixed.read_bytes())
            raw[-1] ^= 1
            fixed.write_bytes(raw)
            with self.assertRaisesRegex(ImportFailure, "ASSET_DIGEST_MISMATCH"):
                import_assets(source / "scene-package.json", config)

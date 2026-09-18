"""Full carrier v4 preserves the proven chain and adopts only v20 mast caps."""

import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.profiles import load_profile_bytes
from tools.swarm.launch import new_identity

ROOT = Path(__file__).resolve().parents[3]
DIRECTORY = ROOT / "demo/swarm/physics/construction-full-carrier-v4"


def profile_digest():
    return load_profile_bytes((DIRECTORY / "profile.json").read_bytes()).sha256


class CarrierMastApproachTests(unittest.TestCase):
    def test_only_three_final_mast_caps_change_from_v3(self):
        before = json.loads(
            (DIRECTORY.with_name("construction-full-carrier-v3") / "routes.json").read_bytes()
        )
        after = json.loads((DIRECTORY / "routes.json").read_bytes())
        changed = []
        for old, new in zip(before["parents"], after["parents"], strict=True):
            for a, b in zip(old["stages"], new["stages"], strict=True):
                if a != b:
                    self.assertIn(
                        old["task_name"], {"solar-02.mast", "solar-03.mast", "solar-04.mast"}
                    )
                    self.assertIs(a, old["stages"][-2])
                    self.assertEqual(
                        (a["operation"], a["max_speed_m_s"], b["max_speed_m_s"]),
                        ("loaded_transport", 0.12, 0.05),
                    )
                    changed.append(old["task_name"])
                    a["max_speed_m_s"] = 0.05
            self.assertEqual(old, new)
        self.assertEqual(len(changed), 3)
        self.assertEqual(before, after)
        self.assertEqual(len(after["carrier_approach"]), 9)
        self.assertEqual(
            len(next(p for p in after["parents"] if p["task_name"] == "solar-04.base")["stages"]),
            32,
        )
        for name in (
            "battery.json",
            "energy.json",
            "charging.json",
            "carrier.json",
            "floor-targets.json",
        ):
            self.assertEqual(
                (DIRECTORY / name).read_bytes(),
                (DIRECTORY.with_name("construction-full-carrier-v3") / name).read_bytes(),
            )

    def test_author_reproduces_v4_and_retains_older_versions(self):
        from tools.swarm.prepare_full_carrier import generate

        for version in (1, 2, 3, 4):
            path = DIRECTORY.with_name(f"construction-full-carrier-v{version}")
            before = {p.name: p.read_bytes() for p in path.iterdir()}
            generate(version=version)
            self.assertEqual(before, {p.name: p.read_bytes() for p in path.iterdir()})
        with self.assertRaisesRegex(ValueError, "unknown full-carrier authoring version"):
            generate(version=999)

    def test_original_goal_and_carrier_parent_ownership_remain(self):
        from tools.swarm.prepare_full_carrier_material import prepare_material

        material = prepare_material(
            new_identity("carrier-v4-material", valid_for_seconds=1800),
            profile_sha256=profile_digest(),
        )
        catalogue = wire.ConstructionPlanCatalogue.FromString(
            base64.b64decode(material["catalogue"])
        )
        self.assertEqual(
            (
                len(catalogue.tasks),
                len(catalogue.requirement_names),
                len(catalogue.ancillary_task_names),
                len(material["tasks"]),
                len(material["skills"]),
            ),
            (34, 96, 64, 98, 766),
        )
        skills = [
            wire.SimulationSkillBinding.FromString(base64.b64decode(s)) for s in material["skills"]
        ]
        parent = [b for b in skills if b.task_name == "solar-04.base"]
        self.assertEqual(len(parent), 32)
        self.assertEqual({b.robot_id for b in parent}, {parent[0].robot_id})
        self.assertEqual([b.stage.stage_name for b in parent if b.stage.completes_task], ["place"])
        self.assertEqual(
            [b.stage.stage_name for b in parent if b.HasField("carrier")],
            ["fork-place", "fork-carry", "fork-retrieve"],
        )
        approach = [b for b in skills if b.task_name.startswith("approach-C2-carrier-")]
        self.assertEqual(len(approach), 9)
        self.assertTrue(all(not b.HasField("stage") for b in approach))
        self.assertNotEqual(approach[0].robot_id, parent[0].robot_id)

    @unittest.skipUnless(os.environ.get("ENGRAM_SWARM_LAUNCH_BINARY"), "compiled launcher required")
    def test_actual_compiled_material_native_v7_and_scene_import(self):
        from tools.swarm.prepare_full_carrier_material import prepare_material
        from tools.swarm.import_assets import import_assets
        from engram_swarm.sim.bootstrap import validate_scene
        from tests.swarm.gateway.test_transport import NativeHost

        identity = new_identity("carrier-v4-admit", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        identity["installed_material"] = prepare_material(identity, profile_sha256=profile_digest())
        result = subprocess.run(
            [os.environ["ENGRAM_SWARM_LAUNCH_BINARY"], "prepare"],
            input=json.dumps(identity).encode(),
            capture_output=True,
            timeout=30,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        config = wire.GatewayInitialize.FromString(
            base64.b64decode(json.loads(result.stdout)["native_initialize"])
        )
        self.assertEqual(
            (len(config.skills), config.source_profile_sha256.hex()), (766, profile_digest())
        )
        source = ROOT / "demo/swarm/assets/construction-full-worksite-carrier-v4"
        with tempfile.TemporaryDirectory(prefix="carrier-v4-scene-", dir="/tmp") as temporary:
            root = Path(temporary).resolve()
            settings = root / "settings.json"
            settings.write_text(
                json.dumps(
                    dict(
                        workspace=str(root / "cache"),
                        scene_root=str(source),
                        allow_dependency_download=False,
                        max_asset_bytes=16 * 1024**2,
                        max_total_asset_bytes=32 * 1024**2,
                        max_scene_extent_m=100,
                    )
                )
            )
            imported = import_assets(source / "scene-package.json", settings)
            actual = validate_scene(
                Path(imported["asset_root"]),
                config,
                hashlib.sha256(config.SerializeToString(deterministic=True)).digest(),
            )
            self.assertEqual(actual.sha256, profile_digest())
        for version, expected in (
            ("engram.swarm-demo/execution-profile.v6", "error"),
            ("engram.swarm-demo/execution-profile.v7", "ready"),
        ):
            with tempfile.TemporaryDirectory(prefix="carrier-v4-native-", dir="/tmp") as temporary:
                host = NativeHost(temporary)
                try:
                    config.execution_profile_version = version
                    with host.client() as operator:
                        reply = operator.request("initialize", config)
                        self.assertEqual(reply.WhichOneof("result"), expected, str(reply))
                finally:
                    host.stop()

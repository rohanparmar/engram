"""Explicit full-carrier v3 composes v19 without broadening carrier authority."""

import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.composition import FULL_V19_PROFILE_SHA256, installed_full_routes
from tools.swarm.launch import new_identity


class NorthCarrierJoinTests(unittest.TestCase):
    def test_offline_v3_generation_is_exact_and_unknown_version_refuses(self):
        from tools.swarm.prepare_full_carrier import generate, V3_PROFILE_SHA256

        directory = (
            Path(__file__).resolve().parents[3] / "demo/swarm/physics/construction-full-carrier-v3"
        )
        before = {p.name: p.read_bytes() for p in directory.iterdir()}
        with self.assertRaisesRegex(ValueError, "unknown full-carrier authoring version"):
            generate(version=999)
        digest, _ = generate(version=3)
        self.assertEqual(digest, V3_PROFILE_SHA256)
        self.assertEqual(before, {p.name: p.read_bytes() for p in directory.iterdir()})

    def test_v3_retains_v2_handoff_and_joins_exact_v19_tail(self):
        from tools.swarm.prepare_full_carrier import V2_PROFILE_SHA256, V3_PROFILE_SHA256
        from engram_swarm.sim.composition import construction_service_components

        base = installed_full_routes(FULL_V19_PROFILE_SHA256)
        previous = installed_full_routes(V2_PROFILE_SHA256)
        current = installed_full_routes(V3_PROFILE_SHA256)
        old_parent = next(p for p in previous["parents"] if p["task_name"] == "solar-04.base")
        for before, after in zip(base["parents"], current["parents"], strict=True):
            if before["task_name"] == "solar-04.base":
                self.assertEqual(len(after["stages"]), 32)
                self.assertEqual(after["stages"][:13], before["stages"][:13])
                self.assertEqual(after["stages"][26:], before["stages"][13:])
                middle = old_parent["stages"][13:26]
                self.assertEqual(middle[-1]["target_xy_yaw"], [-6.5, 9.5, 0])
                middle[-1]["target_xy_yaw"] = [-6.5, 9.2, 0]
                self.assertEqual(after["stages"][13:26], middle)
                before["stages"] = after["stages"]
            self.assertEqual(before, after)
        self.assertEqual(current.pop("carrier_approach"), previous["carrier_approach"])
        self.assertEqual(base, current)
        before = construction_service_components(bytes.fromhex(FULL_V19_PROFILE_SHA256))
        after = construction_service_components(bytes.fromhex(V3_PROFILE_SHA256))
        self.assertEqual(before["profile"].robots, after["profile"].robots)
        self.assertEqual(
            before["profile"].zones, after["profile"].zones[: len(before["profile"].zones)]
        )

    def test_full_v3_material_has_original_goal_and_bounded_parent_ownership(self):
        from tools.swarm.prepare_full_carrier import V3_PROFILE_SHA256
        from tools.swarm.prepare_full_carrier_material import prepare_material

        material = prepare_material(
            new_identity("carrier-v3-material", valid_for_seconds=1800),
            profile_sha256=V3_PROFILE_SHA256,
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
        bindings = [
            wire.SimulationSkillBinding.FromString(base64.b64decode(raw))
            for raw in material["skills"]
        ]
        parent = [b for b in bindings if b.task_name == "solar-04.base"]
        self.assertEqual(len(parent), 32)
        self.assertEqual({b.robot_id for b in parent}, {parent[0].robot_id})
        self.assertEqual([b.stage.stage_name for b in parent if b.stage.completes_task], ["place"])
        self.assertEqual(
            [b.stage.stage_name for b in parent if b.HasField("carrier")],
            ["fork-place", "fork-carry", "fork-retrieve"],
        )
        approach = [b for b in bindings if b.task_name.startswith("approach-C2-carrier-")]
        self.assertEqual(len(approach), 9)
        self.assertTrue(all(not b.HasField("stage") for b in approach))
        self.assertNotEqual(approach[0].robot_id, parent[0].robot_id)

    @unittest.skipUnless(os.environ.get("ENGRAM_SWARM_LAUNCH_BINARY"), "compiled launcher required")
    def test_compiled_v3_requires_exact_v7_native_admission(self):
        from tools.swarm.prepare_full_carrier import V3_PROFILE_SHA256
        from tools.swarm.prepare_full_carrier_material import prepare_material
        from tests.swarm.gateway.test_transport import NativeHost

        identity = new_identity("carrier-v3-admission", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        identity["installed_material"] = prepare_material(
            identity, profile_sha256=V3_PROFILE_SHA256
        )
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
            (len(config.skills), config.source_profile_sha256.hex()), (766, V3_PROFILE_SHA256)
        )
        for version, expected in (
            ("engram.swarm-demo/execution-profile.v6", "error"),
            ("engram.swarm-demo/execution-profile.v7", "ready"),
        ):
            with (
                self.subTest(version=version),
                tempfile.TemporaryDirectory(prefix="carrier-v3-admit-", dir="/tmp") as directory,
            ):
                host = NativeHost(directory)
                try:
                    config.execution_profile_version = version
                    with host.client() as operator:
                        reply = operator.request("initialize", config)
                        self.assertEqual(reply.WhichOneof("result"), expected, str(reply))
                finally:
                    host.stop()

    def test_new_scene_import_binds_explicit_v3(self):
        import hashlib
        from engram_swarm.sim.bootstrap import validate_scene
        from tools.swarm.import_assets import import_assets
        from tools.swarm.prepare_full_carrier import V3_PROFILE_SHA256
        from tools.swarm.prepare_full_carrier_material import prepare_material

        source = (
            Path(__file__).resolve().parents[3]
            / "demo/swarm/assets/construction-full-worksite-carrier-v3"
        )
        with tempfile.TemporaryDirectory() as temporary:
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
            material = prepare_material(
                new_identity("carrier-v3-scene", valid_for_seconds=1800),
                profile_sha256=V3_PROFILE_SHA256,
            )
            config = wire.GatewayInitialize.FromString(
                base64.b64decode(material["native_initialize"])
            )
            actual = validate_scene(
                Path(imported["asset_root"]),
                config,
                hashlib.sha256(config.SerializeToString(deterministic=True)).digest(),
            )
            self.assertEqual(actual.sha256, V3_PROFILE_SHA256)

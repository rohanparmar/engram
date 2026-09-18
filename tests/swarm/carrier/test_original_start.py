"""Original-start carrier composition preserves the complete installed worksite."""

import json
import base64
import os
import subprocess
import tempfile
from pathlib import Path
import unittest


class OriginalStartCarrierTests(unittest.TestCase):
    @unittest.skipUnless(os.environ.get("ENGRAM_SWARM_LAUNCH_BINARY"), "compiled launcher required")
    def test_compiled_material_initializes_native_with_exact_v7_profile(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from tools.swarm.launch import new_identity
        from tools.swarm.prepare_full_carrier_material import prepare_material
        from tests.swarm.gateway.test_transport import NativeHost

        identity = new_identity("original-carrier-native-admission", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        identity["installed_material"] = prepare_material(identity)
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
        self.assertEqual(len(config.skills), 766)
        for version, expected in (
            ("engram.swarm-demo/execution-profile.v6", "error"),
            ("engram.swarm-demo/execution-profile.v7", "ready"),
        ):
            with (
                self.subTest(version=version),
                tempfile.TemporaryDirectory(
                    prefix="original-carrier-native-", dir="/tmp"
                ) as directory,
            ):
                host = NativeHost(directory)
                try:
                    config.execution_profile_version = version
                    with host.client() as operator:
                        reply = operator.request("initialize", config)
                        self.assertEqual(reply.WhichOneof("result"), expected, str(reply))
                finally:
                    host.stop()

    def test_full_material_retains_original_chain_and_separate_c2_authority(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from tools.swarm.launch import new_identity
        from tools.swarm.prepare_full_carrier_material import prepare_material

        material = prepare_material(
            new_identity("original-carrier-material", valid_for_seconds=1800)
        )
        skills = [
            wire.SimulationSkillBinding.FromString(base64.b64decode(s)) for s in material["skills"]
        ]
        parent = [s for s in skills if s.task_name == "solar-04.base"]
        approach = [s for s in skills if s.task_name.startswith("approach-C2-carrier-")]
        self.assertEqual(len(parent), 32)
        self.assertEqual(len(approach), 9)
        self.assertEqual({s.robot_id for s in parent}, {parent[0].robot_id})
        self.assertNotEqual(parent[0].robot_id, approach[0].robot_id)
        self.assertEqual([s.stage.stage_name for s in parent if s.stage.completes_task], ["place"])
        self.assertEqual(
            [s.stage.stage_name for s in parent if s.HasField("carrier")],
            ["fork-place", "fork-carry", "fork-retrieve"],
        )
        previous = []
        for binding in parent:
            self.assertEqual(list(binding.stage.required_predecessors), previous)
            previous = [binding.stage.stage_name]
        self.assertTrue(all(not s.HasField("stage") for s in approach))
        catalogue = wire.ConstructionPlanCatalogue.FromString(
            base64.b64decode(material["catalogue"])
        )
        nominal = wire.ConstructionPlanNominalInputs.FromString(
            base64.b64decode(material["nominal"])
        )
        self.assertEqual(
            (len(catalogue.tasks), len(catalogue.requirement_names), len(material["tasks"])),
            (34, 96, 98),
        )
        ancillary = {t.task_name: t for t in catalogue.ancillary_tasks}
        previous = []
        for binding in approach:
            self.assertEqual(list(ancillary[binding.task_name].required_predecessors), previous)
            previous = [binding.task_name]
        self.assertEqual(
            {t["task_name"] for t in material["tasks"]},
            {q.task_name for q in nominal.task_qualifications},
        )
        config = wire.GatewayInitialize.FromString(base64.b64decode(material["native_initialize"]))
        self.assertEqual(config.execution_profile_version, "engram.swarm-demo/execution-profile.v7")

    def test_c2_reaches_handoff_from_original_start_under_original_bounds(self):
        from tools.swarm.prepare_full_carrier import PROFILE_SHA256
        from engram_swarm.sim import MotionCommand, World
        from engram_swarm.sim.composition import (
            construction_service_components,
            installed_full_routes,
        )

        world = World(
            "original-start-carrier-approach",
            **construction_service_components(bytes.fromhex(PROFILE_SHA256)),
        )
        world.advance(500)
        before = world.energy_observation("C2").soc_fraction
        for stage in installed_full_routes(PROFILE_SHA256)["carrier_approach"]:
            command = MotionCommand(
                stage["stage_name"],
                "C2",
                "park",
                stage["zone_name"],
                stage["max_duration_ticks"],
                stage["max_speed_m_s"],
            )
            world.submit(command)
            for _ in range(76):
                world.advance(100)
                status = world.command_status(command.execution_id)
                if status.phase in {"COMPLETED", "STOPPED", "FAILED", "UNKNOWN"}:
                    break
            print(stage["stage_name"], world.tick, status, world.observe("C2"), flush=True)
            self.assertEqual(status.phase, "COMPLETED", status)
        self.assertLess(world.energy_observation("C2").soc_fraction, before)

    def test_installed_tuple_preserves_original_starts_goals_and_route_limits(self):
        from tools.swarm.prepare_full_carrier import PROFILE_SHA256
        from engram_swarm.sim.composition import (
            construction_service_components,
            installed_full_routes,
        )

        root = Path(__file__).resolve().parents[3]
        prior = json.loads(
            (root / "demo/swarm/physics/construction-full-v16/routes.json").read_bytes()
        )
        old_profile = json.loads(
            (root / "demo/swarm/physics/construction-full-v16/profile.json").read_bytes()
        )
        components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
        profile = components["profile"]
        self.assertEqual(
            [(r.name, list(r.start_xy_m), r.start_yaw_rad) for r in profile.robots],
            [(r["name"], r["start_xy_m"], r["start_yaw_rad"]) for r in old_profile["robots"]],
        )
        routes = installed_full_routes(PROFILE_SHA256)
        for key in (
            "goal_sha256",
            "design_sha256",
            "original_stock",
            "requirements",
            "finite_limits",
        ):
            self.assertEqual(routes[key], prior[key])
        self.assertEqual(len(routes["parents"]), 34)
        self.assertEqual(len(routes["requirements"]), 96)
        for before, after in zip(prior["parents"], routes["parents"], strict=True):
            if before["task_name"] != "solar-04.base":
                self.assertEqual(before, after)
                continue
            self.assertEqual(len(after["stages"]), 32)
            self.assertEqual(after["stages"][:13], before["stages"][:13])
            self.assertEqual(after["stages"][26:], before["stages"][13:])
            self.assertEqual(
                [s["stage_name"] for s in after["stages"][13:17]],
                ["fork-place", "fork-carry", "arm-follow", "fork-retrieve"],
            )
            self.assertFalse(any(s["completes_task"] for s in after["stages"][13:17]))
        self.assertEqual(components["carrier_supports"][0].part_name, "solar-04.base")
        self.assertEqual(
            components["pickup_lateral_targets"],
            (("rack-01.base", 0.25), ("solar-04.base", 0.35)),
        )
        self.assertTrue(components["loaded_settle_band_alignment"])
        self.assertTrue(components["loaded_stopped_target_settling"])
        self.assertEqual(len(components["pickup_clearance_part_names"]), 4)
        self.assertTrue(all(s["max_duration_ticks"] == 5000 for s in routes["carrier_approach"]))

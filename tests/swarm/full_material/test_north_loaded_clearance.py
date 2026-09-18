"""New corridor qualification; commissioned A1, original stock and installed energy."""

from dataclasses import asdict, replace
import json
import math
from pathlib import Path
import shutil
import tempfile
import unittest

from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.controllers.transport import LoadedTransportCommand
from engram_swarm.cad.types import Pose
from engram_swarm.sim import MotionCommand, World
from engram_swarm.sim.composition import (
    FULL_PROFILE_SHA256,
    INSTALLED_TUPLES,
    construction_service_components,
    installed_full_routes,
)
from tests.swarm.physics.test_construction import load_stock

ROOT = Path(__file__).resolve().parents[3]
V19 = ROOT / "demo/swarm/physics/construction-full-v19"


class NorthLoadedClearanceTests(unittest.TestCase):
    def test_offline_author_reproduces_exact_immutable_tuple(self):
        from tools.swarm.prepare_north_corridor import generate

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            base = root / "demo/swarm/physics/construction-full-v18"
            shutil.copytree(INSTALLED_TUPLES[FULL_PROFILE_SHA256][0], base)
            generate(root)
            generated = base.with_name("construction-full-v19")
            self.assertEqual(
                {p.name: p.read_bytes() for p in generated.iterdir()},
                {p.name: p.read_bytes() for p in V19.iterdir()},
            )

    def test_native_exact_v19_binding_admission_and_existing_refusals(self):
        from tests.swarm.full_material.test_gateway import native_material, rehash
        from tests.swarm.gateway.test_transport import NativeHost
        from engram_swarm.sim.composition import FULL_V19_PROFILE_SHA256

        config = native_material(profile_sha256=FULL_V19_PROFILE_SHA256)
        self.assertEqual(len(config.skills), 744)
        with tempfile.TemporaryDirectory(prefix="north-v19-admit-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    config.execution_profile_version = "engram.swarm-demo/execution-profile.v5"
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.WhichOneof("result"), "error", str(refused))
                    config.execution_profile_version = "engram.swarm-demo/execution-profile.v6"
                    floor = next(
                        r.binding
                        for r in config.skills
                        if r.binding.manipulation.support_target_name
                    )
                    floor.manipulation.support_target_pose.x_m += 0.1
                    rehash(floor)
                    refused = owner.request("initialize", config)
                    self.assertEqual(
                        refused.error.reason, "FLOOR_SUPPORT_TARGET_BINDING", str(refused)
                    )
                    floor.manipulation.support_target_pose.x_m -= 0.1
                    rehash(floor)
                    inspection = next(
                        r.binding for r in config.skills if r.binding.HasField("inspection")
                    )
                    support = next(
                        p
                        for p in inspection.inspection.parts
                        if p.minimum_floor_support_force_n > 0
                    )
                    minimum = support.minimum_floor_support_force_n
                    support.minimum_floor_support_force_n = 0.01
                    rehash(inspection)
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.error.reason, "INSPECTION_FLOOR_SUPPORT", str(refused))
                    support.minimum_floor_support_force_n = minimum
                    rehash(inspection)
                    reply = owner.request("initialize", config)
                    self.assertEqual(reply.WhichOneof("result"), "ready", str(reply))
                    self.assertFalse(reply.status.dispatch_fault)
            finally:
                host.stop()

    def test_v19_preserves_original_plan_except_two_loaded_corridors(self):
        from engram_swarm.sim.profiles import load_profile_bytes

        digest = load_profile_bytes((V19 / "profile.json").read_bytes()).sha256
        before = installed_full_routes(FULL_PROFILE_SHA256)
        after = installed_full_routes(digest)
        expected = {
            "solar-03.base": {
                "s12-A1-carry": [-8.55, 9.5, 0],
                "s13-A1-carry": [-6.5, 9.2, 0],
                "s14-A1-carry": [-4.25, 9.2, 0],
                "s15-A1-carry": [-2.0, 9.2, 0],
                "s16-A1-carry": [-2.0, 9.2, -math.pi / 2],
            },
            "solar-04.base": {
                "s13-A1-carry": [-6.5, 9.2, 0],
                "s14-A1-carry": [-2.75, 9.2, 0],
                "s15-A1-carry": [1.0, 9.2, 0],
                "s16-A1-carry": [1.0, 9.2, -math.pi / 2],
            },
        }
        for old, new in zip(before["parents"], after["parents"], strict=True):
            edits = expected.get(old["task_name"], {})
            previous = old.get("pickup_robot_poses", [{}])[0]
            previous_xy = [previous.get("x_m", 0), previous.get("y_m", 0)]
            for a, b in zip(old["stages"], new["stages"], strict=True):
                if a["stage_name"] in edits:
                    target = edits[a["stage_name"]]
                    self.assertEqual(b["target_xy_yaw"], target)
                    self.assertTrue(b["zone_name"].startswith("north-v19-"))
                    a["target_xy_yaw"] = target
                    a["zone_name"] = b["zone_name"]
                if b["operation"] == "loaded_transport":
                    self.assertLessEqual(math.dist(previous_xy, b["target_xy_yaw"][:2]), 4.0)
                if "target_xy_yaw" in b:
                    previous_xy = b["target_xy_yaw"][:2]
            self.assertEqual(old, new)
        self.assertEqual(before, after)
        components = construction_service_components(bytes.fromhex(digest))
        old_components = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        old_profile = asdict(old_components["profile"])
        new_profile = asdict(components["profile"])
        old_profile.pop("profile_id")
        new_profile.pop("profile_id")
        old_zones = old_profile.pop("zones")
        new_zones = new_profile.pop("zones")
        self.assertEqual(new_zones[: len(old_zones)], old_zones)
        self.assertEqual(old_profile, new_profile)
        old_stock = json.loads(
            (INSTALLED_TUPLES[FULL_PROFILE_SHA256][0] / "stock.json").read_bytes()
        )
        new_stock = json.loads((V19 / "stock.json").read_bytes())
        old_stock.pop("source_profile_sha256")
        new_stock.pop("source_profile_sha256")
        self.assertEqual(new_stock, old_stock)
        for name in ("battery.json", "energy.json", "charging.json"):
            self.assertEqual(
                (V19 / name).read_bytes(),
                (INSTALLED_TUPLES[FULL_PROFILE_SHA256][0] / name).read_bytes(),
            )

    def run_parent(self, digest, part="solar-03.base"):
        routes = installed_full_routes(digest)
        parent = next(p for p in routes["parents"] if p["task_name"] == part)
        material = construction_service_components(bytes.fromhex(digest))
        parent_index = routes["parents"].index(parent)
        start = routes["parents"][parent_index - 1]["final_robot_poses"][0]
        # Empty A1 and preceding base floor prerequisites are commissioned
        # before construction, not claimed executed. All original part geometry,
        # pack mappings and mechanism defaults stay; no state is restored.
        profile = replace(
            material["profile"],
            robots=tuple(
                replace(
                    robot, start_xy_m=(start["x_m"], start["y_m"]), start_yaw_rad=start["yaw_rad"]
                )
                if robot.name == "A1"
                else robot
                for robot in material["profile"].robots
            ),
        )
        stock = json.loads((INSTALLED_TUPLES[digest][0] / "stock.json").read_bytes())
        stock["source_profile_sha256"] = profile.sha256
        material.update(profile=profile, construction=load_stock(json.dumps(stock).encode()))
        preceding = {p["part_name"]: p["target_pose"] for p in routes["parents"][:parent_index]}
        material["construction"] = replace(
            material["construction"],
            parts=tuple(
                replace(
                    p,
                    pose=Pose(
                        tuple(preceding[p.part.part_name]["xyz_m"]),
                        tuple(preceding[p.part.part_name]["quaternion_xyzw"]),
                    ),
                )
                if p.part.part_name in preceding
                else p
                for p in material["construction"].parts
            ),
        )
        world = World("north-loaded-component", **material)
        world.advance(500)
        self.assertTrue(world.mounted_pack_bodies("A1"))
        energy_before = world.energy_observation("A1")
        print("NORTH_ENERGY_START", json.dumps(asdict(energy_before)), flush=True)
        for stage in parent["stages"]:
            operation = stage["operation"]
            key = part + "-" + stage["stage_name"]
            if operation == "navigate":
                command = MotionCommand(
                    key,
                    "A1",
                    "park",
                    stage["zone_name"],
                    stage["max_duration_ticks"],
                    stage["max_speed_m_s"],
                )
                world.submit(command)
                observe, expected = world.command_status, "COMPLETED"
            elif operation == "loaded_transport":
                command = LoadedTransportCommand(
                    key,
                    ("A1",),
                    part,
                    stage["zone_name"],
                    stage["max_duration_ticks"],
                    stage["max_speed_m_s"],
                    stage["reverse"],
                )
                world.submit_transport(command)
                observe, expected = world.transport_status, "COMPLETED"
            else:
                self.assertIn(operation, {"pickup", "place"})
                command = ManipulationCommand(
                    key,
                    "A1",
                    operation,
                    part,
                    0,
                    parent["destination_name"] if operation == "place" else None,
                    30000,
                )
                world.submit_mechanism(command)
                observe, expected = (
                    world.mechanism_status,
                    "HELD" if operation == "pickup" else "PLACED",
                )
            print("NORTH_START", key, world.tick, flush=True)
            for _ in range(command.max_duration_ticks // 50 + 2):
                world.advance(50)
                status = observe(key)
                if status.phase in {"HELD", "PLACED", "COMPLETED", "FAILED", "STOPPED", "UNKNOWN"}:
                    break
            print(
                "NORTH_TERMINAL",
                json.dumps(
                    dict(
                        status=asdict(status),
                        public=asdict(world.observe("A1")),
                        mechanism=asdict(world.mechanism_observation("A1")),
                    )
                ),
                flush=True,
            )
            self.assertEqual(status.phase, expected, status)
        sample = world.manipulation_observation(
            "A1", part, part + ".grasp.0", parent["destination_name"]
        )
        print("NORTH_FINAL", json.dumps(asdict(sample)), flush=True)
        self.assertFalse(sample.grasp_connector_active)
        self.assertGreater(sample.support_contact_force_n, 0.05)
        self.assertLess(sample.support_position_error_m, 0.02)
        self.assertLess(sample.support_orientation_error_rad, math.radians(3))
        self.assertLess(sample.part_speed_m_s, 0.02)
        energy_after = world.energy_observation("A1")
        print("NORTH_ENERGY_END", json.dumps(asdict(energy_after)), flush=True)
        self.assertEqual(energy_after.pack_id, energy_before.pack_id)
        self.assertGreater(energy_after.soc_fraction, 0)
        self.assertLess(energy_after.soc_fraction, energy_before.soc_fraction)

    def test_original_solar03_pickup_carry_and_floor_release(self):
        from engram_swarm.sim.profiles import load_profile_bytes

        self.run_parent(load_profile_bytes((V19 / "profile.json").read_bytes()).sha256)

    def test_original_solar04_pickup_carry_and_floor_release(self):
        from engram_swarm.sim.profiles import load_profile_bytes

        self.run_parent(
            load_profile_bytes((V19 / "profile.json").read_bytes()).sha256, "solar-04.base"
        )


if __name__ == "__main__":
    unittest.main()

"""New corridor qualification; commissioned A1, original stock and installed energy."""

from dataclasses import asdict, replace
import json
import math
from pathlib import Path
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
        for name in ("battery.json", "energy.json", "charging.json"):
            self.assertEqual((V19 / name).read_bytes(), (INSTALLED_TUPLES[FULL_PROFILE_SHA256][0] / name).read_bytes())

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
                replace(robot, start_xy_m=(start["x_m"], start["y_m"]), start_yaw_rad=start["yaw_rad"])
                if robot.name == "A1" else robot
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
                replace(p, pose=Pose(tuple(preceding[p.part.part_name]["xyz_m"]), tuple(preceding[p.part.part_name]["quaternion_xyzw"])))
                if p.part.part_name in preceding else p
                for p in material["construction"].parts
            ),
        )
        world = World("north-loaded-component", **material)
        world.advance(500)
        self.assertTrue(world.mounted_pack_bodies("A1"))
        for stage in parent["stages"]:
            operation = stage["operation"]
            key = part + "-" + stage["stage_name"]
            if operation == "navigate":
                command = MotionCommand(key, "A1", "park", stage["zone_name"], stage["max_duration_ticks"], stage["max_speed_m_s"])
                world.submit(command)
                observe, expected = world.command_status, "COMPLETED"
            elif operation == "loaded_transport":
                command = LoadedTransportCommand(key, ("A1",), part, stage["zone_name"], stage["max_duration_ticks"], stage["max_speed_m_s"], stage["reverse"])
                world.submit_transport(command)
                observe, expected = world.transport_status, "COMPLETED"
            else:
                self.assertIn(operation, {"pickup", "place"})
                command = ManipulationCommand(key, "A1", operation, part, 0, parent["destination_name"] if operation == "place" else None, 30000)
                world.submit_mechanism(command)
                observe, expected = world.mechanism_status, "HELD" if operation == "pickup" else "PLACED"
            print("NORTH_START", key, world.tick, flush=True)
            for _ in range(command.max_duration_ticks // 50 + 2):
                world.advance(50)
                status = observe(key)
                if status.phase in {"HELD", "PLACED", "COMPLETED", "FAILED", "STOPPED", "UNKNOWN"}:
                    break
            print("NORTH_TERMINAL", json.dumps(dict(status=asdict(status), public=asdict(world.observe("A1")), mechanism=asdict(world.mechanism_observation("A1")))), flush=True)
            self.assertEqual(status.phase, expected, status)
        sample = world.manipulation_observation("A1", part, part + ".grasp.0", parent["destination_name"])
        print("NORTH_FINAL", json.dumps(asdict(sample)), flush=True)
        self.assertFalse(sample.grasp_connector_active)
        self.assertGreater(sample.support_contact_force_n, 0.05)
        self.assertLess(sample.support_position_error_m, 0.02)

    def test_original_solar03_pickup_carry_and_floor_release(self):
        from engram_swarm.sim.profiles import load_profile_bytes

        self.run_parent(load_profile_bytes((V19 / "profile.json").read_bytes()).sha256)


if __name__ == "__main__":
    unittest.main()

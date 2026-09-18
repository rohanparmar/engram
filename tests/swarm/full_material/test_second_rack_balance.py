"""Exact second-rack balance and reserve clearance; original goals and limits retained."""

import json
from pathlib import Path
import unittest

from engram_swarm.sim.composition import (
    FULL_V17_PROFILE_SHA256,
    construction_service_components,
    installed_full_routes,
)


class SecondRackBalanceTests(unittest.TestCase):
    def test_final_loaded_turn_clears_parked_reserve_without_moving_goal(self):
        routes = installed_full_routes(FULL_V17_PROFILE_SHA256)
        parent = next(p for p in routes["parents"] if p["task_name"] == "rack-02.base")
        self.assertEqual(parent["target_pose"]["xyz_m"], [-2.0, 3.0, 0.0])
        self.assertEqual(parent["final_robot_poses"][0]["y_m"], 2.6)
        for stage in parent["stages"][-4:-1]:
            self.assertAlmostEqual(stage["target_xy_yaw"][1], 2.6)
            self.assertEqual(stage["max_duration_ticks"], 30000)

    def test_only_second_rack_balance_corridor_and_derived_departure_change(self):
        components = construction_service_components(bytes.fromhex(FULL_V17_PROFILE_SHA256))
        self.assertEqual(
            components["pickup_lateral_targets"],
            (("rack-01.base", 0.25), ("rack-02.base", 0.25)),
        )
        root = Path(__file__).resolve().parents[3]
        before = json.loads(
            (root / "demo/swarm/physics/construction-full-v16/routes.json").read_bytes()
        )
        after = installed_full_routes(FULL_V17_PROFILE_SHA256).copy()
        self.assertEqual(
            after.pop("pickup_lateral_targets"),
            {
                "rack-01.base": 0.25,
                "rack-02.base": 0.25,
            },
        )
        self.assertEqual(before.pop("pickup_lateral_targets"), {"rack-01.base": 0.25})
        before["schema_version"] = "engram.swarm-demo/full-stock-candidate.v5"
        rack = next(p for p in before["parents"] if p["task_name"] == "rack-02.base")
        rack["final_robot_poses"][0]["y_m"] = 2.6
        for leg in rack["loaded_route"][-3:]:
            leg["target_xy_yaw"][1] = 2.6
        for stage in rack["stages"]:
            if stage["stage_name"] == "s20-A1-carry":
                stage["target_xy_yaw"][1] = 6.05
            elif stage["stage_name"] == "s21-A1-carry":
                stage["target_xy_yaw"][1] = 2.5999999999999996
            elif stage["stage_name"] in {"s22-A1-carry", "s23-A1-carry"}:
                stage["target_xy_yaw"][1] = 2.6
        solar = next(p for p in before["parents"] if p["task_name"] == "solar-01.base")
        solar["pickup_waypoints"]["A1"][0][1] = 2.6
        solar["stages"][0]["target_xy_yaw"][1] = 2.6
        self.assertEqual(after, before)

    def test_new_profile_retains_inner_navigation_acquisition(self):
        from engram_swarm.sim import World
        from engram_swarm.sim.controllers import DriveController, MotionCommand
        from engram_swarm.sim.profiles import Zone

        world = World(
            "second-rack-inner-acquisition",
            **construction_service_components(bytes.fromhex(FULL_V17_PROFILE_SHA256)),
        )
        sample = world.observe("A1")
        zone = Zone(
            "fixture-target",
            sample.pose.x_m + 0.75 * world.profile.position_tolerance_m,
            sample.pose.y_m,
            sample.pose.yaw_rad,
        )
        controller = DriveController(
            MotionCommand("fixture", "A1", "park", zone.name, 5000, 0.45), 0
        )
        controller.update(sample, zone, world.profile, 0)
        self.assertGreater(controller.linear_setpoint, 0)

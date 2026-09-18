"""Offline route segmentation preserves travel heading between corridor corners."""

import math
import unittest

from tools.swarm.construction_routes import expand_routes


class FullRouteTests(unittest.TestCase):
    def test_departure_from_second_base_turns_south_before_west_and_north(self):
        plan, _ = expand_routes()
        parent = next(p for p in plan["parents"] if p["task_name"] == "solar-01.base")
        points = [s["target_xy_yaw"] for s in parent["stages"][:8]]
        self.assertEqual(points[0], [-2.95, 3.0, -math.pi / 2])
        self.assertEqual(points[1], [-2.95, 2.0, -math.pi / 2])
        self.assertEqual(points[2], [-2.95, 2.0, -math.pi])
        self.assertEqual(points[3], [-4.725, 2.0, -math.pi])
        self.assertEqual(points[4], [-4.725, 2.0, math.pi / 2])
        self.assertEqual(points[7], [-4.725, 5.4, math.pi])
        self.assertTrue(all(s["max_duration_ticks"] == 5000 for s in parent["stages"][:8]))

    def test_stow_is_enabled_only_by_the_new_installed_tuple(self):
        from engram_swarm.sim.composition import (
            FULL_PROFILE_SHA256,
            FULL_V5_PROFILE_SHA256,
            construction_service_components,
        )

        self.assertTrue(
            construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))[
                "stow_after_release"
            ]
        )
        self.assertFalse(
            construction_service_components(bytes.fromhex(FULL_V5_PROFILE_SHA256))[
                "stow_after_release"
            ]
        )

    def test_loaded_north_transit_reserves_clearance_before_the_static_post(self):
        plan, _ = expand_routes()
        second = next(p for p in plan["parents"] if p["task_name"] == "rack-02.base")
        east = [
            s
            for s in second["stages"]
            if s["operation"] == "loaded_transport"
            and not s["reverse"]
            and s["target_xy_yaw"][2] == 0
            and s["target_xy_yaw"][0] > -4.5
        ]
        self.assertTrue(east)
        # The actual rack half-width, post face at Y=10.35 and finite braking
        # margin require room beyond the failed 5 cm surface gap at Y=9.8.
        self.assertTrue(all(s["target_xy_yaw"][1] <= 9.5 for s in east))
        # L1 approaches become separate ancillary parents in material generation.
        self.assertLessEqual(
            max(
                sum(
                    not (s["operation"] == "navigate" and s["robot_name"] == "L1")
                    for s in p["stages"]
                )
                for p in plan["parents"]
            ),
            32,
        )

    def test_rack_second_base_approaches_unchanged_goal_around_parked_replacement(self):
        plan, _ = expand_routes()
        second = next(p for p in plan["parents"] if p["task_name"] == "rack-02.base")
        self.assertEqual(second["target_pose"]["xyz_m"], [-2.0, 3.0, 0.0])
        self.assertEqual(
            second["final_robot_poses"], [dict(robot_name="A1", x_m=-2.95, y_m=3.0, yaw_rad=0.0)]
        )
        last = [s for s in second["stages"] if s["operation"] == "loaded_transport"][-1]
        self.assertEqual(last["target_xy_yaw"], [-2.95, 3.0, 0.0])
        self.assertEqual(last["max_speed_m_s"], 0.05)
        self.assertEqual(last["max_duration_ticks"], 30000)
        self.assertFalse(any(s["robot_name"] == "C3" for p in plan["parents"] for s in p["stages"]))

    def test_final_corner_has_separate_translation_and_rotation(self):
        plan, _ = expand_routes()
        corner = [
            s for s in plan["parents"][0]["stages"] if s.get("target_xy_yaw", [])[:2] == [-6.5, 5.4]
        ]
        self.assertEqual([s["target_xy_yaw"][2] for s in corner], [math.pi, math.pi / 2])

    def test_empty_reversal_is_a_separate_bounded_turn(self):
        plan, _ = expand_routes()
        second_base = plan["parents"][1]
        first = second_base["stages"][0]
        self.assertEqual(first["target_xy_yaw"], [-6.0, 3.95, math.pi / 2])
        self.assertEqual(first["max_duration_ticks"], 5000)

    def test_declared_loaded_limits_preserve_finite_stock_clearance(self):
        plan, _ = expand_routes()
        self.assertEqual(plan["loaded_single_yaw_rate_rad_s"], 0.08)
        for parent in plan["parents"]:
            for stage in parent["stages"]:
                if stage["operation"] != "loaded_transport":
                    continue
                expected = (
                    0.10 if len(parent["worker_names"]) == 2 else 0.05 if stage["reverse"] else 0.12
                )
                if parent["task_name"] == "rack-02.base" and stage["target_xy_yaw"] == [
                    -2.95,
                    3.0,
                    0.0,
                ]:
                    expected = 0.05
                if parent["task_name"] == "solar-01.mast" and stage["target_xy_yaw"] in (
                    [-8.0, 5.4, math.pi],
                    [-8.0, 6.05, math.pi / 2],
                ):
                    expected = 0.05
                self.assertEqual(stage["max_speed_m_s"], expected)

    def test_intermediate_westbound_waypoints_do_not_turn_to_next_corridor(self):
        plan, _ = expand_routes()
        rack = plan["parents"][0]
        self.assertEqual(rack["task_name"], "rack-01.base")
        stages = [
            s
            for s in rack["stages"]
            if s.get("target_xy_yaw", [0, 0])[1] == 5.4 and s.get("target_xy_yaw", [0])[0] < -1
        ]
        self.assertEqual(stages[0]["target_xy_yaw"], [-2.833333333333333, 5.4, math.pi])
        self.assertEqual(stages[1]["target_xy_yaw"], [-4.666666666666666, 5.4, math.pi])
        self.assertEqual(stages[2]["target_xy_yaw"], [-6.5, 5.4, math.pi])

"""Offline route segmentation preserves travel heading between corridor corners."""

import math
import unittest

from tools.swarm.construction_routes import expand_routes


class FullRouteTests(unittest.TestCase):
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
                self.assertEqual(stage["max_speed_m_s"], expected)

    def test_intermediate_westbound_waypoints_do_not_turn_to_next_corridor(self):
        plan, _ = expand_routes()
        rack = plan["parents"][0]
        self.assertEqual(rack["task_name"], "rack-01.base")
        stages = rack["stages"]
        self.assertEqual(stages[1]["target_xy_yaw"], [-2.833333333333333, 5.4, math.pi])
        self.assertEqual(stages[2]["target_xy_yaw"], [-4.666666666666666, 5.4, math.pi])
        self.assertEqual(stages[3]["target_xy_yaw"], [-6.5, 5.4, math.pi / 2])

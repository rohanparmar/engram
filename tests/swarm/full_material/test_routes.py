"""Offline route segmentation preserves travel heading between corridor corners."""

import math
import unittest

from tools.swarm.construction_routes import expand_routes


class FullRouteTests(unittest.TestCase):
    def test_intermediate_westbound_waypoints_do_not_turn_to_next_corridor(self):
        plan, _ = expand_routes()
        rack = plan["parents"][0]
        self.assertEqual(rack["task_name"], "rack-01.base")
        stages = rack["stages"]
        self.assertEqual(stages[1]["target_xy_yaw"], [-2.833333333333333, 5.4, math.pi])
        self.assertEqual(stages[2]["target_xy_yaw"], [-4.666666666666666, 5.4, math.pi])
        self.assertEqual(stages[3]["target_xy_yaw"], [-6.5, 5.4, math.pi / 2])

"""A separately bounded empty turn keeps the original return target and guards."""

import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[3]
V20 = ROOT / "demo/swarm/physics/construction-full-v20"
V21 = ROOT / "demo/swarm/physics/construction-full-v21"


class MastReturnTests(unittest.TestCase):
    def test_only_one_bounded_intermediate_empty_turn_is_added(self):
        before = json.loads((V20 / "routes.json").read_bytes())
        after = json.loads((V21 / "routes.json").read_bytes())
        parent = next(p for p in after["parents"] if p["task_name"] == "solar-02.mast")
        self.assertEqual(parent["stages"].pop(0), {
            "stage_name": "empty-return-east",
            "robot_name": "A1",
            "operation": "navigate",
            "zone_name": "mast-return-v21-east",
            "reverse": False,
            "target_xy_yaw": [-8.0, 6.05, 0.0],
            "max_duration_ticks": 5000,
            "max_speed_m_s": 0.45,
            "completes_task": False,
        })
        self.assertEqual(parent["stages"][0]["stage_name"], "s00-A1-navigate")
        self.assertEqual(before, after)
        old_profile = json.loads((V20 / "profile.json").read_bytes())
        new_profile = json.loads((V21 / "profile.json").read_bytes())
        old_profile.pop("profile_id")
        self.assertEqual(new_profile.pop("profile_id"), "engram.swarm.construction-full.v21")
        self.assertEqual(new_profile["zones"].pop(), {
            "name": "mast-return-v21-east", "x_m": -8.0, "y_m": 6.05, "yaw_rad": 0.0,
        })
        self.assertEqual(old_profile, new_profile)
        for name in ("battery.json", "energy.json", "charging.json"):
            self.assertEqual((V20 / name).read_bytes(), (V21 / name).read_bytes())


if __name__ == "__main__":
    unittest.main()

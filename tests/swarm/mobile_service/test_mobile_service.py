"""Native mobile service; no compile-time recipient anchor."""

import hashlib
from pathlib import Path
import unittest
from engram_swarm.sim.batteries import MobileBatteryLayout
from engram_swarm.sim.mechanisms import Mechanisms
from engram_swarm.sim.world import World

ROOT = Path(__file__).resolve().parents[3]


def layout():
    raw = (ROOT / "demo/swarm/battery/mobile-service-v1.json").read_bytes()
    return MobileBatteryLayout.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())


def make_world():
    selected = layout()
    raw = (ROOT / "demo/swarm/robots/mechanisms-v1.json").read_bytes()
    return World(
        "mobile-service",
        profile=selected.world_profile(),
        mechanisms=Mechanisms.load(
            raw, expected_sha256=selected.configuration["mechanism_profile_sha256"]
        ),
        battery_layout=selected,
    )


class MobileServiceTests(unittest.TestCase):
    def test_seven_packs_are_body_mounted_and_recipient_stand_starts_inactive(self):
        world = make_world()
        state = world.checkpoint_state()
        import mujoco

        model = mujoco.MjModel.from_binary_path("mobile.mjb", {"mobile.mjb": state.model_mjb})
        self.assertGreaterEqual(model.joint("C1.free").id, 0)
        self.assertEqual(model.eq_active0[model.equality("C1.service-stand").id], 0)
        for name in ("C1", "C2", "C3", "A1", "L1", "I1", "S1"):
            self.assertEqual(
                model.site("bay-connector." + name).bodyid[0], model.body(name + ".base").id
            )
            self.assertEqual(model.body("part.pack-" + name).mass[0], 4)
        self.assertEqual(sum(model.eq_active0), 7)

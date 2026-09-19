"""Original mast stock, explicit preceding empty-arm posture commissioning."""

from dataclasses import replace
import json
from pathlib import Path
import unittest

import mujoco
import numpy as np

from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.controllers.transport import LoadedTransportCommand
from engram_swarm.sim import MotionCommand, World
from engram_swarm.sim.composition import (
    FULL_DIRECTORY,
    FULL_PROFILE_SHA256,
    construction_service_components,
)
from engram_swarm.sim.profiles import Zone
from tests.swarm.physics.test_construction import load_stock


class MastPickupTests(unittest.TestCase):
    def world(self, *, clearance=True):
        material = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        profile = material["profile"]
        profile = replace(
            profile,
            robots=tuple(
                replace(
                    robot,
                    start_xy_m=(-7.3048627544463365, 3.212494862751111),
                    start_yaw_rad=-3.092732930268936,
                ) if robot.name == "A1" else robot
                for robot in profile.robots
            ),
            zones=profile.zones + (
                Zone("mast-pickup-component", -8.6, 2.9, np.pi),
                Zone("mast-retreat-component", -7.3, 2.9, np.pi),
            ),
        )
        stock = json.loads((FULL_DIRECTORY / "stock.json").read_bytes())
        stock["source_profile_sha256"] = profile.sha256
        material.update(profile=profile, construction=load_stock(json.dumps(stock).encode()))
        material["pickup_clearance_part_names"] = ("solar-01.mast",) if clearance else ()
        world = World("mast-pickup-component", **material)
        # Frozen before first tick: measured empty posture after the original
        # sixth-base release. No pose writes follow; original28 stock remains.
        target = np.array([
            0.09990211775049554, 0.0002496124276044457, -1.0650025493391266,
            -0.0001953744173587946, -5.164707085724817e-08, 1.57702020088126,
        ])
        world._data.qpos[world._manipulation.qadr["A1"]] = target
        world._manipulation.targets["A1"] = target.copy()
        mujoco.mj_forward(world._model, world._data)
        world.advance(500)
        return world

    def run_command(self, world, command, submit, observe, expected):
        submit(command)
        for _ in range(command.max_duration_ticks // 50 + 2):
            world.advance(50)
            status = observe(command.execution_id)
            if status.phase in {"HELD", "COMPLETED", "PLACED", "FAILED", "STOPPED", "UNKNOWN"}:
                break
        print(status, flush=True)
        self.assertEqual(status.phase, expected, status)

    def test_original_mast_pickup_and_loaded_egress_after_low_release(self):
        world = self.world()
        self.run_command(
            world, MotionCommand("approach", "A1", "park", "mast-pickup-component", 5000, .45),
            world.submit, world.command_status, "COMPLETED",
        )
        self.run_command(
            world, ManipulationCommand("pick", "A1", "pickup", "solar-01.mast", 0, None, 30000),
            world.submit_mechanism, world.mechanism_status, "HELD",
        )
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, "solar-01.mast")
        self.run_command(
            world, LoadedTransportCommand("egress", ("A1",), "solar-01.mast", "mast-retreat-component", 30000, .05, True),
            world.submit_transport, world.transport_status, "COMPLETED",
        )
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, "solar-01.mast")


if __name__ == "__main__":
    unittest.main()

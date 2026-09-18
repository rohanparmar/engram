"""Original mast stock, explicit preceding empty-arm posture commissioning."""

from dataclasses import asdict, replace
import json
import unittest

import mujoco
import numpy as np

from engram_swarm.cad.types import Pose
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
    def world(self, *, clearance=True, supporting_base=False):
        material = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        profile = material["profile"]
        profile = replace(
            profile,
            robots=tuple(
                replace(
                    robot,
                    start_xy_m=(-7.3048627544463365, 3.212494862751111),
                    start_yaw_rad=-3.092732930268936,
                )
                if robot.name == "A1"
                else robot
                for robot in profile.robots
            ),
            zones=profile.zones
            + (
                Zone("mast-pickup-component", -8.6, 2.9, np.pi),
                Zone("mast-retreat-component", -7.3, 2.9, np.pi),
            ),
        )
        stock = json.loads((FULL_DIRECTORY / "stock.json").read_bytes())
        stock["source_profile_sha256"] = profile.sha256
        material.update(profile=profile, construction=load_stock(json.dumps(stock).encode()))
        material["pickup_clearance_part_names"] = ("solar-01.mast",) if clearance else ()
        if supporting_base:
            # Component prerequisite commissioning before compilation only; this
            # is not proof of the preceding original six-parent route.
            material["construction"] = replace(
                material["construction"],
                parts=tuple(
                    replace(part, pose=Pose((-8.0, 7.0, 0.0), (0.0, 0.0, 0.0, 1.0)))
                    if part.part.part_name == "solar-01.base"
                    else part
                    for part in material["construction"].parts
                ),
            )
        world = World("mast-pickup-component", **material)
        # Frozen before first tick: measured empty posture after the original
        # sixth-base release. No pose writes follow; original28 stock remains.
        target = np.array(
            [
                0.09990211775049554,
                0.0002496124276044457,
                -1.0650025493391266,
                -0.0001953744173587946,
                -5.164707085724817e-08,
                1.57702020088126,
            ]
        )
        world._data.qpos[world._manipulation.qadr["A1"]] = target
        world._manipulation.targets["A1"] = target.copy()
        mujoco.mj_forward(world._model, world._data)
        world.advance(500)
        return world

    def run_command(self, world, command, submit, observe, expected):
        submit(command)
        previous = None
        for _ in range(command.max_duration_ticks // 50 + 2):
            world.advance(50)
            status = observe(command.execution_id)
            if status.phase != previous:
                print(
                    json.dumps(
                        dict(
                            tick=world.tick,
                            status=asdict(status),
                            mechanism=asdict(world.mechanism_observation("A1")),
                            public=asdict(world.observe("A1")),
                        )
                    ),
                    flush=True,
                )
                previous = status.phase
            if status.phase in {"HELD", "COMPLETED", "PLACED", "FAILED", "STOPPED", "UNKNOWN"}:
                break
        print(status, flush=True)
        self.assertEqual(status.phase, expected, status)

    def test_original_mast_pickup_and_loaded_egress_after_low_release(self):
        world = self.world()
        self.run_command(
            world,
            MotionCommand("approach", "A1", "park", "mast-pickup-component", 5000, 0.45),
            world.submit,
            world.command_status,
            "COMPLETED",
        )
        self.run_command(
            world,
            ManipulationCommand("pick", "A1", "pickup", "solar-01.mast", 0, None, 30000),
            world.submit_mechanism,
            world.mechanism_status,
            "HELD",
        )
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, "solar-01.mast")
        self.run_command(
            world,
            LoadedTransportCommand(
                "egress", ("A1",), "solar-01.mast", "mast-retreat-component", 30000, 0.05, True
            ),
            world.submit_transport,
            world.transport_status,
            "COMPLETED",
        )
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, "solar-01.mast")

    def test_original_mast_pickup_carry_and_supported_release(self):
        world = self.world(supporting_base=True)
        self.run_command(
            world,
            MotionCommand("approach", "A1", "park", "mast-pickup-component", 5000, 0.45),
            world.submit,
            world.command_status,
            "COMPLETED",
        )
        routes = json.loads((FULL_DIRECTORY / "routes.json").read_bytes())
        parent = next(p for p in routes["parents"] if p["task_name"] == "solar-01.mast")
        reached_pickup = False
        for stage in parent["stages"]:
            kind = stage["operation"]
            reached_pickup |= kind == "pickup"
            if not reached_pickup:
                continue
            key = "component-" + stage["stage_name"]
            if kind == "loaded_transport":
                command = LoadedTransportCommand(
                    key,
                    ("A1",),
                    parent["part_name"],
                    stage["zone_name"],
                    stage["max_duration_ticks"],
                    stage["max_speed_m_s"],
                    stage["reverse"],
                )
                self.run_command(
                    world, command, world.submit_transport, world.transport_status, "COMPLETED"
                )
            else:
                self.assertIn(kind, {"pickup", "place"})
                command = ManipulationCommand(
                    key,
                    "A1",
                    kind,
                    parent["part_name"],
                    0,
                    "solar-01.base-to-mast" if kind == "place" else None,
                    30000,
                )
                self.run_command(
                    world,
                    command,
                    world.submit_mechanism,
                    world.mechanism_status,
                    "PLACED" if kind == "place" else "HELD",
                )
        sample = world.manipulation_observation(
            "A1", "solar-01.mast", "solar-01.mast.grasp.0", "solar-01.base-to-mast"
        )
        print("FINAL_PUBLIC", json.dumps(asdict(sample)), flush=True)
        self.assertTrue(sample.support_connector_active and sample.support_connector_binding_valid)
        self.assertFalse(sample.grasp_connector_active)
        self.assertGreater(sample.support_contact_force_n, 0.05)
        self.assertLess(sample.support_position_error_m, 0.02)
        self.assertLess(sample.support_orientation_error_rad, 0.03)
        self.assertLess(sample.part_speed_m_s, 0.02)


if __name__ == "__main__":
    unittest.main()

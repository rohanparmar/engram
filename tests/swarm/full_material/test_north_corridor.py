"""Actual post/installed-pack clearance for authored empty approach stages.

A1 is commissioned at the preceding solar-03 final base pose. This is a local
route regression, not an original-start or complete construction qualification.
"""

from dataclasses import replace
import json
import unittest

from engram_swarm.sim import MotionCommand, World
from engram_swarm.sim.composition import (
    FULL_DIRECTORY,
    FULL_PROFILE_SHA256,
    construction_service_components,
)
from engram_swarm.sim.profiles import Zone
from tests.swarm.physics.test_construction import load_stock
from tools.swarm.construction_routes import expand_routes


class NativeNorthCorridorTests(unittest.TestCase):
    def test_authored_empty_approach_clears_actual_north_posts(self):
        plan, zones = expand_routes()
        previous = next(p for p in plan["parents"] if p["task_name"] == "solar-03.base")[
            "final_robot_poses"
        ][0]
        parent = next(p for p in plan["parents"] if p["task_name"] == "solar-04.base")
        components = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        profile = components["profile"]
        profile = replace(
            profile,
            robots=tuple(
                replace(
                    robot,
                    start_xy_m=(previous["x_m"], previous["y_m"]),
                    start_yaw_rad=previous["yaw_rad"],
                )
                if robot.name == "A1"
                else robot
                for robot in profile.robots
            ),
            zones=tuple(z for z in profile.zones if not z.name.startswith("full-route-"))
            + tuple(Zone(**z) for z in zones),
        )
        stock = json.loads((FULL_DIRECTORY / "stock.json").read_bytes())
        stock["source_profile_sha256"] = profile.sha256
        components.update(profile=profile, construction=load_stock(json.dumps(stock).encode()))
        world = World("north-corridor", **components)
        world.advance(500)
        for stage in parent["stages"]:
            if stage["operation"] != "navigate":
                break
            command = MotionCommand(
                stage["stage_name"],
                "A1",
                "park",
                stage["zone_name"],
                stage["max_duration_ticks"],
                stage["max_speed_m_s"],
            )
            world.submit(command)
            for _ in range((command.max_duration_ticks + 500) // 100):
                world.advance(100)
                status = world.command_status(command.execution_id)
                if status.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                    break
            print("north route", status, world.observe("A1").pose, flush=True)
            self.assertEqual(status.phase, "COMPLETED", status)
            self.assertTrue(world.mounted_pack_bodies("A1"))

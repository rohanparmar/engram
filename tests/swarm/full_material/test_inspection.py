"""Actual I1 ray observations: public measurements, never private goal grades."""

from dataclasses import replace
import unittest
import mujoco

from engram_swarm.sim import World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components


def sensor_world():
    components = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
    profile = replace(
        components["profile"],
        robots=tuple(
            replace(r, start_xy_m=(-12.3, 1.7), start_yaw_rad=1.5707963267948966)
            if r.name == "I1"
            else r
            for r in components["profile"].robots
        ),
    )
    components["profile"] = profile
    components["construction"] = replace(
        components["construction"], source_profile_sha256=profile.sha256
    )
    return World("declared-I1-approach", **components)


class PublicInspectionTests(unittest.TestCase):
    def test_actual_named_sensor_range_and_occlusion_are_required(self):
        world = sensor_world()
        reading = world.construction_inspection_reading("solar-01")
        self.assertEqual(reading["assembly_name"], "solar-01")
        self.assertEqual(len(reading["parts"]), 4)
        panel = next(p for p in reading["parts"] if p["part_name"] == "solar-01.panel")
        self.assertTrue(panel["visible"])
        self.assertLess(panel["view_range_m"], 3)
        self.assertTrue(panel["grasp_released"])
        self.assertNotIn("physical_checks_passed", reading)
        self.assertNotIn("status", reading)
        # Physical occluder diagnostic: repurpose one actual scene wall between
        # the declared sensor and stock before the next fresh ray observation.
        geom = next(
            world._model.geom(i)
            for i in range(world._model.ngeom)
            if world._model.geom(i).name == "west-wall"
        )
        geom.pos[:] = (-12.3, 2.5, 1.0)
        geom.size[:] = (2, 0.1, 1.5)
        mujoco.mj_forward(world._model, world._data)
        blocked = world.construction_inspection_reading("solar-01")
        panel = next(p for p in blocked["parts"] if p["part_name"] == "solar-01.panel")
        self.assertFalse(panel["visible"])
        self.assertEqual(panel["pose"], {})

    def test_out_of_range_parts_do_not_expose_hidden_pose_or_success(self):
        world = World(
            "far-inspection", **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        )
        before = world.tick
        reading = world.construction_inspection_reading("solar-01")
        self.assertEqual(world.tick, before)
        self.assertTrue(all(not p["visible"] and p["pose"] == {} for p in reading["parts"]))
        with self.assertRaisesRegex(ValueError, "UNKNOWN_ASSEMBLY"):
            world.construction_inspection_reading("invented-assembly")


class CompletedGeometryVisibilityTests(unittest.TestCase):
    def test_every_part_is_visible_from_each_declared_final_inspection_view(self):
        from pathlib import Path
        import json
        import math
        from engram_swarm.sim.composition import FULL_DIRECTORY, installed_full_routes
        from tests.swarm.physics.test_construction import load_stock

        plan = installed_full_routes()
        targets = {p["part_name"]: p["target_pose"] for p in plan["parents"] if p.get("part_name")}
        for assembly in (p for p in plan["parents"] if not p.get("part_name")):
            with self.subTest(assembly=assembly["task_name"]):
                components = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
                approach = next(
                    s for s in reversed(assembly["stages"]) if s["operation"] == "navigate"
                )["target_xy_yaw"]
                profile = replace(
                    components["profile"],
                    robots=tuple(
                        replace(r, start_xy_m=tuple(approach[:2]), start_yaw_rad=approach[2])
                        if r.name == "I1"
                        else r
                        for r in components["profile"].robots
                    ),
                )
                stock = json.loads((Path(FULL_DIRECTORY) / "stock.json").read_bytes())
                stock["source_profile_sha256"] = profile.sha256
                components.update(
                    profile=profile, construction=load_stock(json.dumps(stock).encode())
                )
                world = World("preassembled-visibility-only", **components)
                # Synthetic final-geometry sensor fixture, explicitly NOT an
                # assembly trajectory, stable structure or final evaluator pass.
                for name, target in targets.items():
                    body = world._model.body("part." + name)
                    address = int(world._model.jnt_qposadr[body.jntadr[0]])
                    world._data.qpos[address : address + 3] = target["xyz_m"]
                    x, y, z, w = target["quaternion_xyzw"]
                    world._data.qpos[address + 3 : address + 7] = [w, x, y, z]
                mujoco.mj_forward(world._model, world._data)
                before = world.tick
                reading = world.construction_inspection_reading(assembly["task_name"])
                self.assertEqual(world.tick, before)
                self.assertEqual(
                    len(reading["parts"]), 4 if assembly["task_name"].startswith("solar") else 6
                )
                for part in reading["parts"]:
                    self.assertTrue(part["visible"], part["part_name"])
                    self.assertTrue(math.isfinite(part["view_range_m"]))
                    self.assertLess(part["view_range_m"], 3.0)

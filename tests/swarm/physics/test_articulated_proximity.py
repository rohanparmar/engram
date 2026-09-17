"""Public ideal proximity excludes self links and still detects foreign geometry.

The fixture injects only the measured released-arm posture before sensing. It
is a sensor regression, not positive actuation or construction acceptance.
"""

import json
import math
import unittest

import mujoco

from engram_swarm.sim import World
from engram_swarm.sim.composition import (
    FULL_V10_PROFILE_SHA256,
    FULL_PROFILE_SHA256,
    construction_service_components,
)
from engram_swarm.sim.profiles import PhysicsError


class ArticulatedProximityTests(unittest.TestCase):
    def test_only_new_installed_tuple_declares_subtree_filter(self):
        self.assertTrue(
            construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))[
                "proximity_self_filter"
            ]
        )
        self.assertFalse(
            construction_service_components(bytes.fromhex(FULL_V10_PROFILE_SHA256))[
                "proximity_self_filter"
            ]
        )

    def test_legacy_profile_keeps_exact_body_exclusion(self):
        world = self.fixture()
        self.assertAlmostEqual(world.observe("A1").proximity[1].range_m, 0.7254235519313661)

    def test_own_released_arm_does_not_hide_foreign_robot(self):
        world = self.fixture(proximity_self_filter=True)
        self.assert_foreign_robot_visible(world)

    def test_foreign_mesh_behind_arm_retains_native_surface_distance(self):
        world = self.fixture(proximity_self_filter=True)
        self.move_fixture_body(world, "L1.base", (5, 4, 0.22, 1, 0, 0, 0))
        self.move_fixture_body(world, "part.solar-01.base", (0.5, 4, 0.23, 1, 0, 0, 0))
        with_arm = world.observe("A1").proximity[1].range_m
        # Clear only the self-link fixture; the normal native ray now reaches
        # the same CAD mesh directly. This is independent differential evidence.
        for axis in ("x", "y", "z", "roll", "pitch", "yaw"):
            world._data.qpos[int(world._model.joint("A1.arm." + axis).qposadr[0])] = 0
        mujoco.mj_forward(world._model, world._data)
        self.assertAlmostEqual(with_arm, 1.44, places=7)
        self.assertEqual(with_arm, world.observe("A1").proximity[1].range_m)

    def test_actual_stop_posture_sees_north_wall_and_keeps_side_rays(self):
        world = self.fixture(proximity_self_filter=True)
        self.move_fixture_body(
            world,
            "A1.base",
            (
                -8.021387004220319,
                8.320882652141268,
                0.2199879722065664,
                0.7043218099887759,
                7.445246599718482e-05,
                4.718726670426256e-05,
                0.7098808211272688,
            ),
        )
        sample = world.observe("A1")
        # Authored north-wall near face is y=10.85. Horizontal ray geometry
        # gives the forward distance; side rays were never occluded by self.
        expected = (10.85 - sample.pose.y_m) / math.sin(sample.pose.yaw_rad)
        self.assertAlmostEqual(sample.proximity[1].range_m, expected, places=8)
        self.assertAlmostEqual(sample.proximity[0].range_m, 2.653893562659393, places=8)
        self.assertAlmostEqual(sample.proximity[2].range_m, 2.64101664736244, places=8)

    def test_nearer_foreign_obstacle_is_not_filtered(self):
        world = self.fixture(proximity_self_filter=True)
        self.move_fixture_body(world, "L1.base", (-0.05, 4, 0.22, 1, 0, 0, 0))
        self.assertAlmostEqual(world.observe("A1").proximity[1].range_m, 0.54, places=9)

    def test_nonfinite_foreign_geometry_stops_controls(self):
        world = self.fixture(proximity_self_filter=True)
        world._data.ctrl[:] = 0.1
        world._model.geom_rbound[world._model.geom("L1.chassis").id] = math.nan
        with self.assertRaises(PhysicsError) as error:
            world.observe("A1")
        self.assertEqual(error.exception.reason, "NONFINITE_RAY_GEOMETRY")
        self.assertFalse(world._data.ctrl.any())
        with self.assertRaises(PhysicsError):
            world.step(1)

    def test_nonfinite_foreign_rotation_cannot_hide_an_obstacle(self):
        world = self.fixture(proximity_self_filter=True)
        world._data.ctrl[:] = 0.1
        world._data.geom_xmat[world._model.geom("L1.chassis").id].fill(math.nan)
        with self.assertRaises(PhysicsError) as error:
            world.observe("A1")
        self.assertEqual(error.exception.reason, "NONFINITE_RAY_GEOMETRY")
        self.assertFalse(world._data.ctrl.any())
        with self.assertRaises(PhysicsError):
            world.step(1)

    def test_nonfinite_foreign_rotation_without_self_hit_also_stops(self):
        world = self.fixture(proximity_self_filter=True)
        for axis in ("x", "y", "z", "roll", "pitch", "yaw"):
            world._data.qpos[int(world._model.joint("A1.arm." + axis).qposadr[0])] = 0
        mujoco.mj_forward(world._model, world._data)
        world._data.ctrl[:] = 0.1
        world._data.geom_xmat[world._model.geom("L1.chassis").id].fill(math.nan)
        with self.assertRaises(PhysicsError) as error:
            world.observe("A1")
        self.assertEqual(error.exception.reason, "NONFINITE_RAY_GEOMETRY")
        self.assertFalse(world._data.ctrl.any())
        with self.assertRaises(PhysicsError):
            world.step(1)

    def test_nonfinite_own_geometry_rotation_stops_before_native_ray(self):
        world = self.fixture(proximity_self_filter=True)
        world._data.geom_xmat[world._model.geom("A1.arm.pitch").id].fill(math.nan)
        with self.assertRaises(PhysicsError) as error:
            world.observe("A1")
        self.assertEqual(error.exception.reason, "NONFINITE_RAY_GEOMETRY")

    def test_nonfinite_own_pose_sensor_stops_before_native_ray(self):
        for value in (math.nan, math.inf):
            with self.subTest(value=value):
                world = self.fixture(proximity_self_filter=True)
                sensor = world._model.sensor("A1.quaternion")
                address = int(sensor.adr[0])
                # Nonzero yaw avoids relying on an unrelated inf*0 NaN.
                world._data.sensordata[address : address + 4] = (value, 0, 0, 0.7)
                with self.assertRaises(PhysicsError) as error:
                    world.observe("A1")
                self.assertEqual(error.exception.reason, "NONFINITE_RAY_GEOMETRY")

    def test_sensor_version_is_retained_in_public_sample_and_checkpoint(self):
        world = self.fixture(proximity_self_filter=True)
        sample = world.observe("A1")
        self.assertEqual(sample.sensor_profile_id, "engram.swarm.ideal-own-subtree-rays-contact.v2")
        self.assertEqual(
            json.loads(world.checkpoint_state().metadata_json)["sensor_profile_id"],
            sample.sensor_profile_id,
        )

    @staticmethod
    def move_fixture_body(world, name, pose):
        body = world._model.body(name).id
        address = int(world._model.jnt_qposadr[world._model.body_jntadr[body]])
        world._data.qpos[address : address + 7] = pose
        mujoco.mj_forward(world._model, world._data)

    def fixture(self, **options):
        world = World(
            "articulated-proximity-fixture",
            **{
                **construction_service_components(bytes.fromhex(FULL_V10_PROFILE_SHA256)),
                **options,
            },
        )
        # Actual stopped A1 posture at the retained v10 fourth-parent stop.
        posture = (
            0.0999183593962032,
            0.00019466397967948305,
            -1.0650027667182373,
            -0.0001954324907258272,
            -2.834220032047702e-8,
            1.5787496336359919,
        )
        for axis, value in zip(("x", "y", "z", "roll", "pitch", "yaw"), posture):
            address = int(world._model.joint("A1.arm." + axis).qposadr[0])
            world._data.qpos[address] = value
        mujoco.mj_forward(world._model, world._data)
        return world

    def assert_foreign_robot_visible(self, world):
        before = (
            world._data.qpos.tobytes(),
            world._data.qvel.tobytes(),
            world._model.geom_group.tobytes(),
            world._model.geom_rgba.tobytes(),
        )
        sample = world.observe("A1")
        # Original starts: A1.x=-1, L1.x=1, L1 chassis half-length=.41.
        self.assertAlmostEqual(sample.proximity[1].range_m, 1.59, places=9)
        self.assertEqual(world.tick, 0)
        self.assertEqual(
            before,
            (
                world._data.qpos.tobytes(),
                world._data.qvel.tobytes(),
                world._model.geom_group.tobytes(),
                world._model.geom_rgba.tobytes(),
            ),
        )


if __name__ == "__main__":
    unittest.main()

"""Exact mounted-pack ownership never suppresses unrelated physical contacts."""

import unittest
import mujoco
from engram_swarm.sim import MotionCommand
from tests.swarm.composition.test_world import make_world


class MountedPackTests(unittest.TestCase):
    def test_real_mounted_pack_is_internal_and_unladen_drive_can_start(self):
        world = make_world()
        world.advance(500)
        for robot in ("C1", "A1", "L1"):
            self.assertEqual(world.expected_mounted_pack(robot), "pack-" + robot)
            self.assertEqual(
                world.mounted_pack_bodies(robot), (world._model.body("part.pack-" + robot).id,)
            )
            self.assertEqual(len(world.mounted_pack_contacts(robot)), 1)
            self.assertEqual(world.observe(robot).non_support_contact_count, 0)
        start = world.observe("C1").pose
        command = MotionCommand("mounted-drive", "C1", "navigate", "work-c1", 5000, 0.1)
        world.submit(command)
        world.advance(1000)
        self.assertNotEqual(world.command_status(command.execution_id).phase, "UNKNOWN")
        end = world.observe("C1").pose
        self.assertGreater(abs(end.x_m - start.x_m) + abs(end.y_m - start.y_m), 0.02)
        world._data.eq_active[world._model.equality("bay-latch.C1.pack-C1").id] = 0
        world.advance()
        self.assertEqual(world.command_status(command.execution_id).phase, "UNKNOWN")
        self.assertEqual(world.command_status(command.execution_id).reason, "MOUNTED_PACK_LOST")
        self.assertEqual(world.mounted_pack_bodies("C1"), ())

    def test_active_wrong_binding_or_lost_contact_never_grants_body_ownership(self):
        world = make_world()
        world.advance(500)
        self.assertTrue(world.mounted_pack_bodies("A1"))
        latch = world._model.equality("bay-latch.A1.pack-A1").id
        original = world._model.eq_obj2id[latch]
        world._model.eq_obj2id[latch] = world._model.site("pack-connector.pack-spare-1").id
        self.assertEqual(world.mounted_pack_bodies("A1"), ())
        world._model.eq_obj2id[latch] = original
        world._model.geom_pos[world._model.geom("bay-bracket.A1").id, 1] -= 0.03
        mujoco.mj_forward(world._model, world._data)
        self.assertEqual(world.mounted_pack_bodies("A1"), ())
        self.assertEqual(world.mounted_pack_contacts("A1"), ())

"""Actual World advancement and presentation boundaries, without transport changes."""

import unittest

from engram_swarm.sim import MotionCommand, PhysicsError, World
from tests.swarm.physics.test_construction import load_stock, make_world


class NativeAdvancementTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.construction = load_stock()

    def test_advance_preserves_step_frames_state_and_current_controller_samples(self):
        for stock in (None, self.construction):
            with self.subTest(construction=stock is not None):
                advanced, framed = make_world(stock), make_world(stock)
                self.assertIsNone(advanced.advance(250))
                self.assertEqual(advanced.snapshot(), framed.step(250))
                command = MotionCommand("advance-route", "C1", "navigate", "work-c1", 5000, 0.65)
                for world in (advanced, framed):
                    world.submit(command)
                before = advanced.presentation_poses()
                for ticks in (1, 9, 10, 100):
                    self.assertIsNone(advanced.advance(ticks))
                    expected = framed.step(ticks)
                    self.assertEqual(advanced.snapshot(), expected)
                    self.assertEqual(advanced.presentation_poses(), expected.presentation)
                self.assertNotEqual(before, advanced.presentation_poses())
                for world in (advanced, framed):
                    world.cancel(command.execution_id)
                self.assertIsNone(advanced.advance(500))
                self.assertEqual(advanced.snapshot(), framed.step(500))
                self.assertEqual(
                    advanced.checkpoint_state().integration_state_le_f64,
                    framed.checkpoint_state().integration_state_le_f64,
                )

    def test_advance_retains_tick_validation_and_presentation_refuses_faults(self):
        import mujoco

        world = World("advance-boundary")
        original = world.snapshot()
        for invalid in (0, -1, True, 1.5, world.profile.max_command_ticks + 1):
            with self.subTest(ticks=invalid):
                with self.assertRaises(PhysicsError) as caught:
                    world.advance(invalid)
                self.assertEqual(caught.exception.reason, "TICKS_OUT_OF_BOUNDS")
                self.assertEqual(world.snapshot(), original)
        previous = mujoco.get_mjcb_control()
        try:

            def fail(_model, _data):
                raise RuntimeError("actual native advance exception")

            mujoco.set_mjcb_control(fail)
            with self.assertRaises(PhysicsError) as caught:
                world.advance()
            self.assertEqual(caught.exception.reason, "NATIVE_EXCEPTION")
        finally:
            mujoco.set_mjcb_control(previous)
        with self.assertRaises(PhysicsError):
            world.presentation_poses()
        with self.assertRaises(PhysicsError):
            world.advance()

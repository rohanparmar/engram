"""Native public measurements must not confuse attachment bookkeeping with physics."""

from dataclasses import FrozenInstanceError
import unittest

from engram_swarm.controllers.manipulation import ManipulationCommand
from tests.swarm.manipulation.fixture import commissioned_world


class ManipulationObservationTests(unittest.TestCase):
    def test_public_grasp_observation_requires_actual_constraint_not_controller_map(self):
        world = commissioned_world()
        world.step(500)
        sample = world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")
        self.assertFalse(sample.grasp_connector_active)
        self.assertTrue(sample.grasp_connector_binding_valid)
        self.assertFalse(sample.physical_effect_verified)
        with self.assertRaises(FrozenInstanceError):
            sample.grasp_connector_active = True
        world.submit_mechanism(
            ManipulationCommand("pick", "A1", "pickup", "solar-01.mast", 0, None, 15000)
        )
        for _ in range(150):
            world.step(100)
            if world.mechanism_status("pick").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(world.mechanism_status("pick").phase, "HELD")
        sample = world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")
        self.assertTrue(sample.grasp_connector_active)
        self.assertLess(sample.position_error_m, 0.02)
        self.assertGreater(sample.grasp_connector_force_n, 1.0)
        print("actual held grasp", sample)
        # Explicit native fault fixture: break the physical connector while the
        # controller still retains its attachment journal. No world step hides it.
        from engram_swarm.sim.mechanisms import connector_name

        world._data.eq_active[
            world._model.equality(connector_name("A1", "solar-01.mast", 0)).id
        ] = 0
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, "solar-01.mast")
        broken = world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")
        self.assertFalse(broken.grasp_connector_active)
        self.assertEqual(broken.grasp_connector_force_n, 0.0)

    def test_released_placement_reports_actual_support_and_assembly_latch(self):
        world = commissioned_world()
        world.step(500)
        for key, kind, destination, terminal in (
            ("pick", "pickup", None, "HELD"),
            ("place", "place", "solar-01.base-to-mast", "PLACED"),
        ):
            world.submit_mechanism(
                ManipulationCommand(key, "A1", kind, "solar-01.mast", 0, destination, 15000)
            )
            for _ in range(150):
                world.step(100)
                if world.mechanism_status(key).phase in {terminal, "UNKNOWN", "FAILED"}:
                    break
            self.assertEqual(world.mechanism_status(key).phase, terminal)
        sample = world.manipulation_observation(
            "A1", "solar-01.mast", "solar-01.mast.grasp.0", "solar-01.base-to-mast"
        )
        print("actual released placement", sample)
        self.assertFalse(sample.grasp_connector_active)
        self.assertTrue(sample.support_connector_active)
        self.assertTrue(sample.support_connector_binding_valid)
        self.assertTrue(sample.support_observed)
        self.assertFalse(sample.support_latch_fault)
        self.assertGreater(sample.support_contact_force_n, 0.05)
        self.assertLess(sample.support_position_error_m, 0.02)
        self.assertLess(sample.part_speed_m_s, 0.02)
        self.assertFalse(sample.physical_effect_verified)
        world._data.eq_active[world._model.equality("assembly.solar-01.base-to-mast").id] = 0
        broken = world.manipulation_observation(
            "A1", "solar-01.mast", "solar-01.mast.grasp.0", "solar-01.base-to-mast"
        )
        self.assertFalse(broken.support_connector_active)
        self.assertTrue(broken.support_latch_fault)

    def test_unknown_names_conflicting_grasps_and_native_fault_refuse_custody(self):
        from engram_swarm.sim.mechanisms import connector_name
        from engram_swarm.sim import PhysicsError

        world = commissioned_world()
        world.step(1)
        for values in (
            ("A1", "missing", "missing"),
            ("A1", "solar-01.panel", "solar-01.panel.grasp.0"),
            ("A1", "solar-01.mast", "arbitrary"),
        ):
            with self.assertRaises(PhysicsError):
                world.manipulation_observation(*values)
        world._data.eq_active[
            world._model.equality(connector_name("L1", "solar-01.mast", 0)).id
        ] = 1
        sample = world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")
        self.assertFalse(sample.grasp_connector_binding_valid)
        world._fault_reason = "EXPLICIT_TEST_FAULT"
        with self.assertRaises(PhysicsError):
            world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")

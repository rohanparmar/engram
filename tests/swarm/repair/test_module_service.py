"""Actual bounded module exchange; no canonical qualification or full-scene claim."""

from dataclasses import replace
import unittest
from engram_swarm.sim.module_layout import module_service_components, OLD, SPARE
from engram_swarm.sim import World
from engram_swarm.controllers.module_service import RepairCommand
from engram_swarm.controllers.manipulation import LiftCommand
from engram_swarm.sim.profiles import PhysicsError
from engram_swarm.sim.controllers import MotionCommand


class ModuleServiceTests(unittest.TestCase):
    def world(self, weak=False):
        components = module_service_components()
        if weak:
            wear = components["wear_profile"]
            components["wear_profile"] = replace(
                wear,
                modules=tuple(
                    replace(m, initial_wear=0.95) if m.module_id == SPARE else m
                    for m in wear.modules
                ),
            )
        world = World("module-service-component", **components)
        world.advance(500)
        return world

    def test_finite_inventory_and_rejected_tuple_do_not_mutate_connections(self):
        world = self.world()
        reading = world.module_service_reading()
        self.assertEqual(reading["tick"], world.tick)
        self.assertEqual(reading["installed_module"], OLD)
        self.assertEqual(reading["spare_module"], SPARE)
        self.assertEqual(reading["module_count"], 2)
        self.assertLessEqual(reading["maximum_module_mass_kg"], 1.0)
        with self.assertRaisesRegex(PhysicsError, "UNQUALIFIED_MODULE"):
            world.submit_module_repair(RepairCommand("bad", replacement_module="unapproved"))
        self.assertEqual(world.module_service_reading(), reading)

    def test_previous_command_identity_cannot_be_reused_for_repair(self):
        world = self.world()
        world.submit(MotionCommand("used", "C1", "park", world.profile.zones[0].name, 1000, 0.1))
        with self.assertRaisesRegex(PhysicsError, "IDEMPOTENCY_CONFLICT"):
            world.submit_module_repair(RepairCommand("used"))
        self.assertEqual(world.module_service_reading()["installed_module"], OLD)
        self.assertEqual(world.module_service_reading()["phase"], "IDLE")

    def test_service_detent_measured_overspeed_and_tilt_stay_unknown(self):
        import math
        import mujoco

        for fault in ("MECHANISM_OVERSPEED", "MECHANISM_BASE_TILT"):
            with self.subTest(fault=fault):
                world = self.world()
                command = RepairCommand("detent-fault")
                world.submit_module_repair(command)
                # Explicit native fault injection; this is never service control.
                if fault == "MECHANISM_OVERSPEED":
                    joint = world._model.joint("A1.arm.x")
                    world._data.qvel[joint.dofadr[0]] = 0.33
                else:
                    address = world._model.joint("A1.free").qposadr[0]
                    world._data.qpos[address + 3 : address + 7] = (
                        math.cos(0.1),
                        math.sin(0.1),
                        0,
                        0,
                    )
                mujoco.mj_forward(world._model, world._data)
                world.advance(1)
                reading = world.module_service_reading()
                print(fault, reading, flush=True)
                self.assertEqual(reading["phase"], "UNKNOWN")
                self.assertIn(fault, reading["reason"])
                self.assertEqual(reading["module_count"], 2)
                support_force = sum(
                    c.normal_force_n
                    for c in world.evaluator_snapshot().contacts
                    if set(c.geometry_names) == {"module." + OLD + ".casing", "module-stand-A1"}
                )
                self.assertGreater(support_force, 4.905)
                self.assertEqual(world.submit_module_repair(command), reading)
                with self.assertRaisesRegex(PhysicsError, "MODULE_REQUALIFICATION_REQUIRED"):
                    world.submit_mechanism(LiftCommand("new-work", "A1", 0.1, 1000))

    def test_service_motion_fault_preserves_held_module_and_stops_repair(self):
        import mujoco
        from engram_swarm.sim.mechanisms import connector_name

        world = self.world()
        command = RepairCommand("held-motion-fault")
        world.submit_module_repair(command)
        for _ in range(100):
            world.advance(100)
            if world.module_service_reading()["phase"] == "STAGE_OLD":
                break
        self.assertEqual(world.module_service_reading()["phase"], "STAGE_OLD")
        # Disturb the isolated recipient while S1 actually holds the removed module.
        world._data.qvel[world._model.joint("A1.arm.x").dofadr[0]] = 0.33
        mujoco.mj_forward(world._model, world._data)
        world.advance(1)
        reading = world.module_service_reading()
        self.assertEqual(reading["phase"], "UNKNOWN")
        self.assertIn("MECHANISM_OVERSPEED", reading["reason"])
        world.advance(500)
        self.assertEqual(world.module_service_reading()["phase"], "UNKNOWN")
        self.assertEqual(world.module_service_reading()["module_count"], 2)
        # Actual native custody audit after stopping, not attachment-map inference.
        equality = world._model.equality(connector_name("S1", OLD, 0)).id
        self.assertTrue(world._data.eq_active[equality])

    def test_cancel_isolates_preserves_inventory_and_exact_retry(self):
        world = self.world()
        command = RepairCommand("cancel-repair")
        world.submit_module_repair(command)
        world.advance(50)
        result = world.cancel_module_repair(command.execution_id)
        self.assertEqual(result["phase"], "UNKNOWN")
        self.assertEqual(world.submit_module_repair(command), result)
        world.advance(500)
        self.assertEqual(world.module_service_reading()["phase"], "UNKNOWN")
        self.assertEqual(world.module_service_reading()["module_count"], 2)
        with self.assertRaisesRegex(PhysicsError, "MODULE_REQUALIFICATION_REQUIRED"):
            world.submit_mechanism(LiftCommand("new-work", "A1", 0.1, 1000))

    def test_interrupt_while_carrying_preserves_real_grasp_and_unknown(self):
        world = self.world()
        command = RepairCommand("held-interrupt")
        world.submit_module_repair(command)
        for _ in range(100):
            world.advance(100)
            if world.module_service_reading()["phase"] == "STAGE_OLD":
                break
        self.assertEqual(world.module_service_reading()["phase"], "STAGE_OLD")
        world.cancel_module_repair(command.execution_id)
        world.advance(500)
        self.assertEqual(world.module_service_reading()["phase"], "UNKNOWN")
        self.assertEqual(world.module_service_reading()["module_count"], 2)
        from engram_swarm.sim.mechanisms import connector_name

        # Read-only actual constraint audit, never attachment-map inference.
        equality = world._model.equality(connector_name("S1", OLD, 0)).id
        self.assertTrue(world._data.eq_active[equality])
        self.assertEqual(world.submit_module_repair(command)["phase"], "UNKNOWN")

    def test_physical_exchange_preserves_wear_and_requires_measured_postcheck(self):
        self.exchange("success")

    def test_worn_replacement_fails_real_load_test_and_keeps_worker_isolated(self):
        self.exchange("weak")

    def test_lost_coupler_during_postcheck_remains_unknown(self):
        self.exchange("latch")

    def exchange(self, mode):
        world = self.world(weak=mode == "weak")
        initial = world._wear.checkpoint_state()  # Test-only private history audit.
        bodies = world._model.nbody
        command = RepairCommand("physical-repair")
        world.submit_module_repair(command)
        faulted = False
        for _ in range(701):
            world.advance(100)
            result = world.module_service_reading()
            if mode == "latch" and result["phase"] == "POSTCHECK" and not faulted:
                # Explicit fault injection; never part of ordinary service control.
                world._data.eq_active[world._model.equality("module-coupler.A1." + SPARE).id] = 0
                faulted = True
            if result["phase"] in {"COMPLETED", "UNKNOWN"}:
                break
        print(mode, result, flush=True)
        self.assertEqual(result["module_count"], 2)
        self.assertEqual(world._model.nbody, bodies)
        final = world._wear.checkpoint_state()
        before = {m["module_id"]: m for m in initial["modules"]}
        after = {m["module_id"]: m for m in final["modules"]}
        for module in before:
            self.assertGreaterEqual(after[module]["wear"], before[module]["wear"])
            self.assertGreaterEqual(
                after[module]["effort_seconds"], before[module]["effort_seconds"]
            )
        self.assertEqual(after[OLD]["wear"], before[OLD]["wear"])
        self.assertEqual(world.submit_module_repair(command), result)
        with self.assertRaisesRegex(PhysicsError, "EXECUTION_CONFLICT"):
            world.submit_module_repair(replace(command, execution_id="replacement-attempt"))
        with self.assertRaisesRegex(PhysicsError, "MODULE_REQUALIFICATION_REQUIRED"):
            world.submit_mechanism(LiftCommand("ordinary-work", "A1", 0.1, 1000))
        if mode == "success":
            self.assertEqual(result["phase"], "COMPLETED", result)
            self.assertEqual(result["installed_module"], SPARE)
            self.assertEqual(result["spare_module"], "")
            self.assertTrue(result["old_supported"])
            self.assertTrue(result["replacement_supported"])
            self.assertTrue(result["replacement_aligned"])
            self.assertTrue(result["replacement_latched"])
            self.assertFalse(result["service_grasp_active"])
            self.assertTrue(result["postcheck"]["motion_seen"])
            self.assertGreaterEqual(result["postcheck"]["load_n"], 12)
            self.assertGreater(after[SPARE]["effort_seconds"], 0)
            self.assertIn("STAGE_OLD", [r["phase"] for r in result["journal"]])
        else:
            if mode == "latch":
                self.assertTrue(faulted)
            self.assertEqual(result["phase"], "UNKNOWN", result)
            self.assertIn(
                "POSTCHECK_LOAD_FAILED" if mode == "weak" else "POSTCHECK_LATCH_LOST",
                result["reason"],
            )

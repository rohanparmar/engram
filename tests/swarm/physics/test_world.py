"""Real MuJoCo tests at the trusted World command/observation seam."""

from dataclasses import replace
import hashlib
import json
import math
from pathlib import Path
import unittest

import mujoco

from engram_swarm.sim import MotionCommand, PhysicsError, World, load_profile


class NativeWorldTests(unittest.TestCase):
    def test_frozen_robot_visuals_match_compiled_body_local_geometry(self):
        from dataclasses import asdict

        path = Path(__file__).resolve().parents[3] / "demo/swarm/robots/g1-visuals.json"
        frozen = json.loads(path.read_text())
        world = World("visual-contract-qualification")
        actual = [asdict(g) for g in world.visual_geometry() if g.body_name != "world"]
        self.assertEqual(frozen["geometries"], json.loads(json.dumps(actual)))
        self.assertEqual(frozen["source_profile_sha256"], world.profile.sha256)
        self.assertEqual(len(actual), 42)
        self.assertEqual(
            {g["body_name"] for g in actual},
            {body.body_name for body in world.snapshot().presentation},
        )

    def test_static_recipe_requires_hash_pure_boxes_and_agreeing_physics(self):
        recipe = '<mujoco model="test-static"><option timestep="0.002" gravity="0 0 -9.81"/><worldbody><geom name="floor" type="box" pos="0 0 -0.15" size="15 11 0.15" rgba="0.3 0.3 0.3 1"/><geom name="authored-barrier" type="box" pos="2.5 -2 0.6" size="0.15 0.7 0.6" rgba="0.7 0.2 0.2 1"/><geom name="static-test-wall" type="box" pos="10 0 1" size="0.1 5 1" rgba="0.3 0.3 0.3 1"/></worldbody></mujoco>'
        digest = hashlib.sha256(recipe.encode()).hexdigest()
        world = World("static-qualification", static_scene_mjcf=recipe, static_scene_sha256=digest)
        self.assertEqual(world.static_scene_sha256, digest)
        self.assertIn('name="static-test-wall"', world.mjcf)
        self.assertNotIn('name="authored-pad"', world.mjcf)
        self.assertGreater(world.step(250).robots[0].contact_count, 0)
        for invalid in (
            recipe.replace('timestep="0.002"', 'timestep="0.004"'),
            recipe.replace('size="15 11 0.15"', 'size="15 12 0.15"'),
            recipe.replace("<worldbody>", '<include file="secret.xml"/><worldbody>'),
            recipe.replace('name="static-test-wall"', 'contype="0" name="static-test-wall"'),
            recipe.replace('type="box"', 'type="mesh"', 1),
            recipe.replace('rgba="0.3 0.3 0.3 1"', 'rgba="0.3 0.3 0.3 0"', 1),
        ):
            with self.subTest(invalid=invalid):
                with self.assertRaises(PhysicsError) as caught:
                    World(
                        "rejected-static",
                        static_scene_mjcf=invalid,
                        static_scene_sha256=hashlib.sha256(invalid.encode()).hexdigest(),
                    )
                self.assertEqual(caught.exception.code, "INVALID_SCENE")
        with self.assertRaises(PhysicsError) as caught:
            World("bad-hash", static_scene_mjcf=recipe, static_scene_sha256="0" * 64)
        self.assertEqual(caught.exception.reason, "SCENE_DIGEST_MISMATCH")

    def test_native_exception_marks_execution_unknown_and_prevents_resume(self):
        world = World(run_id="native-exception")
        world.submit(MotionCommand("exception", "C1", "hold", None, 1000, 0.0))
        previous = mujoco.get_mjcb_control()
        try:

            def native_failure(_model, _data):
                raise RuntimeError("qualification native callback failure")

            mujoco.set_mjcb_control(native_failure)
            with self.assertRaises(PhysicsError) as caught:
                world.step()
            self.assertEqual(caught.exception.reason, "NATIVE_EXCEPTION")
        finally:
            mujoco.set_mjcb_control(previous)
        self.assertEqual(world.command_status("exception").phase, "UNKNOWN")
        with self.assertRaises(PhysicsError):
            world.step()

    def test_finite_external_impulse_exceeding_motion_envelope_latches_fault(self):
        world = World(run_id="envelope-qualification")
        world.step(250)
        world.submit(MotionCommand("impulse", "C1", "hold", None, 1000, 0.0))
        previous = mujoco.get_mjcb_control()
        try:

            def impulse(model, data):
                data.xfrc_applied[model.body("C1.base").id, 0] = 1_000_000.0

            mujoco.set_mjcb_control(impulse)
            with self.assertRaises(PhysicsError) as caught:
                world.step()
            self.assertEqual(caught.exception.reason, "MOTION_ENVELOPE_EXCEEDED")
        finally:
            mujoco.set_mjcb_control(previous)
        self.assertEqual(world.command_status("impulse").phase, "UNKNOWN")

    def test_unachieved_stop_has_bounded_grace_and_never_reports_stopped(self):
        world = World(run_id="stop-timeout-qualification")
        world.step(250)
        world.submit(MotionCommand("cannot-stop", "C1", "navigate", "work-c1", 15000, 0.6))
        world.step(500)
        world.cancel("cannot-stop")
        previous = mujoco.get_mjcb_control()
        try:

            def keep_spinning(model, data):
                data.ctrl[model.actuator("C1.wheel.left").id] = -2.0
                data.ctrl[model.actuator("C1.wheel.right").id] = 2.0

            mujoco.set_mjcb_control(keep_spinning)
            with self.assertRaises(PhysicsError) as caught:
                world.step(3000)
            self.assertEqual(caught.exception.reason, "STOP_TIMEOUT")
        finally:
            mujoco.set_mjcb_control(previous)
        self.assertEqual(world.command_status("cannot-stop").phase, "UNKNOWN")
        self.assertLessEqual(world.tick, 3250)

    def test_evaluator_copies_native_dynamics_and_records_physical_limits(self):
        world = World(run_id="evaluator-qualification")
        world.step(250)
        before = world.evaluator_snapshot()
        self.assertEqual(before.audience, "PRIVATE_EVALUATOR")
        self.assertEqual(before.engine_version, "3.13.0")
        self.assertIsInstance(before.qpos, tuple)
        masses = {body.body_name: body.mass_kg for body in before.bodies}
        self.assertAlmostEqual(masses["C1.base"], 55.8)
        self.assertAlmostEqual(masses["C1.wheel.left"], 2.0)
        self.assertAlmostEqual(sum(masses.values()), 419.6)
        for body in before.bodies:
            self.assertTrue(all(i > 0 for i in body.principal_inertia_kg_m2))
        self.assertTrue(before.contacts)
        world.submit(MotionCommand("drive", "C1", "navigate", "work-c1", 15000, 0.6))
        peak_force = peak_control = 0.0
        for _ in range(200):
            world.step(10)
            diagnostic = world.evaluator_snapshot()
            peak_force = max(peak_force, *(abs(v) for v in diagnostic.actuator_forces_nm))
            peak_control = max(peak_control, *(abs(v) for v in diagnostic.wheel_controls_rad_s))
        self.assertGreater(peak_force, 1.0)
        self.assertLessEqual(peak_force, 18.0)
        self.assertGreater(peak_control, 1.0)
        self.assertLessEqual(peak_control, 8.0)
        self.assertEqual(before.tick, 250)
        self.assertNotEqual(before.qpos, diagnostic.qpos)
        self.assertEqual(diagnostic.tick, world.snapshot().tick)

    def test_odometry_uses_base_frame_and_keeps_ground_state_out_of_world_frame(self):
        world = World(run_id="sensor-frame-qualification")
        frame = world.step(250)
        body = next(body for body in frame.presentation if body.body_name == "C1.base")
        sample = world.observe("C1")
        self.assertEqual(sample.pose, body.pose)
        self.assertIsNone(sample.execution_id)
        self.assertFalse(hasattr(frame, "qpos"))
        self.assertFalse(hasattr(sample, "qpos"))
        self.assertEqual(sample.source_profile_sha256, world.profile.sha256)

    def test_low_obstacle_generates_native_contact_and_stops_drive(self):
        profile = load_profile()
        # This obstacle is below the rays but intersects the physical chassis.
        obstacle = replace(
            profile.obstacles[0], position_m=(0.0, -2.0, 0.11), half_size_m=(0.10, 0.7, 0.11)
        )
        world = World(
            run_id="contact-qualification", profile=replace(profile, obstacles=(obstacle,))
        )
        world.step(250)
        world.submit(MotionCommand("contact", "C1", "navigate", "work-c1", 15000, 0.6))
        contact_seen = False
        max_normal_force = 0.0
        for _ in range(1500):
            world.step(10)
            sample = world.observe("C1")
            contact_seen |= sample.non_support_contact_count > 0
            max_normal_force = max(max_normal_force, sample.contact_normal_force_n)
            if world.command_status("contact").phase == "FAILED":
                break
        status = world.command_status("contact")
        self.assertTrue(contact_seen)
        self.assertGreater(max_normal_force, 100.0)
        self.assertEqual((status.phase, status.reason), ("FAILED", "CONTACT_DETECTED"))
        self.assertLess(world.observe("C1").pose.x_m, -0.35)
        self.assertLess(world.observe("C1").speed_m_s, world.profile.stopped_speed_m_s)

    def test_park_reaches_heading_and_hold_measures_stop(self):
        world = World(run_id="park-qualification")
        world.step(250)
        world.submit(MotionCommand("park", "C2", "park", "inspection", 30000, 0.6))
        for _ in range(60):
            world.step(500)
            if world.command_status("park").phase == "COMPLETED":
                break
        sample = world.observe("C2")
        self.assertEqual(world.command_status("park").phase, "COMPLETED")
        self.assertAlmostEqual(sample.pose.x_m, 3.0, delta=0.08)
        self.assertAlmostEqual(sample.pose.y_m, 2.0, delta=0.08)
        self.assertAlmostEqual(sample.pose.yaw_rad, math.pi / 2, delta=0.06)
        world.submit(MotionCommand("hold", "C2", "hold", None, 1000, 0.0))
        world.step(10)
        self.assertEqual(world.command_status("hold").phase, "STARTED")
        world.step(250)
        self.assertEqual(world.command_status("hold").phase, "COMPLETED")
        status = world.command_status("hold")
        self.assertGreaterEqual(
            status.updated_tick - status.accepted_tick, world.profile.settle_ticks
        )
        self.assertLess(world.observe("C2").speed_m_s, world.profile.stopped_speed_m_s)

    def test_native_bad_control_latches_fault_instead_of_accepting_engine_recovery(self):
        world = World(run_id="native-fault")
        world.submit(MotionCommand("faulted", "C1", "navigate", "work-c1", 1000, 0.5))
        warnings = []
        previous_control = mujoco.get_mjcb_control()
        previous_warning = mujoco.get_mju_user_warning()
        try:
            mujoco.set_mju_user_warning(warnings.append)

            def corrupt_control(_model, data):
                data.ctrl[0] = math.nan

            mujoco.set_mjcb_control(corrupt_control)
            with self.assertRaises(PhysicsError) as caught:
                world.step()
            self.assertEqual(caught.exception.code, "PHYSICS_FAULT")
        finally:
            mujoco.set_mjcb_control(previous_control)
            mujoco.set_mju_user_warning(previous_warning)
        self.assertTrue(warnings)
        self.assertEqual(world.command_status("faulted").phase, "UNKNOWN")
        self.assertEqual(
            world.submit(MotionCommand("faulted", "C1", "navigate", "work-c1", 1000, 0.5)),
            world.command_status("faulted"),
        )
        stopped_tick = world.tick
        for operation in (
            lambda: world.step(),
            lambda: world.observe("C1"),
            lambda: world.submit(MotionCommand("later", "C2", "hold", None, 1000, 0.0)),
        ):
            with self.assertRaises(PhysicsError) as caught:
                operation()
            self.assertEqual(caught.exception.code, "PHYSICS_FAULT")
        self.assertEqual(world.tick, stopped_tick)

    def test_profile_validation_and_digest_cover_active_physics_parameters(self):
        profile = load_profile()
        changed = replace(profile, max_motor_torque_nm=17.0)
        self.assertNotEqual(profile.sha256, changed.sha256)
        for invalid in (
            replace(profile, dt_denominator=0),
            replace(profile, max_speed_m_s=math.nan),
            replace(profile, max_motor_torque_nm=-1.0),
            replace(profile, robots=profile.robots[:-1]),
            replace(profile, robots=(profile.robots[0],) * 7),
            replace(profile, zones=(replace(profile.zones[0], x_m=1000.0),)),
            replace(
                profile,
                robots=tuple(
                    replace(r, parked_replacement=False) if r.name == "C3" else r
                    for r in profile.robots
                ),
            ),
        ):
            with self.subTest(invalid=invalid):
                with self.assertRaises(PhysicsError) as caught:
                    World(run_id="invalid-profile", profile=invalid)
                self.assertEqual(caught.exception.code, "INVALID_PROFILE")

    def test_deadline_and_sensed_obstacle_stop_without_reporting_completion(self):
        for zone, duration, reason in (
            ("work-c1", 1000, "DEADLINE_EXCEEDED"),
            ("blocked-c1", 15000, "OBSTACLE_DETECTED"),
        ):
            with self.subTest(reason=reason):
                world = World(run_id=f"stop-{reason}")
                world.step(250)
                world.submit(MotionCommand("bounded", "C1", "navigate", zone, duration, 0.6))
                phases = set()
                for _ in range(150):
                    world.step(100)
                    status = world.command_status("bounded")
                    phases.add(status.phase)
                    if status.phase == "FAILED":
                        break
                sample = world.observe("C1")
                self.assertEqual(status.phase, "FAILED")
                self.assertEqual(status.reason, reason)
                self.assertNotIn("COMPLETED", phases)
                self.assertIn("STOP_REQUESTED", phases)
                self.assertLessEqual(sample.speed_m_s, world.profile.stopped_speed_m_s)
                self.assertLess(sample.pose.x_m, 1.9)
                if reason == "OBSTACLE_DETECTED":
                    self.assertLess(min(p.range_m for p in sample.proximity), 2.0)
                    self.assertEqual(sample.non_support_contact_count, 0)

    def test_rejections_preserve_active_execution_and_physical_state(self):
        world = World(run_id="admission-qualification")
        command = MotionCommand("accepted", "C1", "navigate", "work-c1", 15000, 0.6)
        accepted = world.submit(command)
        for mutation, code in (
            ({"execution_id": "unknown", "robot_name": "R99"}, "UNKNOWN_ROBOT"),
            ({"execution_id": "replacement", "robot_name": "C3"}, "PARKED_REPLACEMENT"),
            ({"execution_id": "busy"}, "ROBOT_BUSY"),
            ({"max_speed_m_s": 0.5}, "IDEMPOTENCY_CONFLICT"),
            ({"execution_id": "bad-zone", "zone_name": "free-form-pose"}, "INVALID_COMMAND"),
            ({"execution_id": "bad-kind", "kind": "teleport"}, "INVALID_COMMAND"),
            ({"execution_id": "bad-number", "max_speed_m_s": math.nan}, "INVALID_COMMAND"),
            ({"execution_id": "fast", "max_speed_m_s": 100.0}, "INVALID_COMMAND"),
            ({"execution_id": "zero-duration", "max_duration_ticks": 0}, "INVALID_COMMAND"),
            ({"execution_id": "bool-duration", "max_duration_ticks": True}, "INVALID_COMMAND"),
            ({"execution_id": "long", "max_duration_ticks": 30001}, "INVALID_COMMAND"),
        ):
            with self.subTest(code=code, mutation=mutation):
                before = world.snapshot()
                with self.assertRaises(PhysicsError) as caught:
                    world.submit(replace(command, **mutation))
                self.assertEqual(caught.exception.code, code)
                self.assertEqual(world.snapshot(), before)
        self.assertEqual(world.submit(command), accepted)
        for method in (world.cancel, world.command_status):
            with self.assertRaises(PhysicsError) as caught:
                method("missing")
            self.assertEqual(caught.exception.code, "UNKNOWN_EXECUTION")
        for ticks in (0, -1, True, 1.5, 30001):
            with self.assertRaises(PhysicsError):
                world.step(ticks)
        self.assertEqual(world.tick, 0)

    def test_cancel_retains_original_execution_until_measured_stop(self):
        world = World(run_id="cancel-qualification")
        world.step(250)
        command = MotionCommand("cancel-me", "C1", "navigate", "work-c1", 15000, 0.6)
        world.submit(command)
        world.step(1500)
        self.assertGreater(world.observe("C1").speed_m_s, 0.2)
        requested = world.cancel(command.execution_id)
        self.assertEqual(requested.phase, "STOP_REQUESTED")
        self.assertEqual(requested.execution_id, command.execution_id)
        self.assertEqual(world.submit(command), requested)
        self.assertEqual(world.cancel(command.execution_id), requested)
        world.step(1)
        self.assertEqual(world.command_status(command.execution_id).phase, "STOP_REQUESTED")
        for _ in range(20):
            frame = world.step(100)
            if world.command_status(command.execution_id).phase == "STOPPED":
                break
        self.assertEqual(len(frame.commands), 1)
        stopped = world.command_status(command.execution_id)
        self.assertEqual(stopped.phase, "STOPPED")
        self.assertEqual(stopped.reason, "CANCELLED")
        self.assertEqual(stopped.execution_id, command.execution_id)
        self.assertLessEqual(world.observe("C1").speed_m_s, world.profile.stopped_speed_m_s)
        self.assertLess(world.observe("C1").pose.x_m, 0.0)
        self.assertEqual(world.submit(command), stopped)

    def test_two_robots_move_concurrently_on_one_clock_and_stop_from_measurements(self):
        world = World(run_id="native-qualification")
        initial = {sample.robot_name: sample for sample in world.step(250).robots}
        self.assertEqual(set(initial), {"C1", "C2", "C3", "A1", "L1", "I1", "S1"})
        for robot in ("C1", "C2"):
            world.submit(
                MotionCommand(
                    f"move-{robot}", robot, "navigate", f"work-{robot.lower()}", 15000, 0.6
                )
            )
        concurrent = world.step(2000)
        samples = {sample.robot_name: sample for sample in concurrent.robots}
        self.assertGreater(samples["C1"].pose.x_m - initial["C1"].pose.x_m, 0.5)
        self.assertGreater(samples["C2"].pose.x_m - initial["C2"].pose.x_m, 0.5)
        self.assertEqual(samples["C1"].tick, samples["C2"].tick)
        self.assertGreater(abs(samples["C1"].wheel_positions_rad[0]), 1.0)
        self.assertGreater(samples["C1"].contact_count, 0)
        for _ in range(24):
            world.step(500)
            if all(world.command_status(f"move-{r}").phase == "COMPLETED" for r in ("C1", "C2")):
                break
        for robot, target_y in (("C1", -2.0), ("C2", 0.0)):
            sample = world.observe(robot)
            self.assertEqual(world.command_status(f"move-{robot}").phase, "COMPLETED")
            self.assertAlmostEqual(sample.pose.x_m, 1.0, delta=0.08)
            self.assertAlmostEqual(sample.pose.y_m, target_y, delta=0.08)
            self.assertLess(sample.speed_m_s, 0.035)
        spare = world.observe("C3")
        self.assertAlmostEqual(spare.pose.x_m, initial["C3"].pose.x_m, delta=0.02)
        self.assertAlmostEqual(world.sim_time_s, world.tick / 500, delta=1e-9)


if __name__ == "__main__":
    unittest.main()

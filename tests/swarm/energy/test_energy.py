"""Power accounting at the public native model/data seam; original tiny models."""

from dataclasses import asdict, replace
import hashlib
import json
from pathlib import Path
import unittest

import mujoco

from engram_swarm.sim.energy import (
    ChargeConnection,
    ChargerSpec,
    EnergyProfile,
    EnergySystem,
    PackSpec,
    RobotPower,
    TelemetryError,
    load_energy_profile,
)
from engram_swarm.sim.profiles import PhysicsError
from engram_swarm.sim.world import World


def native_model(gear=1):
    return mujoco.MjModel.from_xml_string(
        '<mujoco><option timestep="0.002" gravity="0 0 0" integrator="implicitfast"/>'
        '<worldbody><body name="C1"><joint name="drive" type="slide" axis="1 0 0"/>'
        '<geom name="C1.port" type="sphere" size="0.05" mass="1"/></body></worldbody>'
        f'<actuator><motor name="C1.drive" joint="drive" gear="{gear}"/></actuator></mujoco>'
    )


def energy_profile():
    return EnergyProfile(
        profile_id="engram.swarm.energy-native-test.v1",
        packs=(
            PackSpec(
                pack_id="pack-C1",
                capacity_wh=100.0,
                health_fraction=1.0,
                initial_energy_wh=20.0,
                custody="C1",
                compatibility="original-test-pack-v1",
                nominal_voltage_v=48.0,
            ),
        ),
        robots=(
            RobotPower(
                robot_name="C1",
                pack_id="pack-C1",
                actuator_names=("C1.drive",),
                actuator_efficiency=0.8,
                idle_w=10.0,
                aux_w=2.0,
                max_tool_w=5.0,
                connector_geom="C1.port",
            ),
        ),
    )


def charging_model():
    return mujoco.MjModel.from_xml_string(
        '<mujoco><option timestep="0.002" gravity="0 0 0"/>'
        '<worldbody><geom name="dock.port" type="sphere" size=".1"/>'
        '<body name="C1" pos=".19 0 0"><joint name="drive" type="slide" axis="1 0 0"/>'
        '<geom name="C1.port" type="sphere" size=".1" mass="1"/>'
        '</body></worldbody><actuator><motor name="C1.drive" joint="drive"/>'
        "</actuator></mujoco>"
    )


class NativeEnergyTests(unittest.TestCase):
    def test_nonfinite_native_contact_refuses_without_inventing_a_charge_sample(self):
        profile = replace(
            energy_profile(),
            chargers=(ChargerSpec("dock", "dock.port", "original-test-pack-v1", 100, 0.8),),
        )
        model = charging_model()
        data = mujoco.MjData(model)
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        mujoco.mj_step(model, data)
        self.assertGreater(data.ncon, 0)
        before = system.snapshot()
        data.contact[0].dist = float("nan")  # explicit native contact corruption
        with self.assertRaisesRegex(PhysicsError, "NONFINITE_CONTACT"):
            system.sample_step(data, end_tick=1)
        self.assertEqual(system.snapshot(), before)

    def test_common_integrator_hook_accounts_full_split_and_cached_native_steps(self):
        for native_step in (mujoco.mj_step, mujoco.mj_step2, mujoco.mj_implicit):
            with self.subTest(native_step=native_step.__name__):
                model = native_model(gear=3)
                data = mujoco.MjData(model)
                profile = energy_profile()
                profile = replace(profile, robots=(replace(profile.robots[0], idle_w=0, aux_w=0),))
                system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
                data.ctrl[0] = 2
                mujoco.mj_forward(model, data)
                for tick in range(1, 501):
                    native_step(model, data)
                    system.advance(data, end_tick=tick)
                    mujoco.mj_forward(model, data)
                self.assertAlmostEqual(system.snapshot().packs[0].draw_wh, 0.0062375, places=12)
                self.assertAlmostEqual(float(data.qvel[0]), 6.0, places=10)

    def test_failure_on_second_robot_never_partially_debits_first_robot(self):
        model = mujoco.MjModel.from_xml_string(
            '<mujoco><option timestep=".002" gravity="0 0 0"/><worldbody>'
            '<body name="C1"><joint name="j1" type="slide"/><geom name="C1.port" size=".1" mass="1"/></body>'
            '<body name="C2" pos="1 0 0"><joint name="j2" type="slide"/><geom name="C2.port" size=".1" mass="1"/></body>'
            '</worldbody><actuator><motor name="C1.drive" joint="j1"/>'
            '<motor name="C2.drive" joint="j2"/></actuator></mujoco>'
        )
        data = mujoco.MjData(model)
        profile = energy_profile()
        profile = replace(
            profile,
            packs=profile.packs + (replace(profile.packs[0], pack_id="pack-C2", custody="C2"),),
            robots=profile.robots
            + (
                replace(
                    profile.robots[0],
                    robot_name="C2",
                    pack_id="pack-C2",
                    actuator_names=("C2.drive",),
                    connector_geom="C2.port",
                ),
            ),
        )
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        before = system.snapshot()
        mujoco.mj_step(model, data)
        data.actuator_force[1] = float("inf")  # explicit second-robot native fault
        with self.assertRaisesRegex(PhysicsError, "NONFINITE_ACTUATOR"):
            system.advance(data, end_tick=1)
        self.assertEqual(system.snapshot(), before)
        data.actuator_force[1] = 0
        system.advance(data, end_tick=1)
        self.assertTrue(all(p.draw_wh > 0 for p in system.snapshot().packs))

    def test_native_braking_never_regenerates(self):
        model = native_model()
        data = mujoco.MjData(model)
        profile = energy_profile()
        profile = replace(profile, robots=(replace(profile.robots[0], idle_w=0, aux_w=0),))
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        data.qvel[0] = 2
        data.ctrl[0] = -1
        for tick in range(1, 501):
            mujoco.mj_step(model, data)
            system.advance(data, end_tick=tick)
        self.assertAlmostEqual(float(data.qvel[0]), 1.0, places=10)
        self.assertEqual(system.snapshot().packs[0].energy_wh, 20.0)
        self.assertEqual(system.snapshot().packs[0].charge_input_wh, 0)
        self.assertEqual(system.snapshot().packs[0].draw_wh, 0)

    def test_native_hinge_work_uses_transmitted_torque_and_joint_velocity(self):
        # A 1 kg solid sphere of radius .05 m has inertia .001 kg m².
        model = mujoco.MjModel.from_xml_string(
            '<mujoco><option timestep=".002" gravity="0 0 0"/>'
            '<worldbody><body name="C1"><joint name="drive" type="hinge" axis="0 0 1"/>'
            '<geom name="C1.port" size=".05" mass="1"/></body></worldbody>'
            '<actuator><motor name="C1.drive" joint="drive" gear="2"/></actuator></mujoco>'
        )
        data = mujoco.MjData(model)
        profile = energy_profile()
        profile = replace(profile, robots=(replace(profile.robots[0], idle_w=0, aux_w=0),))
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        data.ctrl[0] = 0.001
        for tick in range(1, 501):
            mujoco.mj_step(model, data)
            system.advance(data, end_tick=tick)
        self.assertAlmostEqual(float(data.qvel[0]), 2.0, places=10)
        # Torque .002 Nm; native left-endpoint work .001996 J; efficiency .8.
        self.assertAlmostEqual(
            system.snapshot().packs[0].draw_wh, 0.0000006930555555555555, places=14
        )

    def test_contact_requests_cannot_bypass_compatibility_bounds_or_exclusivity(self):
        model = charging_model()
        data = mujoco.MjData(model)
        profile = replace(
            energy_profile(),
            chargers=(ChargerSpec("dock", "dock.port", "original-test-pack-v1", 100, 0.8),),
        )
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        mujoco.mj_step(model, data)
        before = system.snapshot()
        invalid = (
            (ChargeConnection("foreign", "C1", 1),),
            (ChargeConnection("dock", "foreign", 1),),
            (ChargeConnection("dock", "C1", -1),),
            (ChargeConnection("dock", "C1", 101),),
            (ChargeConnection("dock", "C1", float("inf")),),
            (ChargeConnection("dock", "C1", 1),) * 2,
        )
        for request in invalid:
            with self.subTest(request=request), self.assertRaises(PhysicsError):
                system.advance(data, end_tick=1, connections=request)
            self.assertEqual(system.snapshot(), before)
        incompatible = replace(
            profile, chargers=(replace(profile.chargers[0], compatibility="wrong-pack"),)
        )
        other = EnergySystem(model, incompatible, run_id="energy-test", epoch=1)
        with self.assertRaisesRegex(PhysicsError, "INCOMPATIBLE_PACK"):
            other.advance(data, end_tick=1, connections=(ChargeConnection("dock", "C1", 1),))
        unmodeled = replace(profile, robots=(replace(profile.robots[0], connector_geom=None),))
        other = EnergySystem(model, unmodeled, run_id="energy-test", epoch=1)
        with self.assertRaisesRegex(PhysicsError, "CONNECTOR_NOT_MODELED"):
            other.advance(data, end_tick=1, connections=(ChargeConnection("dock", "C1", 1),))
        # Contact alone is not a request to turn the charger on.
        system.advance(data, end_tick=1)
        self.assertEqual(system.snapshot().packs[0].charge_input_wh, 0)

    def test_scalar_joint_force_clamping_is_refused_until_separately_qualified(self):
        model = native_model()
        model.jnt_actfrclimited[0] = True
        model.jnt_actfrcrange[0] = (-1, 1)
        with self.assertRaisesRegex(PhysicsError, "UNSUPPORTED_JOINT_FORCE_MAPPING"):
            EnergySystem(model, energy_profile(), run_id="energy-test", epoch=1)

    def test_authored_ten_pack_profile_binds_actual_seven_base_native_model(self):
        path = Path(__file__).resolve().parents[3] / "demo/swarm/physics/energy-v1.json"
        raw = path.read_bytes()
        profile = load_energy_profile(raw)
        world = World(run_id="energy-world")
        checkpoint = world.checkpoint_state()
        model = mujoco.MjModel.from_binary_path("model.mjb", {"model.mjb": checkpoint.model_mjb})
        data = mujoco.MjData(model)
        system = EnergySystem(model, profile, run_id="energy-world", epoch=1)
        before = system.snapshot()
        self.assertEqual(len(before.packs), 10)
        self.assertEqual(model.nactuator, 14)
        # Actually drive one native velocity actuator; all seven powered bases idle.
        data.ctrl[model.actuator("C1.wheel.left").id] = 2
        for tick in range(1, 501):
            mujoco.mj_step(model, data)
            system.advance(data, end_tick=tick)
        after = system.snapshot()
        self.assertLess(after.packs[0].energy_wh, before.packs[0].energy_wh)
        self.assertEqual(after.packs[7:], before.packs[7:])
        self.assertTrue(all(p.draw_wh > 0 for p in after.packs[:7]))
        self.assertTrue(all(p.charge_input_wh == 0 for p in after.packs))
        print(
            json.dumps(
                {
                    "evidence_class": "PHYSICS_MODULE_ONLY",
                    "engine": mujoco.__version__,
                    "case": "seven-base-500-native-ticks",
                    "profile_raw_sha256": hashlib.sha256(raw).hexdigest(),
                    "model_mjb_sha256": hashlib.sha256(checkpoint.model_mjb).hexdigest(),
                    "before": asdict(before),
                    "after": asdict(after),
                },
                sort_keys=True,
                allow_nan=False,
            )
        )
        self.assertEqual(profile, load_energy_profile(raw))
        for malformed in (
            b'{"profile_id":"a","profile_id":"b"}',
            b'{"packs":[NaN]}',
            raw.replace(b'"energy_multiplier": 10.0', b'"unknown": 10.0'),
            b" " * 65537,
        ):
            with self.subTest(raw=malformed[:80]), self.assertRaises(PhysicsError):
                load_energy_profile(malformed)

    def test_public_estimate_has_bounded_error_and_original_simulation_sample_time(self):
        profile = replace(
            energy_profile(),
            telemetry=TelemetryError(soc_bias_fraction=0.015, soc_error_fraction=0.02),
        )
        model = native_model()
        data = mujoco.MjData(model)
        system = EnergySystem(model, profile, run_id="energy-test", epoch=3)
        first = system.observation("C1")
        self.assertAlmostEqual(first.soc_fraction, 0.215)
        self.assertEqual(first.soc_error_fraction, 0.02)
        self.assertEqual((first.run_id, first.epoch, first.tick), ("energy-test", 3, 0))
        self.assertFalse(hasattr(first, "energy_wh"))
        mujoco.mj_step(model, data)
        system.advance(data, end_tick=1)
        reading = system.observation("C1")
        self.assertEqual(reading.tick, 1)
        self.assertEqual((reading.dt_numerator, reading.dt_denominator), (1, 500))
        self.assertAlmostEqual(reading.current_a, 0.25)
        self.assertEqual(reading.voltage_v, 48)
        self.assertEqual(reading.profile_sha256, profile.sha256)
        self.assertLessEqual(reading.soc_fraction - reading.soc_error_fraction, 0.2)
        self.assertEqual(first.tick, 0)  # a retained reading never refreshes itself
        with self.assertRaises(PhysicsError):
            system.observation("foreign")
        with self.assertRaises(PhysicsError):
            EnergySystem(
                model,
                replace(
                    profile,
                    telemetry=TelemetryError(soc_bias_fraction=0.1, soc_error_fraction=0.01),
                ),
                run_id="energy-test",
                epoch=1,
            )

    def test_charge_requires_both_contacts_tapers_near_capacity_and_conserves_energy(self):
        profile = energy_profile()
        profile = replace(
            profile,
            packs=(
                replace(
                    profile.packs[0], capacity_wh=200, health_fraction=0.5, initial_energy_wh=99.999
                ),
            ),
            chargers=(ChargerSpec("dock", "dock.port", "original-test-pack-v1", 3600, 0.8),),
        )
        model = charging_model()
        data = mujoco.MjData(model)
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        request = (ChargeConnection("dock", "C1", 3600),)
        mujoco.mj_step(model, data)
        self.assertGreater(data.ncon, 0)
        sample = system.sample_step(data, end_tick=1)
        mujoco.mj_forward(model, data)
        step = system.advance(data, end_tick=1, connections=request, sample=sample)
        pack = system.snapshot().packs[0]
        self.assertLess(pack.energy_wh, 100)
        self.assertAlmostEqual(pack.charge_input_wh, 0.0000001, places=12)
        self.assertAlmostEqual(pack.charge_loss_wh, 0.00000002, places=12)
        self.assertAlmostEqual(pack.spill_wh, 0, places=12)
        self.assertAlmostEqual(
            99.999 + pack.charge_input_wh,
            pack.energy_wh + pack.draw_wh + pack.charge_loss_wh + pack.spill_wh,
            places=12,
        )
        self.assertAlmostEqual(step.flows[0].charge_input_wh, 0.0000001)
        # Original native fixture: move the physical connector, not its energy.
        data.qpos[0] = 1
        mujoco.mj_step(model, data)
        self.assertEqual(data.ncon, 0)
        sample = system.sample_step(data, end_tick=2)
        mujoco.mj_forward(model, data)
        system.advance(data, end_tick=2, connections=request, sample=sample)
        disconnected = system.snapshot().packs[0]
        self.assertEqual(disconnected.charge_input_wh, pack.charge_input_wh)
        self.assertLess(disconnected.energy_wh, pack.energy_wh)

    def test_depletion_reports_unserved_load_and_preserves_stock_pack(self):
        profile = energy_profile()
        profile = replace(
            profile,
            energy_multiplier=2.0,
            packs=(
                replace(profile.packs[0], initial_energy_wh=0.000001),
                replace(profile.packs[0], pack_id="spare", custody="rack:1"),
            ),
        )
        model = native_model()
        data = mujoco.MjData(model)
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        mujoco.mj_step(model, data)
        before = system.snapshot()
        for loads in ({"C1": 6}, {"C1": float("nan")}, {"unknown": 1}):
            with self.subTest(loads=loads), self.assertRaises(PhysicsError):
                system.advance(data, end_tick=1, tool_loads=loads)
            self.assertEqual(system.snapshot(), before)
        step = system.advance(data, end_tick=1, tool_loads={"C1": 5})
        pack, spare = system.snapshot().packs
        self.assertEqual(pack.energy_wh, 0)
        self.assertEqual(pack.draw_wh, 0.000001)
        self.assertAlmostEqual(pack.unserved_wh, 0.00001788888888888889, places=14)
        self.assertEqual(step.depleted_robots, ("C1",))
        self.assertEqual(spare, before.packs[1])
        # Two more milliseconds of requested idle consume no invented energy.
        mujoco.mj_step(model, data)
        system.advance(data, end_tick=2)
        self.assertEqual(system.snapshot().packs[0].energy_wh, 0)
        self.assertEqual(system.snapshot().packs[0].draw_wh, 0.000001)

    def test_duplicate_skipped_foreign_and_nonfinite_ticks_leave_inventory_unchanged(self):
        model = native_model()
        data = mujoco.MjData(model)
        system = EnergySystem(model, energy_profile(), run_id="energy-test", epoch=1)
        initial = system.snapshot()
        with self.assertRaises(PhysicsError):
            system.advance(data, end_tick=1)  # no native step
        self.assertEqual(system.snapshot(), initial)
        mujoco.mj_step(model, data)
        for tick in (0, 2, True):
            with self.subTest(tick=tick), self.assertRaises(PhysicsError):
                system.advance(data, end_tick=tick)
        with self.assertRaises(PhysicsError):
            system.advance(mujoco.MjData(native_model()), end_tick=1)
        data.actuator_force[0] = float("nan")  # explicit native-state fault injection
        with self.assertRaises(PhysicsError):
            system.advance(data, end_tick=1)
        self.assertEqual(system.snapshot(), initial)
        data.actuator_force[0] = 0
        system.advance(data, end_tick=1)
        once = system.snapshot()
        with self.assertRaises(PhysicsError):
            system.advance(data, end_tick=1)
        self.assertEqual(system.snapshot(), once)

    def test_inventory_cannot_duplicate_custody_or_actuator_ownership(self):
        profile = energy_profile()
        invalid = (
            replace(profile, packs=profile.packs * 2),
            replace(profile, robots=profile.robots * 2),
            replace(profile, packs=profile.packs + (replace(profile.packs[0], pack_id="copy"),)),
            replace(profile, robots=(replace(profile.robots[0], pack_id="absent"),)),
            replace(profile, robots=(replace(profile.robots[0], actuator_names=("absent",)),)),
            replace(profile, robots=(replace(profile.robots[0], actuator_names=()),)),
            replace(profile, robots=(replace(profile.robots[0], actuator_efficiency=0),)),
            replace(profile, packs=(replace(profile.packs[0], health_fraction=0.1),)),
            replace(profile, packs=(replace(profile.packs[0], initial_energy_wh=float("nan")),)),
            replace(profile, robots=(replace(profile.robots[0], robot_name=[]),)),
            replace(profile, robots=("not-a-robot",)),
            replace(profile, chargers=(ChargerSpec([], "dock", "compatible", 1, 1),)),
        )
        for candidate in invalid:
            with self.subTest(candidate=candidate), self.assertRaises(PhysicsError):
                EnergySystem(native_model(), candidate, run_id="energy-test", epoch=1)

    def test_native_geared_linear_work_is_charged_once(self):
        model = native_model(gear=3)
        data = mujoco.MjData(model)
        profile = energy_profile()
        profile = replace(profile, robots=(replace(profile.robots[0], idle_w=0, aux_w=0),))
        system = EnergySystem(model, profile, run_id="energy-test", epoch=1)
        data.ctrl[0] = 2
        for tick in range(1, 1001):
            mujoco.mj_step(model, data)
            system.advance(data, end_tick=tick)
        # 6 N on 1 kg for 2 s. Left-endpoint work over 1000 native steps:
        # 6 * (0 + .012 + ... + 11.988) * .002 = 71.928 J.
        self.assertAlmostEqual(float(data.qvel[0]), 12.0, places=10)
        self.assertAlmostEqual(system.snapshot().packs[0].draw_wh, 0.024975, places=10)

    def test_real_native_idle_debits_installed_pack_without_motion(self):
        model = native_model()
        data = mujoco.MjData(model)
        system = EnergySystem(model, energy_profile(), run_id="energy-test", epoch=1)
        for tick in range(1, 1001):
            mujoco.mj_step(model, data)
            system.advance(data, end_tick=tick)
        pack = system.snapshot().packs[0]
        self.assertAlmostEqual(data.time, 2.0, places=10)
        self.assertEqual(float(data.qpos[0]), 0.0)
        self.assertAlmostEqual(pack.energy_wh, 20.0 - 12.0 * 2.0 / 3600.0, places=10)
        self.assertAlmostEqual(pack.draw_wh, 12.0 * 2.0 / 3600.0, places=10)
        self.assertEqual(pack.charge_input_wh, 0.0)


if __name__ == "__main__":
    unittest.main()

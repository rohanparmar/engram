"""Native named stand work is externally supplied without touching pack history."""

from dataclasses import asdict, replace
import hashlib
import json
import unittest
import mujoco
from engram_swarm.sim.energy import EnergySystem
from engram_swarm.sim.profiles import PhysicsError
from tests.swarm.energy.test_energy import energy_profile


def stand_model(name="service-stand.lift"):
    return mujoco.MjModel.from_xml_string(
        '<mujoco><option timestep=".002" gravity="0 0 0"/>'
        '<worldbody><body name="C1"><joint name="drive" type="slide"/>'
        '<geom name="C1.port" type="sphere" size=".05" mass="1"/></body>'
        '<body name="service-stand" pos="1 0 0"><joint name="service-stand.lift" type="slide"/>'
        '<geom type="sphere" size=".05" mass="20"/></body></worldbody>'
        '<actuator><motor name="C1.drive" joint="drive"/>'
        f'<motor name="{name}" joint="service-stand.lift" forcerange="-1000 1000"/></actuator></mujoco>'
    )


class StandEnergyTests(unittest.TestCase):
    def test_stand_draw_is_separate_and_unknown_actuators_still_rejected(self):
        profile = energy_profile()
        model = stand_model()
        with self.assertRaisesRegex(PhysicsError, "UNACCOUNTED_ACTUATOR"):
            EnergySystem(model, profile, run_id="stand", epoch=1)
        profile = replace(
            profile,
            robots=(replace(profile.robots[0], idle_w=0, aux_w=0),),
            service_stand_actuator="service-stand.lift",
        )
        energy = EnergySystem(model, profile, run_id="stand", epoch=1)
        data = mujoco.MjData(model)
        before = energy.snapshot().packs
        data.ctrl[1] = 10
        for tick in range(1, 101):
            mujoco.mj_step(model, data)
            sample = energy.sample_step(data, end_tick=tick)
            mujoco.mj_forward(model, data)
            energy.advance(data, end_tick=tick, sample=sample)
        self.assertEqual(before, energy.snapshot().packs)
        self.assertGreater(energy.service_snapshot()["stand_supplied_wh"], 0)
        with self.assertRaisesRegex(PhysicsError, "SERVICE_STAND_BINDING"):
            EnergySystem(stand_model("unlisted"), profile, run_id="stand", epoch=1)

    def test_legacy_profile_digest_is_unchanged(self):
        profile = energy_profile()
        material = asdict(profile)
        for name in (
            "service_stand_actuator",
            "service_stand_efficiency",
            "service_stand_max_power_w",
        ):
            material.pop(name)
        self.assertEqual(
            profile.sha256,
            hashlib.sha256(
                json.dumps(
                    material, sort_keys=True, separators=(",", ":"), allow_nan=False
                ).encode()
            ).hexdigest(),
        )

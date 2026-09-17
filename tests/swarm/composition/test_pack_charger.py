"""Finite standalone pack charger uses real contacts and retained pack accounting."""

from dataclasses import replace
import unittest
import mujoco
from engram_swarm.sim.profiles import PhysicsError
from engram_swarm.sim.energy import (
    EnergySystem,
    EnergyProfile,
    PackSpec,
    RobotPower,
    ChargerSpec,
    PackChargePort,
)


def fixture(second=False):
    xml = """<mujoco><option timestep=".002"/>
    <worldbody><geom name="floor" type="plane" size="2 2 .1"/>
    <geom name="pack-charger.port" type="box" pos="0 0 .01" size=".2 .2 .01"/>
    <body name="part.spare" pos="0 0 .118"><freejoint/>
    <geom name="spare.port" type="box" size=".1 .1 .1" mass="4"/></body>
    <body name="R.base" pos="1 0 .2"><joint name="axis" type="slide"/>
    <geom type="sphere" size=".05" mass="1"/></body></worldbody>
    <actuator><motor name="R.motor" joint="axis" forcerange="-10 10"/></actuator></mujoco>"""
    if second:
        xml = xml.replace('pos="0 0 .118"', 'pos=".15 0 .118"').replace(
            "</worldbody>",
            '<body name="part.spare2" pos="-.15 0 .118"><freejoint/>'
            '<geom name="spare2.port" type="box" size=".1 .1 .1" mass="4"/>'
            "</body></worldbody>",
        )
    model = mujoco.MjModel.from_xml_string(xml)
    profile = EnergyProfile(
        "standalone-test",
        (
            PackSpec("installed", 100, 1, 50, "R", "48v", 48),
            PackSpec("spare", 100, 1, 50, "cradle", "48v", 48),
        ),
        (RobotPower("R", "installed", ("R.motor",), 0.8, 0, 0, 0),),
        chargers=(ChargerSpec("pack-charger", "pack-charger.port", "48v", 500, 0.9),),
        pack_charge_ports=(PackChargePort("spare", "spare.port", "pack-charger"),),
    )
    if second:
        profile = replace(
            profile,
            packs=profile.packs + (PackSpec("spare2", 100, 1, 50, "cradle2", "48v", 48),),
            pack_charge_ports=profile.pack_charge_ports
            + (PackChargePort("spare2", "spare2.port", "pack-charger"),),
        )
    data = mujoco.MjData(model)
    energy = EnergySystem(model, profile, run_id="pack-charge", epoch=1)
    return model, data, energy, profile


def step(model, data, energy, tick, disconnect=False):
    mujoco.mj_step(model, data)
    sample = energy.sample_step(data, end_tick=tick)
    if disconnect:
        model.geom_pos[model.geom("pack-charger.port").id, 0] = 1.5
    mujoco.mj_forward(model, data)
    return energy.advance(data, end_tick=tick, sample=sample)


class PackChargerTests(unittest.TestCase):
    def test_real_contact_adds_bounded_energy_and_disconnect_stops_same_boundary(self):
        model, data, energy, _ = fixture()
        for tick in range(1, 101):
            step(model, data, energy, tick)
        before = {p.pack_id: p for p in energy.snapshot().packs}
        self.assertGreater(before["spare"].charge_input_wh, 0)
        self.assertLessEqual(before["spare"].charge_input_wh, 500 * 0.2 / 3600)
        self.assertEqual(before["installed"].charge_input_wh, 0)
        step(model, data, energy, 101, disconnect=True)
        after = {p.pack_id: p for p in energy.snapshot().packs}
        self.assertEqual(after["spare"].charge_input_wh, before["spare"].charge_input_wh)
        self.assertAlmostEqual(after["spare"].energy_wh, 50 + 0.9 * after["spare"].charge_input_wh)

    def test_hot_or_incompatible_pack_cannot_charge(self):
        model, data, _, profile = fixture()
        hot = replace(
            profile, packs=(profile.packs[0], replace(profile.packs[1], initial_temperature_c=50))
        )
        energy = EnergySystem(model, hot, run_id="hot-pack", epoch=1)
        step(model, data, energy, 1)
        self.assertEqual(energy.snapshot().packs[1].charge_input_wh, 0)
        bad = replace(
            profile, packs=(profile.packs[0], replace(profile.packs[1], compatibility="other"))
        )
        with self.assertRaisesRegex(PhysicsError, "INCOMPATIBLE_PACK"):
            EnergySystem(model, bad, run_id="bad-pack", epoch=1)

    def test_two_physical_packs_cannot_share_one_charger(self):
        model, data, energy, _ = fixture(second=True)
        for tick in range(1, 301):
            step(model, data, energy, tick)
        self.assertEqual(energy.snapshot().packs[1].charge_input_wh, 0)
        self.assertEqual(energy.snapshot().packs[2].charge_input_wh, 0)
        touching = {
            frozenset((model.geom(int(c.geom1)).name, model.geom(int(c.geom2)).name))
            for c in data.contact
            if c.dist <= 0 and c.efc_address >= 0
        }
        self.assertIn(frozenset(("pack-charger.port", "spare.port")), touching)
        self.assertIn(frozenset(("pack-charger.port", "spare2.port")), touching)

    def test_moving_pack_stops_charge_without_waiting_for_contact_loss(self):
        model, data, energy, _ = fixture()
        for tick in range(1, 101):
            step(model, data, energy, tick)
        before = energy.snapshot().packs[1].charge_input_wh
        data.qvel[0] = 1.0  # native test-only disturbance, not a runtime setter
        mujoco.mj_forward(model, data)
        step(model, data, energy, 101)
        self.assertEqual(energy.snapshot().packs[1].charge_input_wh, before)

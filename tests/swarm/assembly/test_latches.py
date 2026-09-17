"""Measured native latch gates for the frozen CAD mates, not assembly acceptance."""

import unittest
import xml.etree.ElementTree as ET
import numpy as np
import mujoco
from engram_swarm.controllers.assembly import AssemblyController
from tests.swarm.physics.test_construction import load_stock, make_world


def commissioned_pair(offset=0.0, yaw=0.0, floor=True):
    construction = load_stock()
    source = make_world(construction)
    root = ET.fromstring(source.mjcf)
    # Explicit commissioning arrangement before native compilation, never
    # claimed as a pickup/place trajectory from campaign loose stock.
    for name, position in (("base", "-8 7 0"), ("mast", "-8 7 .04")):
        body = root.find(f"worldbody/body[@name='part.solar-01.{name}']")
        body.set("pos", position)
        if name == "mast":
            body.set("pos", f"{-8 + offset} 7 .04")
        body.set(
            "quat", f"{np.cos(yaw / 2)} 0 0 {np.sin(yaw / 2)}" if name == "mast" else "1 0 0 0"
        )
    if not floor:
        root.find("worldbody").remove(root.find("worldbody/geom[@name='floor']"))
    model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
    data = mujoco.MjData(model)
    mujoco.mj_forward(model, data)
    controller = AssemblyController(model, data, construction.parts, construction.mates)
    for _ in range(250):
        mujoco.mj_step(model, data)
        mujoco.mj_forward(model, data)
    return model, data, controller


class AssemblyLatchTests(unittest.TestCase):
    def test_original_distant_stock_cannot_activate_a_mate(self):
        construction = load_stock()
        native = make_world(construction)
        controller = AssemblyController(
            native._model, native._data, construction.parts, construction.mates
        )
        for _ in range(1100):
            controller.update("solar-01.base-to-mast", "solar-01.mast", ("A1",))
            mujoco.mj_step(native._model, native._data)
            mujoco.mj_forward(native._model, native._data)
        observation = controller.observe("solar-01.base-to-mast")
        self.assertFalse(observation.latch_active)
        self.assertFalse(observation.aligned)
        self.assertFalse(observation.contact)
        self.assertEqual(len(native.presentation_poses()), 49)

    def test_supported_cad_pair_requires_dwell_then_retains_real_latch(self):
        model, data, controller = commissioned_pair()
        name = "solar-01.base-to-mast"
        np.testing.assert_allclose(
            controller.target(name, "solar-01.mast").xyz_m, (-8, 7, 0.04), atol=0.001
        )
        with self.assertRaisesRegex(ValueError, "MATE_PART_MISMATCH"):
            controller.update(name, "solar-02.mast", ("A1",))
        with self.assertRaisesRegex(ValueError, "UNKNOWN_MATE"):
            controller.target("unknown", "solar-01.mast")
        for _ in range(100):
            controller.update(name, "solar-01.mast", ("A1",))
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        self.assertFalse(controller.observe(name).latch_active)
        for _ in range(1100):
            controller.update(name, "solar-01.mast", ("A1",))
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        observation = controller.observe(name)
        print("commissioned real CAD latch", observation)
        self.assertTrue(observation.latch_active)
        self.assertTrue(observation.aligned)
        self.assertTrue(observation.support_observed)
        self.assertFalse(observation.physical_effect_verified)
        self.assertEqual(int(data.eq_active.sum()), 1)
        # Explicit physical fault: losing an installed latch cannot auto-repair
        # into an apparently uninterrupted successful installation.
        data.eq_active[model.equality(f"assembly.{name}").id] = 0
        for _ in range(150):
            controller.update(name, "solar-01.mast", ("A1",))
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        self.assertTrue(controller.observe(name).latch_fault)
        self.assertFalse(controller.observe(name).latch_active)

    def test_offset_rotation_and_missing_support_refuse_latch(self):
        for options in ({"offset": 0.04}, {"yaw": 0.12}, {"floor": False}):
            with self.subTest(options=options):
                model, data, controller = commissioned_pair(**options)
                for _ in range(200):
                    controller.update("solar-01.base-to-mast", "solar-01.mast", ("A1",))
                    mujoco.mj_step(model, data)
                    mujoco.mj_forward(model, data)
                sample = controller.observe("solar-01.base-to-mast")
                print("negative commissioned latch", options, sample)
                self.assertFalse(sample.latch_active)

    def test_world_connector_observation_is_immutable_and_not_verification(self):
        from dataclasses import FrozenInstanceError
        from tests.swarm.mechanisms.test_cooperative import world

        native = world()
        sample = native.mate_observation("solar-01.base-to-mast")
        self.assertFalse(sample.latch_active)
        self.assertFalse(sample.physical_effect_verified)
        with self.assertRaises(FrozenInstanceError):
            sample.latch_active = True
        for name in (None, [], "x" * 129, "missing"):
            with self.assertRaisesRegex(ValueError, "UNKNOWN_MATE"):
                native.mate_observation(name)

    def test_unobserved_gap_cannot_count_as_contact_dwell(self):
        model, data, controller = commissioned_pair()
        controller.update("solar-01.base-to-mast", "solar-01.mast", ("A1",))
        for _ in range(150):
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        controller.update("solar-01.base-to-mast", "solar-01.mast", ("A1",))
        self.assertFalse(controller.observe("solar-01.base-to-mast").latch_active)

    def test_native_fault_refuses_current_connector_observations(self):
        from engram_swarm.sim.profiles import PhysicsError
        from tests.swarm.mechanisms.test_cooperative import world

        native = world()
        native.mate_observation("solar-01.base-to-mast")
        previous = mujoco.get_mjcb_control()

        def fail(model, data):
            raise RuntimeError("intentional native fault")

        try:
            mujoco.set_mjcb_control(fail)
            with self.assertRaises(PhysicsError):
                native.advance(1)
        finally:
            mujoco.set_mjcb_control(previous)
        with self.assertRaises(PhysicsError):
            native.mate_observation("solar-01.base-to-mast")

    def test_wrong_connector_binding_and_solo_panel_refuse(self):
        model, data, controller = commissioned_pair()
        with self.assertRaisesRegex(ValueError, "MATE_WORKERS"):
            controller.update("solar-01.rail-to-panel", "solar-01.panel", ("A1",))
        model.eq_obj1id[model.equality("assembly.solar-01.base-to-mast").id] = model.site(
            "part.solar-01.rail.panel-mount"
        ).id
        with self.assertRaisesRegex(ValueError, "LATCH_BINDING"):
            AssemblyController(
                model, data, tuple(controller.parts.values()), tuple(controller.mates.values())
            )
        self.assertEqual(int(data.eq_active.sum()), 0)

    def test_new_gantry_refuses_older_geometry_profile(self):
        import hashlib
        import json
        from pathlib import Path
        from engram_swarm.sim.mechanisms import Mechanisms

        profile = json.loads(Path("demo/swarm/robots/mechanisms-v1.json").read_bytes())
        profile["geometry_revision"] = 1
        raw = json.dumps(profile).encode()
        with self.assertRaisesRegex(ValueError, "GEOMETRY_REVISION"):
            Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())

    def test_uncommanded_latch_is_observed_as_fault_not_accepted_installation(self):
        model, data, controller = commissioned_pair()
        name = "solar-01.base-to-mast"
        data.eq_active[model.equality(f"assembly.{name}").id] = 1
        sample = controller.observe(name)
        self.assertTrue(sample.latch_active)
        self.assertTrue(sample.latch_fault)
        self.assertFalse(sample.physical_effect_verified)

"""Independent native CAD checks; fixture arrangements are not mission execution."""

import unittest

from engram_swarm.evaluator.native import NativeGoalEvaluator
from engram_swarm.cad.types import Pose
from engram_swarm.sim.construction import GOAL_SHA256
from tests.swarm.physics.test_construction import load_stock, make_world


class NativeGoalTests(unittest.TestCase):
    def test_original_loose_stock_cannot_be_a_completed_assembly(self):
        construction = load_stock()
        world = make_world(construction)
        anchors = {
            **{f"solar-{i:02}": Pose((i * 3 - 9, -7, 0)) for i in range(1, 5)},
            "rack-01": Pose((-6, -3, 0)),
            "rack-02": Pose((0, -3, 0)),
        }
        evaluator = NativeGoalEvaluator(
            world._model, construction, anchors, accepted_goal_sha256=GOAL_SHA256
        )
        result = evaluator.sample(world._data)
        self.assertEqual(len(result.requirements), 96)
        self.assertFalse(result.physical_checks_passed)
        self.assertEqual(result.goal_sha256, GOAL_SHA256)
        self.assertTrue(all(r.status == "FAIL" for r in result.requirements if r.kind == "mate"))
        self.assertTrue(
            all(
                r.status == "UNKNOWN" for r in result.requirements if r.kind == "assembly-inspected"
            )
        )
        self.assertEqual(sum(r.status == "PASS" for r in result.requirements), 28)

    def test_preassembled_fixture_reports_real_rack_drift_and_stable_solar_separately(self):
        import mujoco

        model, data, construction, anchors = assembled_fixture()
        evaluator = NativeGoalEvaluator(
            model, construction, anchors, accepted_goal_sha256=GOAL_SHA256
        )
        self.assertFalse(evaluator.sample(data).physical_checks_passed)
        for _ in range(1500):
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            result = evaluator.sample(data)
        self.assertFalse(result.physical_checks_passed)
        stable = {r.name: r.status for r in result.requirements if r.kind == "assembly-stable"}
        for i in range(1, 5):
            self.assertEqual(stable[f"assembly-stable:solar-{i:02}"], "PASS")
        for i in range(1, 3):
            self.assertEqual(stable[f"assembly-stable:rack-{i:02}"], "FAIL")
        self.assertEqual(result.operational_inspection, "NOT_EVALUATED")


def assembled_fixture():
    """Precompiled evaluator fixture, explicitly not construction trajectory evidence."""
    import xml.etree.ElementTree as ET
    import mujoco

    construction = load_stock()
    root = ET.fromstring(make_world(construction).mjcf)
    anchors = {
        **{f"solar-{i:02}": Pose((i * 3 - 9, -7, 0)) for i in range(1, 5)},
        "rack-01": Pose((-6, -3, 0)),
        "rack-02": Pose((0, -3, 0)),
    }
    for stock in construction.parts:
        part = stock.part
        pose = tuple(
            a + b for a, b in zip(anchors[part.assembly_name].xyz_m, part.assembly_pose.xyz_m)
        )
        body = root.find(f"worldbody/body[@name='{stock.body_name}']")
        body.set("pos", " ".join(map(str, pose)))
        body.set("quat", "1 0 0 0")
    model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
    data = mujoco.MjData(model)
    # Test preparation only. Production evaluator has no activation method.
    data.eq_active[:] = 1
    mujoco.mj_forward(model, data)
    return model, data, construction, anchors

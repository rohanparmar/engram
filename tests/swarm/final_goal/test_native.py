"""Independent native CAD checks; fixture arrangements are not mission execution."""

import unittest

from engram_swarm.evaluator.native import NativeGoalEvaluator
from engram_swarm.cad.types import Pose
from engram_swarm.sim.construction import GOAL_SHA256
from tests.swarm.physics.test_construction import load_stock, make_world


class NativeGoalTests(unittest.TestCase):
    def test_same_named_same_mass_wrong_native_geometry_is_not_present(self):
        construction = load_stock()
        world = make_world(construction)
        anchors = goal_anchors()
        evaluator = NativeGoalEvaluator(
            world._model, construction, anchors, accepted_goal_sha256=GOAL_SHA256
        )
        original = evaluator.sample(world._data)
        self.assertEqual(
            next(
                r.status for r in original.requirements if r.name == "part-present:solar-01.panel"
            ),
            "PASS",
        )
        # Simulate a malformed native asset after evaluator creation: preserving
        # the claimed name and mass must not preserve CAD qualification.
        world._model.geom("part.solar-01.panel.collision.0").pos[0] += 0.1
        result = evaluator.sample(world._data)
        self.assertEqual(
            next(r.status for r in result.requirements if r.name == "part-present:solar-01.panel"),
            "FAIL",
        )

    def test_collision_disable_and_relabelled_connector_cannot_preserve_cad_identity(self):
        construction = load_stock()
        for alteration in ("collision", "connector", "inertia"):
            with self.subTest(alteration=alteration):
                world = make_world(construction)
                model = world._model
                if alteration == "collision":
                    model.geom("part.solar-01.panel.collision.0").contype[0] = 0
                elif alteration == "connector":
                    panel = next(
                        p.part for p in construction.parts if p.part.part_name == "solar-01.panel"
                    )
                    model.site("part." + panel.connectors[0].connector_name).pos[0] += 0.04
                else:
                    model.body("part.solar-01.panel").inertia[:] *= 0.5
                evaluator = NativeGoalEvaluator(
                    model, construction, goal_anchors(), accepted_goal_sha256=GOAL_SHA256
                )
                result = evaluator.sample(world._data)
                self.assertEqual(
                    next(
                        r.status
                        for r in result.requirements
                        if r.name == "part-present:solar-01.panel"
                    ),
                    "FAIL",
                )

    def test_extra_native_construction_body_invalidates_frozen_inventory(self):
        import copy
        import xml.etree.ElementTree as ET
        import mujoco

        construction = load_stock()
        root = ET.fromstring(make_world(construction).mjcf)
        duplicate = copy.deepcopy(root.find("worldbody/body[@name='part.solar-01.panel']"))
        for element in duplicate.iter():
            if element.get("name"):
                element.set("name", element.get("name").replace("solar-01.panel", "extra-panel"))
        root.find("worldbody").append(duplicate)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        evaluator = NativeGoalEvaluator(
            model, construction, goal_anchors(), accepted_goal_sha256=GOAL_SHA256
        )
        result = evaluator.sample(data)
        self.assertTrue(
            all(r.status == "FAIL" for r in result.requirements if r.kind == "part-present")
        )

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

    def test_preassembled_fixture_requires_full_released_stability_window(self):
        import mujoco

        model, data, construction, anchors = assembled_fixture()
        evaluator = NativeGoalEvaluator(
            model, construction, anchors, accepted_goal_sha256=GOAL_SHA256
        )
        self.assertFalse(evaluator.sample(data).physical_checks_passed)
        for _ in range(4000):
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            result = evaluator.sample(data)
        self.assertTrue(
            result.physical_checks_passed, [r for r in result.requirements if r.status == "FAIL"]
        )
        stable = {r.name: r.status for r in result.requirements if r.kind == "assembly-stable"}
        for i in range(1, 5):
            self.assertEqual(stable[f"assembly-stable:solar-{i:02}"], "PASS")
        for i in range(1, 3):
            self.assertEqual(stable[f"assembly-stable:rack-{i:02}"], "PASS")
        self.assertEqual(result.operational_inspection, "NOT_EVALUATED")
        # A later contradiction withdraws the physical verdict immediately.
        latch = model.equality("assembly.rack-01.left-to-lower").id
        data.eq_active[latch] = 0
        self.assertFalse(evaluator.sample(data).physical_checks_passed)
        data.eq_active[latch] = 1
        self.assertFalse(evaluator.sample(data).physical_checks_passed)
        # Neither a restored latch nor an unobserved time gap is stability.
        for _ in range(2):
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        result = evaluator.sample(data)
        self.assertTrue(
            all(r.status == "FAIL" for r in result.requirements if r.kind == "assembly-stable")
        )


def goal_anchors():
    return {
        **{f"solar-{i:02}": Pose((i * 3 - 9, -7, 0)) for i in range(1, 5)},
        "rack-01": Pose((-6, -3, 0)),
        "rack-02": Pose((0, -3, 0)),
    }


def assembled_fixture():
    """Precompiled evaluator fixture, explicitly not construction trajectory evidence."""
    import xml.etree.ElementTree as ET
    import mujoco

    construction = load_stock()
    root = ET.fromstring(make_world(construction).mjcf)
    anchors = goal_anchors()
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

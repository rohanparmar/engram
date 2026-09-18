"""Public export/check seam against the installed native FreeCAD kernel."""

import json
import hashlib
from pathlib import Path
import tempfile
import unittest

from factory_cad import build_factory
import FreeCAD as App


class FactoryCadTests(unittest.TestCase):
    def feedback_fixture(self, directory):
        source = directory / "source"
        build_factory(source)
        world = source / "plan-v1.json"
        points = [[-14, 0.4, 83], [-10, 0.4, 83], [-10, 2, 83]]
        observation = {
            "schema": "engram.synthetic-observation.v1",
            "source": "synthetic-geometry-raycast",
            "frame": "factory-world",
            "units": "metres",
            "timestamp": 44,
            "worldPoints": points,
            "objectIds": ["footing-existing-01"] * 3,
        }
        observation_path = directory / "observation.json"
        observation_path.write_text(json.dumps(observation, separators=(",", ":")))
        feedback = {
            "schema": "engram.synthetic-feedback.v1",
            "event_id": "synthetic-obstacle-unit-fixture",
            "type": "observed-obstacle",
            "source": "synthetic-geometry-raycast",
            "sourceWorldSha256": hashlib.sha256(world.read_bytes()).hexdigest(),
            "observationSha256": hashlib.sha256(observation_path.read_bytes()).hexdigest(),
            "timestamp": 44,
            "frame": "factory-world",
            "units": "metres",
            "worldAxes": "x-right,y-up,z-front",
            "objectId": "footing-existing-01",
            "corridorRevisionId": "factory-v1",
            "visibleSurfacePoints": points,
            "observedBounds": {"min": [-14, 0.4, 83], "max": [-10, 2, 83]},
            "voxelSize": 0.4,
            "occupiedCells": [
                {
                    "index": [-35, 1, 207],
                    "center": [-13.8, 0.6, 83],
                    "state": "occupied",
                    "timestamp": 44,
                    "objectIds": ["footing-existing-01"],
                }
            ],
            "coverage": "visible-first-surfaces-only",
        }
        feedback_path = directory / "feedback.json"
        feedback_path.write_text(json.dumps(feedback))
        return feedback_path, observation_path, world

    def test_v1_is_editable_and_conflicts_without_accepting_v2(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "export"
            result = build_factory(output)
            self.assertEqual(result["status"], "AWAITING_OBSERVATION_FEEDBACK")
            self.assertFalse((output / "factory-v2.FCStd").exists())
            self.assertTrue((output / "factory-v1.FCStd").is_file())
            self.assertTrue((output / "factory-v1.step").is_file())
            self.assertEqual(
                result["parameters_sha256"],
                hashlib.sha256((output / "parameters.json").read_bytes()).hexdigest(),
            )
            plan = json.loads((output / "plan-v1.json").read_text())
            self.assertEqual(len(plan["halls"]), 8)
            self.assertEqual(plan["inspection"]["center_m"], [-42, 2, 67])
            self.assertEqual(result["v1_check"]["inspection_target"]["size_m"], [1.2, 0.18, 0.5])
            self.assertTrue(result["v1_check"]["inspection_target"]["passes"])
            self.assertEqual(plan["corridor"]["path_xz_m"], [[-130, 80], [130, 80]])
            self.assertAlmostEqual(
                result["v1_check"]["obstacles"]["footing-existing-01"]["overlap_m3"], 5.76, places=6
            )
            self.assertFalse(result["v1_check"]["passes"])

    def test_bound_feedback_revises_only_corridor_and_junction_with_real_clearance(self):
        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            feedback, observation, world = self.feedback_fixture(directory)
            output = directory / "revised"
            result = build_factory(output, feedback, observation, world)
            self.assertEqual(result["status"], "CONCEPT_REVISION_ACCEPTED")
            self.assertAlmostEqual(result["v2_check"]["minimum_clearance_m"], 2.5, places=6)
            self.assertAlmostEqual(result["v2_check"]["overlap_m3"], 0, places=9)
            self.assertAlmostEqual(
                result["v2_check"]["obstacles"]["footing-existing-01"]["minimum_clearance_m"],
                7,
                places=6,
            )
            self.assertAlmostEqual(
                result["v2_check"]["obstacles"]["staging-occluder-01"]["minimum_clearance_m"],
                2.5,
                places=6,
            )
            v1 = json.loads((output / "plan-v1.json").read_text())
            v2 = json.loads((output / "plan-v2.json").read_text())
            for key in (
                "halls",
                "solar",
                "footing",
                "staging",
                "ground",
                "service_yard",
                "material_staging",
                "inspection",
            ):
                self.assertEqual(v1[key], v2[key])
            self.assertEqual(v2["junction"]["position_xz_m"], [1, 80])
            self.assertEqual(
                v2["acceptance"]["feedback_event_id"], "synthetic-obstacle-unit-fixture"
            )
            doc = App.openDocument(str(output / "factory-v2.FCStd"))
            try:
                for index, (y, x) in enumerate(
                    ((y, x) for y in (42000, -35000) for x in (-84000, -28000, 28000, 84000)),
                    start=1,
                ):
                    bounds = doc.getObject(f"hall_{index:02}").Shape.BoundBox
                    self.assertEqual((bounds.XMin, bounds.XMax), (x - 20000, x + 20000))
                    self.assertEqual((bounds.YMin, bounds.YMax), (y - 24000, y + 24000))
                    self.assertEqual((bounds.ZMin, bounds.ZMax), (0, 14000))
                self.assertAlmostEqual(doc.CorridorSegment2.Width.Value, 16000)
                cell = doc.Parameters.getCellFromAlias("corridor_p2_z")
                doc.Parameters.set(cell, "=94000 mm")
                doc.recompute()
                self.assertAlmostEqual(doc.CorridorSegment2.Width.Value, 18000)
            finally:
                App.closeDocument(doc.Name)

    def test_unbound_or_inconsistent_feedback_never_exports_a_revision(self):
        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            feedback_path, observation, world = self.feedback_fixture(directory)
            original = json.loads(feedback_path.read_text())
            mutations = {
                "wrong_observation": {"observationSha256": "0" * 64},
                "wrong_world": {"sourceWorldSha256": "0" * 64},
                "wrong_object": {"objectId": "another-footing"},
                "wrong_revision": {"corridorRevisionId": "factory-v2"},
                "late_observation": {"timestamp": 54},
                "invented_surface": {"visibleSurfacePoints": [[0, 0, 0]] * 3},
                "missing_occupancy": {"occupiedCells": []},
                "invented_full_bounds": {
                    "observedBounds": {"min": [-15, 0, 77], "max": [-9, 2.4, 83]}
                },
            }
            for label, changes in mutations.items():
                with self.subTest(label=label):
                    feedback_path.write_text(json.dumps({**original, **changes}))
                    output = directory / label
                    with self.assertRaises(ValueError):
                        build_factory(output, feedback_path, observation, world)
                    self.assertFalse(output.exists())

    def test_matching_hash_cannot_substitute_a_different_registered_world(self):
        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            feedback_path, observation, world = self.feedback_fixture(directory)
            changed = json.loads(world.read_text())
            changed["footing"]["center_m"][0] = 0
            world.write_text(json.dumps(changed))
            feedback = json.loads(feedback_path.read_text())
            feedback["sourceWorldSha256"] = hashlib.sha256(world.read_bytes()).hexdigest()
            feedback_path.write_text(json.dumps(feedback))
            output = directory / "revised"
            with self.assertRaisesRegex(ValueError, "Registered source world differs"):
                build_factory(output, feedback_path, observation, world)
            self.assertFalse(output.exists())

    def test_replay_edits_native_v1_into_the_checked_v2_geometry(self):
        from replay import apply_revision

        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            feedback, observation, world = self.feedback_fixture(directory)
            output = directory / "revised"
            build_factory(output, feedback, observation, world)
            plan = json.loads((output / "plan-v2.json").read_text())
            doc = App.openDocument(str(output / "factory-v1.FCStd"))
            try:
                original_hall = doc.hall_01.Shape.copy()
                result = apply_revision(doc, plan)
                self.assertEqual(doc.GeometryCheck.RevisionId, "factory-v2")
                self.assertEqual(len(doc.Corridor.Group), 6)
                self.assertAlmostEqual(result["staging-occluder-01"]["minimum_clearance_m"], 2.5)
                self.assertAlmostEqual(result["footing-existing-01"]["minimum_clearance_m"], 7)
                self.assertAlmostEqual(original_hall.cut(doc.hall_01.Shape).Volume, 0)
                self.assertAlmostEqual(doc.corridor_junction.Placement.Base.x, -2000)
            finally:
                App.closeDocument(doc.Name)

    def test_projection_preserves_the_registered_inspection_world_coordinate(self):
        from replay import cad_projection

        projection = cad_projection()
        point = [-42, 2, 67, 1]
        matrix = projection["cad_from_world_row_major"]
        cad = [sum(matrix[row * 4 + col] * point[col] for col in range(4)) for row in range(4)]
        self.assertEqual(cad, [-42000, -67000, 2000, 1])
        inverse = projection["world_from_cad_row_major"]
        world = [sum(inverse[row * 4 + col] * cad[col] for col in range(4)) for row in range(4)]
        self.assertEqual(world, point)
        pose = projection["world_camera"]
        self.assertEqual(pose["target_m"], [-14, 0, 82])
        self.assertAlmostEqual(pose["position_m"][1], 176.066568132, places=6)
        self.assertAlmostEqual(pose["position_m"][2], 119.424104347, places=6)


if __name__ == "__main__":
    unittest.main()

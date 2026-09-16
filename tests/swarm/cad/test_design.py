"""Native CAD checks at the bounded Design inspection/validation/export seam.

SW-04 establishes these seams. No simulator, database, model or mock CAD kernel.
"""

from dataclasses import replace
import hashlib
import json
import math
from pathlib import Path
import struct
import tempfile
import unittest
import xml.etree.ElementTree as ET

import numpy as np
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepGProp import BRepGProp
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopLoc import TopLoc_Location
from OCP.gp import gp_Quaternion, gp_Trsf, gp_Vec

from engram_swarm.cad import CadError, Design, Pose


class NativeDesignTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.design = Design.load_default()

    def test_step_reimport_and_glb_vertices_match_exact_bom(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "export"
            exported = self.design.export_package(root)
            manifest = json.loads((root / "manifest.json").read_bytes())
            self.assertEqual(exported.reference.design_sha256, self.design.design_sha256)
            self.assertEqual(manifest["parts_count"], 28)
            for artifact in manifest["artifacts"]:
                content = (root / artifact["relative_path"]).read_bytes()
                self.assertEqual(hashlib.sha256(content).hexdigest(), artifact["sha256"])
            complete = read_step(root / "construction.step")
            self.assertEqual(complete["solids"], 28)
            glb_parts = read_glb_vertices(root / "construction.glb")
            self.assertEqual(
                set(glb_parts), {p.part_name for p in self.design.inspect("design").parts}
            )
            assembly_by_name = {
                a.assembly_name: a for a in self.design.inspect("design").assemblies
            }
            for part in self.design.inspect("design").parts:
                with self.subTest(part=part.part_name):
                    imported = read_step(root / "parts" / f"{part.part_name}.step")
                    self.assertEqual(imported["solids"], 1)
                    np.testing.assert_allclose(
                        imported["dimensions_m"], part.dimensions_m, atol=1e-8
                    )
                    self.assertAlmostEqual(imported["volume_m3"], part.volume_m3, places=10)
                    np.testing.assert_allclose(
                        imported["center_m"], part.center_of_mass_m, atol=1e-9
                    )
                    np.testing.assert_allclose(
                        imported["inertia_m5"] * part.density_kg_m3, part.inertia_kg_m2, atol=1e-8
                    )
                    # Independently decode actual binary vertices, not accessor min/max labels.
                    vertices = glb_parts[part.part_name]
                    scene_vertices = vertices[:, [0, 2, 1]] * [1, -1, 1]
                    np.testing.assert_allclose(
                        scene_vertices.max(0) - scene_vertices.min(0), part.dimensions_m, atol=2e-6
                    )
                    expected_bottom = (
                        np.array(assembly_by_name[part.assembly_name].overview_pose.xyz_m)
                        + part.assembly_pose.xyz_m
                    )
                    np.testing.assert_allclose(
                        (scene_vertices.max(0) + scene_vertices.min(0)) / 2,
                        expected_bottom + [0, 0, part.dimensions_m[2] / 2],
                        atol=2e-6,
                    )
            # Independent analytic ring-plate calculation checks density and mm^5 -> kg*m^2.
            base = self.design.inspect("rack-01.base").parts[0]
            outer_mass, inner_mass = 0.9 * 0.7 * 0.008 * 2700, 0.7 * 0.5 * 0.008 * 2700
            expected = (
                (outer_mass * (0.7**2 + 0.008**2) - inner_mass * (0.5**2 + 0.008**2)) / 12,
                (outer_mass * (0.9**2 + 0.008**2) - inner_mass * (0.7**2 + 0.008**2)) / 12,
                (outer_mass * (0.9**2 + 0.7**2) - inner_mass * (0.7**2 + 0.5**2)) / 12,
            )
            self.assertAlmostEqual(base.mass_kg, 6.048)
            np.testing.assert_allclose(np.diag(base.inertia_kg_m2), expected, atol=1e-10)

    def test_exact_source_inventory_and_native_mass_properties(self):
        inspection = self.design.inspect("design")
        self.assertEqual(len(inspection.assemblies), 6)
        self.assertEqual(len(inspection.parts), 28)
        self.assertEqual(len({p.part_name for p in inspection.parts}), 28)
        self.assertEqual(
            {a.assembly_name: len(a.part_names) for a in inspection.assemblies},
            {
                "solar-01": 4,
                "solar-02": 4,
                "solar-03": 4,
                "solar-04": 4,
                "rack-01": 6,
                "rack-02": 6,
            },
        )
        for part in inspection.parts:
            with self.subTest(part=part.part_name):
                self.assertGreater(part.volume_m3, 0)
                self.assertAlmostEqual(part.mass_kg, part.volume_m3 * part.density_kg_m3)
                self.assertTrue(all(row[i] > 0 for i, row in enumerate(part.inertia_kg_m2)))
                self.assertTrue(all(v > 0 for v in np.linalg.eigvalsh(part.inertia_kg_m2)))
                self.assertGreater(len(part.connectors), 0)
                self.assertGreater(len(part.grasp_frames), 0)
                if part.template_name == "solar-panel":
                    self.assertEqual(part.mass_kg, 16.0)
                    self.assertEqual(part.minimum_manipulators, 2)
                    self.assertEqual(part.dimensions_m, (1.2, 0.8, 0.035))
                else:
                    self.assertLessEqual(part.mass_kg, 10.0)
                    self.assertEqual(part.minimum_manipulators, 1)

    def test_recipe_revision_cannot_reuse_accepted_goal_or_invalid_physics(self):
        root = Path(__file__).resolve().parents[3]
        original = json.loads((root / "demo/swarm/cad/design-v1/recipe.json").read_bytes())
        changed = json.loads(json.dumps(original))
        changed["templates"]["solar-panel"]["plate_mm"][0] = 1100
        with self.assertRaises(CadError) as caught:
            Design(json.dumps(changed).encode(), self.design.goal_sha256)
        self.assertEqual(caught.exception.code, "GOAL_CONFLICT")
        for invalid in (
            {**original, "solar_count": 3},
            {**original, "aluminium_density_kg_m3": -2700},
            {**original, "aluminium_density_kg_m3": math.nan},
            {**original, "tolerances": {**original["tolerances"], "orientation_rad": 1.0}},
        ):
            with self.subTest(invalid=invalid):
                with self.assertRaises(CadError):
                    Design(json.dumps(invalid).encode(), None)

    def test_bounded_native_render_and_untrusted_names(self):
        render = self.design.render("solar-01", "isometric")
        self.assertEqual(render.reference.cad_element_name, "solar-01")
        self.assertEqual(render.reference.goal_sha256, self.design.goal_sha256)
        self.assertEqual(render.media_type, "image/svg+xml")
        document = ET.fromstring(render.svg)
        self.assertGreater(len(document.findall(".//{http://www.w3.org/2000/svg}path")), 10)
        self.assertNotEqual(render.svg, self.design.render("solar-01", "top").svg)
        for bad_name in (
            "../../secrets",
            "__import__('os').system('true')",
            "<script/>",
            ["solar-01"],
        ):
            with self.subTest(name=bad_name):
                with self.assertRaises(CadError):
                    self.design.inspect(bad_name)
        with self.assertRaises(CadError):
            self.design.render("solar-01", "eval:python")

    def test_native_clearance_distinguishes_intended_contact_and_intersection(self):
        from engram_swarm.cad import PlacedPart

        parts = self.design.inspect("design").parts
        assemblies = {a.assembly_name: a for a in self.design.inspect("design").assemblies}
        placements = tuple(
            PlacedPart(
                p.part_name,
                Pose(
                    tuple(
                        a + b
                        for a, b in zip(
                            p.assembly_pose.xyz_m, assemblies[p.assembly_name].overview_pose.xyz_m
                        )
                    )
                ),
            )
            for p in parts
        )
        result = self.design.check_clearance(placements)
        self.assertTrue(result.geometrically_clear)
        self.assertEqual(len(result.pairs), 378)
        overlap = self.design.check_clearance(
            (PlacedPart("solar-01.panel", Pose()), PlacedPart("solar-02.panel", Pose()))
        )
        self.assertFalse(overlap.geometrically_clear)
        self.assertGreater(overlap.pairs[0].overlap_m3, 0.02)
        self.assertEqual(overlap.pairs[0].required_clearance_m, 0.005)
        gap = self.design.check_clearance(
            (PlacedPart("solar-01.panel", Pose()), PlacedPart("solar-02.panel", Pose((1.21, 0, 0))))
        )
        self.assertTrue(gap.geometrically_clear)
        self.assertAlmostEqual(gap.pairs[0].distance_m, 0.01, places=8)
        with self.assertRaises(CadError):
            self.design.check_clearance((placements[0], placements[0]))
        with self.assertRaises(CadError):
            self.design.check_clearance(placements * 2)

    def test_panel_requires_two_capable_arms_and_reachable_declared_grasps(self):
        from engram_swarm.cad import WorkerCapability
        import cadquery as cq

        arms = nominal_capabilities()
        target = self.design.inspect("solar-01.panel").parts[0].assembly_pose

        def check(names, bindings=arms, pose=target):
            return self.design.check_manipulation(
                "solar-01.panel", pose, names, trusted_capabilities=bindings
            )

        self.assertTrue(check(("A1", "L1")).nominally_feasible)
        self.assertFalse(check(("A1",)).nominally_feasible)
        self.assertFalse(check(("A1", "A1")).nominally_feasible)
        carrier = WorkerCapability("C1", "3" * 64, ("pallet_transport",), 30, 1.2, Pose(), False)
        self.assertFalse(check(("C1",), (carrier,)).nominally_feasible)
        self.assertFalse(
            check(
                ("A1", "L1"), (replace(arms[0], manipulation_payload_kg=7.9), arms[1])
            ).nominally_feasible
        )
        self.assertFalse(
            check(
                ("A1", "L1"), (replace(arms[0], cooperative_lift=False), arms[1])
            ).nominally_feasible
        )
        self.assertFalse(
            check(("A1", "L1"), pose=Pose((10, 0, target.xyz_m[2]))).nominally_feasible
        )
        self.assertEqual(check(("A1", "L1")).nominal_load_per_worker_kg, 8)
        # Each frozen lifting/tool frame lies on a real exported solid surface,
        # not in the hollow mast, empty rack frame or a part's bounding box.
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "export"
            self.design.export_package(root)
            for part in self.design.inspect("design").parts:
                imported = cq.importers.importStep(
                    str(root / "parts" / f"{part.part_name}.step")
                ).val()
                for frame in part.grasp_frames:
                    vertex = cq.Vertex.makeVertex(*(v * 1000 for v in frame.xyz_m))
                    distance = min(face.distance(vertex) for face in imported.Faces()) / 1000
                    self.assertLess(distance, 1e-8, part.part_name)

    def test_frozen_goal_rejects_missing_duplicate_cyclic_and_infeasible_plans(self):
        from engram_swarm.cad import PlanProposal, WorkerCapability

        tasks = candidate_plan(self.design)
        self.assertEqual(len(tasks), 34)
        self.assertEqual(len(self.design.goal.requirements), 96)
        capabilities = nominal_capabilities() + (
            WorkerCapability("I1", "4" * 64, ("inspection",), 0, 3, Pose((0, -0.8, 1)), False),
        )
        stock = tuple(p.part_name for p in self.design.inspect("design").parts)

        def check(proposed=tasks, goal=None, available=stock):
            return self.design.validate_plan(
                PlanProposal(goal or self.design.goal_sha256, proposed),
                trusted_capabilities=capabilities,
                stock_part_names=available,
            )

        self.assertTrue(check().nominally_feasible)
        # Independent assemblies may run in a different order; the goal is fixed.
        self.assertTrue(check(tuple(reversed(tasks))).nominally_feasible)
        missing = tuple(
            replace(
                t,
                requirement_names=tuple(
                    r for r in t.requirement_names if r != "mate:solar-01.rail-to-panel"
                ),
            )
            for t in tasks
        )
        self.assertFalse(check(missing).nominally_feasible)
        duplicate = (replace(tasks[0], requirement_names=tasks[0].requirement_names * 2),) + tasks[
            1:
        ]
        self.assertFalse(check(duplicate).nominally_feasible)
        dropped_tray = tuple(t for t in tasks if t.cad_element_name != "rack-01.tray-upper")
        self.assertFalse(check(dropped_tray).nominally_feasible)
        cycle = (
            (replace(tasks[0], depends_on=(tasks[-1].task_name,)),)
            + tasks[1:-1]
            + (replace(tasks[-1], depends_on=tasks[-1].depends_on + (tasks[0].task_name,)),)
        )
        self.assertFalse(check(cycle).nominally_feasible)
        no_support_order = tuple(
            replace(t, depends_on=()) if t.cad_element_name == "solar-01.panel" else t
            for t in tasks
        )
        self.assertFalse(check(no_support_order).nominally_feasible)
        solo = tuple(
            replace(t, worker_names=("A1",)) if t.cad_element_name == "solar-01.panel" else t
            for t in tasks
        )
        self.assertFalse(check(solo).nominally_feasible)
        self.assertFalse(check(goal="0" * 64).nominally_feasible)
        self.assertFalse(check(available=stock[:-1]).nominally_feasible)
        self.assertFalse(check(available=stock + (stock[0],)).nominally_feasible)
        with self.assertRaises(CadError):
            Design.load_default(accepted_goal_sha256="0" * 64)

    def test_all_required_mates_and_negative_alignment_are_geometry_checks(self):
        for mate in self.design.inspect("design").mates:
            support = self.design.inspect(mate.support_part_name).parts[0]
            installed = self.design.inspect(mate.installed_part_name).parts[0]
            with self.subTest(mate=mate.mate_name):
                result = self.design.validate_mate(
                    mate.mate_name, support.assembly_pose, installed.assembly_pose
                )
                self.assertTrue(result.geometrically_feasible)
                self.assertTrue(result.geometric_contact)
                self.assertLess(result.position_error_m, 1e-9)
                self.assertLess(result.orientation_error_rad, 1e-9)
                # Candidate geometry is explicitly never an observed physical latch.
                self.assertFalse(result.physical_effect_verified)
        support = self.design.inspect("solar-01.rail").parts[0].assembly_pose
        target = self.design.inspect("solar-01.panel").parts[0].assembly_pose
        displaced = Pose(tuple(v + d for v, d in zip(target.xyz_m, (0.021, 0, 0))))
        self.assertFalse(
            self.design.validate_mate(
                "solar-01.rail-to-panel", support, displaced
            ).geometrically_feasible
        )
        rotated = Pose(
            target.xyz_m, (0, 0, math.sin(math.radians(4) / 2), math.cos(math.radians(4) / 2))
        )
        self.assertFalse(
            self.design.validate_mate(
                "solar-01.rail-to-panel", support, rotated
            ).geometrically_feasible
        )
        unsupported = Pose((0, 0, target.xyz_m[2] + 0.01))
        self.assertFalse(
            self.design.validate_mate(
                "solar-01.rail-to-panel", support, unsupported
            ).geometrically_feasible
        )
        with self.assertRaises(CadError):
            self.design.validate_mate("solar-01.rail-to-panel", support, Pose((math.nan, 0, 0)))

    def test_mate_coordinate_transform_and_input_bounds(self):
        angle = math.pi / 2
        rotation = (0, 0, math.sin(angle / 2), math.cos(angle / 2))
        support = Pose((2, -3, 1.04), rotation)
        installed = Pose((2, -3, 1.1), rotation)
        self.assertTrue(
            self.design.validate_mate(
                "solar-01.rail-to-panel", support, installed
            ).geometrically_feasible
        )
        sign_reversed = Pose(installed.xyz_m, tuple(-q for q in rotation))
        self.assertTrue(
            self.design.validate_mate(
                "solar-01.rail-to-panel", support, sign_reversed
            ).geometrically_feasible
        )
        for pose in (
            Pose((51, 0, 0)),
            Pose((True, 0, 0)),
            Pose((0, 0, 0), (0, 0, 0, 0)),
            Pose((0, 0, 0), (0, 0, 0, 2)),
        ):
            with self.subTest(pose=pose):
                with self.assertRaises(CadError):
                    self.design.validate_mate("solar-01.rail-to-panel", support, pose)

    def test_committed_package_is_the_same_frozen_native_design(self):
        from dataclasses import asdict

        root = Path(__file__).resolve().parents[3] / "demo/swarm/cad/design-v1/export"
        manifest = json.loads((root / "manifest.json").read_bytes())
        self.assertEqual(manifest["reference"]["design_sha256"], self.design.design_sha256)
        self.assertEqual(manifest["reference"]["goal_sha256"], self.design.goal_sha256)
        self.assertEqual(manifest["source_sha256"], self.design.source_sha256)
        for artifact in manifest["artifacts"]:
            content = (root / artifact["relative_path"]).read_bytes()
            self.assertEqual(len(content), artifact["bytes"])
            self.assertEqual(hashlib.sha256(content).hexdigest(), artifact["sha256"])
        bom = json.loads((root / "bom.json").read_bytes())
        goal = json.loads((root / "goal.json").read_bytes())
        connectors = json.loads((root / "connectors.json").read_bytes())
        self.assertEqual(len(goal["requirements"]), 96)
        self.assertEqual(
            goal["requirements"],
            json.loads(json.dumps([asdict(r) for r in self.design.goal.requirements])),
        )
        self.assertEqual(len(connectors["mates"]), 28)
        self.assertEqual(read_step(root / "construction.step")["solids"], 28)
        vertices = read_glb_vertices(root / "construction.glb")
        self.assertEqual({p["part_name"] for p in bom["parts"]}, set(vertices))
        reimported = {}
        for part in bom["parts"]:
            actual = read_step(root / "parts" / f"{part['part_name']}.step")
            reimported[part["part_name"]] = actual["shape"].Moved(
                TopLoc_Location(independent_transform(part["assembly_pose"]))
            )
            np.testing.assert_allclose(actual["dimensions_m"], part["dimensions_m"], atol=1e-8)
            np.testing.assert_allclose(
                actual["inertia_m5"] * part["density_kg_m3"], part["inertia_kg_m2"], atol=1e-8
            )
            self.assertAlmostEqual(
                actual["volume_m3"] * part["density_kg_m3"], part["mass_kg"], places=8
            )
            displayed = vertices[part["part_name"]][:, [0, 2, 1]] * [1, -1, 1]
            np.testing.assert_allclose(
                displayed.max(0) - displayed.min(0), part["dimensions_m"], atol=2e-6
            )
        parts_by_name = {p["part_name"]: p for p in bom["parts"]}
        frames = {c["connector_name"]: c for c in connectors["connectors"]}
        required_mates = {
            r["cad_element_name"] for r in goal["requirements"] if r["kind"] == "mate"
        }
        self.assertEqual(required_mates, {m["mate_name"] for m in connectors["mates"]})
        for mate in connectors["mates"]:
            first = mate["support_part_name"]
            second = mate["installed_part_name"]
            # Apply poses read from frozen BOM to separately reimported OCCT solids.
            measured = BRepExtrema_DistShapeShape(reimported[first], reimported[second])
            self.assertTrue(measured.IsDone(), mate["mate_name"])
            self.assertLessEqual(measured.Value() / 1000, 0.00001, mate["mate_name"])
            a = independent_transform(parts_by_name[first]["assembly_pose"]).Multiplied(
                independent_transform(frames[mate["support_connector_name"]]["pose"])
            )
            b = independent_transform(parts_by_name[second]["assembly_pose"]).Multiplied(
                independent_transform(frames[mate["installed_connector_name"]]["pose"])
            )
            self.assertLess(
                a.TranslationPart().Subtracted(b.TranslationPart()).Modulus() / 1000, 1e-9
            )


def candidate_plan(design):
    """A deterministic proposal fixture; it is never used as the LIVE planner."""
    from engram_swarm.cad import PlanTask

    inspection = design.inspect("design")
    tasks = []
    for part in inspection.parts:
        installing = [m for m in inspection.mates if m.installed_part_name == part.part_name]
        requirements = (f"part-present:{part.part_name}", f"part-pose:{part.part_name}") + tuple(
            f"mate:{m.mate_name}" for m in installing
        )
        tasks.append(
            PlanTask(
                f"place-{part.part_name}",
                part.part_name,
                requirements,
                tuple(f"place-{m.support_part_name}" for m in installing),
                ("A1", "L1") if part.minimum_manipulators == 2 else ("A1",),
            )
        )
    for assembly in inspection.assemblies:
        tasks.append(
            PlanTask(
                f"inspect-{assembly.assembly_name}",
                assembly.assembly_name,
                (
                    f"assembly-stable:{assembly.assembly_name}",
                    f"assembly-inspected:{assembly.assembly_name}",
                ),
                tuple(f"place-{p}" for p in assembly.part_names),
                ("I1",),
            )
        )
    return tuple(tasks)


def nominal_capabilities():
    """Trusted test-only manifest bindings in each assembly's local workcell.

    These are not registrations or claims that the G1 bases have actual arms.
    """
    from engram_swarm.cad import WorkerCapability

    return (
        WorkerCapability("A1", "1" * 64, ("assembly",), 10, 1.2, Pose((-0.6, -0.5, 0.4)), True),
        WorkerCapability("L1", "2" * 64, ("assembly",), 10, 1.2, Pose((0.6, -0.5, 0.4)), True),
    )


def read_step(path):
    """Fresh OCCT STEP reader, independent of the authoring/import wrapper."""
    reader = STEPControl_Reader()
    if reader.ReadFile(str(path)) != IFSelect_RetDone:
        raise AssertionError(f"STEP import failed: {path.name}")
    reader.TransferRoots()
    shape = reader.OneShape()
    explorer, count = TopExp_Explorer(shape, TopAbs_SOLID), 0
    while explorer.More():
        count += 1
        explorer.Next()
    box = Bnd_Box()
    BRepBndLib.Add_s(shape, box)
    xmin, ymin, zmin, xmax, ymax, zmax = box.Get()
    properties = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, properties)
    center = properties.CentreOfMass()
    matrix = properties.MatrixOfInertia()
    return {
        "shape": shape,
        "solids": count,
        "dimensions_m": np.array([xmax - xmin, ymax - ymin, zmax - zmin]) / 1000,
        "volume_m3": properties.Mass() * 1e-9,
        "center_m": np.array([center.X(), center.Y(), center.Z()]) / 1000,
        "inertia_m5": np.array([[matrix.Value(i, j) for j in range(1, 4)] for i in range(1, 4)])
        * 1e-15,
    }


def independent_transform(pose):
    transform = gp_Trsf()
    transform.SetRotation(gp_Quaternion(*pose["quaternion_xyzw"]))
    transform.SetTranslationPart(gp_Vec(*(v * 1000 for v in pose["xyz_m"])))
    return transform


def read_glb_vertices(path):
    data = path.read_bytes()
    magic, version, total = struct.unpack_from("<III", data)
    if (magic, version, total) != (0x46546C67, 2, len(data)):
        raise AssertionError("invalid GLB header")
    json_length, kind = struct.unpack_from("<II", data, 12)
    if kind != 0x4E4F534A:
        raise AssertionError("missing GLB JSON")
    document = json.loads(data[20 : 20 + json_length])
    binary_length, kind = struct.unpack_from("<II", data, 20 + json_length)
    if kind != 0x004E4942:
        raise AssertionError("missing GLB buffer")
    binary = data[28 + json_length : 28 + json_length + binary_length]
    result = {}

    def visit(index, parent):
        node = document["nodes"][index]
        x, y, z, w = node.get("rotation", [0, 0, 0, 1])
        rotation = np.array(
            [
                [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
            ]
        )
        local = np.eye(4)
        local[:3, :3] = rotation @ np.diag(node.get("scale", [1, 1, 1]))
        local[:3, 3] = node.get("translation", [0, 0, 0])
        if "matrix" in node:
            local = np.array(node["matrix"]).reshape((4, 4), order="F")
        transform = parent @ local
        if "mesh" in node:
            rows = []
            for primitive in document["meshes"][node["mesh"]]["primitives"]:
                accessor = document["accessors"][primitive["attributes"]["POSITION"]]
                if (accessor["type"], accessor["componentType"]) != ("VEC3", 5126):
                    raise AssertionError("unexpected vertex encoding")
                view = document["bufferViews"][accessor["bufferView"]]
                offset = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
                stride = view.get("byteStride", 12)
                for i in range(accessor["count"]):
                    xyz = struct.unpack_from("<fff", binary, offset + i * stride)
                    rows.append((transform @ [*xyz, 1])[:3])
            result[node["name"]] = np.array(rows)
        for child in node.get("children", []):
            visit(child, transform)

    for node in document["scenes"][document.get("scene", 0)]["nodes"]:
        visit(node, np.eye(4))
    return result


if __name__ == "__main__":
    unittest.main()

"""Staged local Codex macro: edit native CAD and export native views; no fake UI."""

import hashlib
import json
import math
from pathlib import Path

from factory_cad import App


def cad_projection():
    """Requested native CAD camera and the same pose in Three's metre frame."""
    rotation = App.Rotation(App.Vector(1, 0, 0), 12)
    target = App.Vector(-14000, -82000, 0)
    position = target + rotation.multVec(App.Vector(0, 0, 180000))
    up = rotation.multVec(App.Vector(0, 1, 0))
    return {
        "schema": "engram.native-cad-projection.v1",
        "scope": "Requested camera mapping; exported pixel framing requires native GUI verification.",
        "pixel_size": [1920, 1080],
        "cad_from_world_row_major": [1000, 0, 0, 0, 0, 0, -1000, 0, 0, 1000, 0, 0, 0, 0, 0, 1],
        "world_from_cad_row_major": [0.001, 0, 0, 0, 0, 0, 0.001, 0, 0, -0.001, 0, 0, 0, 0, 0, 1],
        "cad_camera": {
            "position_mm": list(position),
            "quaternion_xyzw": list(rotation.Q),
            "height_mm": 73000,
            "focal_distance_mm": 180000,
            "near_mm": 10,
            "far_mm": 1000000,
        },
        "world_camera": {
            "position_m": [position.x / 1000, position.z / 1000, -position.y / 1000],
            "target_m": [-14, 0, 82],
            "up": [up.x, up.z, -up.y],
            "orthographic": {
                "left": -73 * 16 / 9 / 2,
                "right": 73 * 16 / 9 / 2,
                "top": 36.5,
                "bottom": -36.5,
                "near": 0.01,
                "far": 1000,
            },
        },
    }


def apply_revision(doc, plan):
    """Edit the open V1 document and verify the resulting native solids against V2."""
    acceptance = plan.get("acceptance", {})
    if (
        doc.GeometryCheck.RevisionId != "factory-v1"
        or acceptance.get("authority") != "authored-concept-only"
        or acceptance.get("revision_id") != "factory-v2"
        or not acceptance.get("geometry_check", {}).get("passes")
    ):
        raise ValueError("Replay requires native V1 and a checked concept V2 acceptance")
    doc.openTransaction("Apply observation-bound corridor revision")
    try:
        # Reserved rows avoid existing source parameters; retained aliases stay editable.
        next_row = 1000

        def parameter(alias, metres):
            nonlocal next_row
            cell = doc.Parameters.getCellFromAlias(alias)
            if not cell:
                cell = f"B{next_row}"
                doc.Parameters.set(f"A{next_row}", alias)
                doc.Parameters.setAlias(cell, alias)
                next_row += 1
            doc.Parameters.set(cell, f"={metres * 1000:.8f} mm")
            return f"Parameters.{alias}"

        width = parameter("corridor_width", plan["corridor"]["width_m"])
        height = parameter("corridor_height", plan["corridor"]["height_m"])
        points = [
            (parameter(f"corridor_p{i}_x", x), parameter(f"corridor_p{i}_z", z))
            for i, (x, z) in enumerate(plan["corridor"]["path_xz_m"])
        ]
        for i, ((x1, z1), (x2, z2)) in enumerate(zip(points, points[1:]), start=1):
            obj = doc.getObject(f"CorridorSegment{i}")
            if obj is None:
                obj = doc.addObject("Part::Box", f"CorridorSegment{i}")
                doc.Corridor.addObject(obj)
            for field, expression in {
                "Length": f"abs({x2}-{x1})+{width}",
                "Width": f"abs({z2}-{z1})+{width}",
                "Height": height,
                "Placement.Base.x": f"({x1}+{x2})/2-(abs({x2}-{x1})+{width})/2",
                "Placement.Base.y": f"-({z1}+{z2})/2-(abs({z2}-{z1})+{width})/2",
            }.items():
                obj.setExpression(field, expression)
        x, z = plan["junction"]["position_xz_m"]
        parameter("corridor_junction_x", x)
        parameter("corridor_junction_z", z)
        doc.recompute()
        road = doc.Corridor.Group[0].Shape
        for obj in doc.Corridor.Group[1:]:
            road = road.fuse(obj.Shape)
        checks = {}
        for key in ("footing", "staging"):
            object_id = plan[key]["id"]
            shape = doc.getObject(object_id.replace("-", "_")).Shape
            checks[object_id] = {
                "minimum_clearance_m": road.distToShape(shape)[0] / 1000,
                "overlap_m3": road.common(shape).Volume / 1e9,
            }
            expected = acceptance["geometry_check"]["obstacles"][object_id]
            if any(
                not math.isclose(value, expected[field], abs_tol=1e-7)
                for field, value in checks[object_id].items()
            ):
                raise ValueError("Native edit differs from retained V2 geometry check")
        doc.GeometryCheck.RevisionId = "factory-v2"
        doc.GeometryCheck.FeedbackEventId = acceptance["feedback_event_id"]
        doc.GeometryCheck.MinimumClearance = (
            min(check["minimum_clearance_m"] for check in checks.values()) * 1000
        )
        doc.GeometryCheck.OverlapVolume = (
            sum(check["overlap_m3"] for check in checks.values()) * 1e9
        )
        doc.GeometryCheck.GeometricallyClear = True
        doc.recompute()
        doc.commitTransaction()
        return checks
    except Exception:
        doc.abortTransaction()
        raise


def run(artifacts, output):
    """Run inside native FreeCAD GUI. Images and edited replay stay outside source."""
    import FreeCADGui as Gui
    import pivy.coin  # noqa: F401 -- registers SWIG types returned by getCameraNode.

    artifacts, output = Path(artifacts), Path(output)
    manifest = json.loads((artifacts / "manifest.json").read_text())
    for name, entry in manifest.items():
        if hashlib.sha256((artifacts / name).read_bytes()).hexdigest() != entry["sha256"]:
            raise ValueError(f"Retained CAD artifact changed: {name}")
    plan = json.loads((artifacts / "plan-v2.json").read_text())
    output.mkdir(parents=True, exist_ok=False)
    projection = cad_projection()
    (output / "projection.json").write_text(json.dumps(projection, indent=2) + "\n")

    def record(step):
        with (output / "native-progress.jsonl").open("a") as receipt:
            receipt.write(json.dumps({"step": step}) + "\n")

    record("open-v1.begin")
    doc = App.openDocument(str(artifacts / "factory-v1.FCStd"))
    record("open-v1.end")

    def stage(document):
        record("stage.begin")
        if App.activeDocument() != document:
            App.setActiveDocument(document.Name)
        Gui.activeDocument().activeView().setAnimationEnabled(False)
        for obj in document.Objects:
            if not hasattr(obj, "Shape"):
                continue
            obj.ViewObject.Visibility = True
            obj.ViewObject.ShapeColor = (0.66, 0.69, 0.71)
            obj.ViewObject.LineColor = (0.23, 0.27, 0.29)
            obj.ViewObject.DisplayMode = "Flat Lines"
            obj.ViewObject.Transparency = 65
        for obj in document.Corridor.Group:
            obj.ViewObject.ShapeColor = (0.23, 0.52, 0.63)
            obj.ViewObject.Transparency = 0
        for name in ("footing_existing_01", "staging_occluder_01"):
            obj = document.getObject(name)
            obj.ViewObject.ShapeColor = (
                (0.71, 0.43, 0.24) if name.startswith("footing") else (0.43, 0.47, 0.46)
            )
            obj.ViewObject.Transparency = 0
        document.site_ground.ViewObject.ShapeColor = (0.91, 0.91, 0.88)
        document.site_ground.ViewObject.Transparency = 0
        view = Gui.activeDocument().activeView()
        view.setCameraType("Orthographic")
        pose = projection["cad_camera"]
        view.setCameraOrientation(tuple(pose["quaternion_xyzw"]))
        record("camera-node.begin")
        camera = view.getCameraNode()
        camera.position.setValue(*pose["position_mm"])
        camera.height.setValue(pose["height_mm"])
        camera.focalDistance.setValue(pose["focal_distance_mm"])
        camera.nearDistance.setValue(pose["near_mm"])
        camera.farDistance.setValue(pose["far_mm"])
        record("camera-node.end")
        view.setAxisCross(False)
        view.setCornerCrossVisible(False)
        Gui.Selection.clearSelection()
        # Avoid a nested Cocoa event pump while native accessibility objects change.
        record("stage.end")
        return view

    def snapshot(name):
        record(f"save-image.begin:{name}")
        view.saveImage(str(output / name), 1920, 1080, "White")
        record(f"save-image.end:{name}")

    view = stage(doc)
    snapshot("01-original-v1.png")
    record("revision.begin")
    checks = apply_revision(doc, plan)
    record("revision.end")
    # New segments need display styling; preserve the existing document and camera.
    for obj in doc.Corridor.Group:
        obj.ViewObject.ShapeColor = (0.23, 0.52, 0.63)
        obj.ViewObject.LineColor = (0.23, 0.27, 0.29)
        obj.ViewObject.DisplayMode = "Flat Lines"
        obj.ViewObject.Transparency = 0
    snapshot("02-edited-v2.png")
    doc.saveAs(str(output / "factory-v2-edited-replay.FCStd"))
    record("save-native-v2.end")
    receipt = {
        "disclosure": "Staged local Codex macro in native FreeCAD; authored world, concept-only acceptance.",
        "operation": "Synchronous native V1 image, actual spreadsheet/solid edits, native recompute and OCC checks, edited V2 image and document",
        "source_artifacts": str(artifacts),
        "source_manifest_sha256": hashlib.sha256(
            (artifacts / "manifest.json").read_bytes()
        ).hexdigest(),
        "replay_source_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "acceptance_event_id": plan["acceptance"]["event_id"],
        "checks": checks,
        "projection": {"world_center_m": [-14, 0, 82], "height_m": 73, "tilt_degrees": 12},
    }
    (output / "replay-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    record("complete")
    App.Console.PrintMessage(
        f"Staged local Codex native CAD edit and capture complete: {output}\n"
    )

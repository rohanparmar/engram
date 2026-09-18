"""Editable concept factory CAD. Local authored geometry; no canonical authority."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, "/Applications/FreeCAD.app/Contents/Resources/lib")
import FreeCAD as App
import Part

ROOT = Path(__file__).resolve().parents[4]
PARAMETERS = ROOT / "demo/swarm/concept-factory/parameters.json"


def _write(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True, allow_nan=False) + "\n")


def _digest(value):
    return hashlib.sha256(
        json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
    ).hexdigest()


def _read_json(path):
    def invalid(value):
        raise ValueError(f"Nonfinite JSON value: {value}")

    return json.loads(Path(path).read_text(), parse_constant=invalid)


def _feedback(feedback_path, observation_path, world_path, plan):
    if observation_path is None or world_path is None:
        raise ValueError("Feedback requires exact observation and source-world files")
    feedback = _read_json(feedback_path)
    observation = _read_json(observation_path)
    world = _read_json(world_path)
    for field, expected in {
        "schema": "engram.synthetic-feedback.v1",
        "type": "observed-obstacle",
        "source": "synthetic-geometry-raycast",
        "frame": "factory-world",
        "units": "metres",
        "worldAxes": "x-right,y-up,z-front",
        "objectId": "footing-existing-01",
        "corridorRevisionId": "factory-v1",
        "coverage": "visible-first-surfaces-only",
    }.items():
        if feedback.get(field) != expected:
            raise ValueError(f"Feedback {field} does not match the CAD revision")
    for field, path in [("sourceWorldSha256", world_path), ("observationSha256", observation_path)]:
        if feedback.get(field) != hashlib.sha256(Path(path).read_bytes()).hexdigest():
            raise ValueError(f"Feedback {field} does not bind the exact source bytes")
    if world != plan:
        raise ValueError("Registered source world differs from the factory V1 plan")
    if not isinstance(feedback.get("event_id"), str) or not feedback["event_id"]:
        raise ValueError("Feedback event identity is missing")
    if observation.get("schema") != "engram.synthetic-observation.v1":
        raise ValueError("Observation schema is not supported")
    for field in ["source", "frame", "units", "timestamp"]:
        if observation.get(field) != feedback.get(field):
            raise ValueError(f"Observation and feedback disagree on {field}")
    timestamp = feedback.get("timestamp")
    if (
        type(timestamp) not in (int, float)
        or not math.isfinite(timestamp)
        or not 0 <= timestamp < 53
    ):
        raise ValueError("Observation must precede concept revision acceptance at 53s")
    all_points, object_ids = observation.get("worldPoints"), observation.get("objectIds")
    if (
        not isinstance(all_points, list)
        or not isinstance(object_ids, list)
        or len(all_points) != len(object_ids)
    ):
        raise ValueError("Observation sample identities are incomplete")
    points = [
        point
        for point, object_id in zip(all_points, object_ids)
        if object_id == feedback["objectId"] and point is not None
    ]
    if len(points) < 3 or points != feedback.get("visibleSurfacePoints"):
        raise ValueError("Feedback must retain the observed first-surface points")
    center, size = plan["footing"]["center_m"], plan["footing"]["size_m"]
    lower = [c - s / 2 for c, s in zip(center, size)]
    upper = [c + s / 2 for c, s in zip(center, size)]
    for point in points:
        if (
            not isinstance(point, list)
            or len(point) != 3
            or any(type(n) not in (int, float) or not math.isfinite(n) for n in point)
        ):
            raise ValueError("Observed point is not finite XYZ")
        if (
            any(p < lo - 1e-5 or p > hi + 1e-5 for p, lo, hi in zip(point, lower, upper))
            or min(min(abs(p - lo), abs(p - hi)) for p, lo, hi in zip(point, lower, upper)) > 1e-5
        ):
            raise ValueError("Observed point does not lie on the registered footing surface")
    bounds = {
        "min": [min(p[i] for p in points) for i in range(3)],
        "max": [max(p[i] for p in points) for i in range(3)],
    }
    if feedback.get("observedBounds") != bounds:
        raise ValueError("Feedback observed bounds differ from its visible samples")
    if not feedback.get("occupiedCells") or any(
        cell.get("state") != "occupied" or feedback["objectId"] not in cell.get("objectIds", [])
        for cell in feedback["occupiedCells"]
    ):
        raise ValueError("Feedback lacks corresponding observed occupied cells")
    return feedback


def _plan(parameters, revision):
    halls = [
        {
            "id": f"hall-{index + 1:02}",
            "center_m": [x, parameters["hall_size_m"][1] / 2, z],
            "size_m": parameters["hall_size_m"],
        }
        for index, (z, x) in enumerate(
            (z, x) for z in parameters["hall_centers_z_m"] for x in parameters["hall_centers_x_m"]
        )
    ]
    grid = parameters["solar_grid"]
    solar = [
        {
            "id": f"solar-{row + 1:02}-{column + 1:02}",
            "center_m": [
                grid["first_center_m"][0] + column * grid["spacing_xz_m"][0],
                grid["first_center_m"][1],
                grid["first_center_m"][2] + row * grid["spacing_xz_m"][1],
            ],
            "size_m": grid["table_size_m"],
        }
        for row in range(grid["rows"])
        for column in range(grid["columns"])
    ]
    return {
        "schema": "engram.concept-factory.plan.v1",
        "revision": revision,
        "revision_id": f"factory-{revision.lower()}",
        "frame": parameters["frame"],
        "units": parameters["units"],
        "axes": parameters["axes"],
        "disclosure": parameters["disclosure"],
        "halls": halls,
        "solar": solar,
        "footing": parameters["footing"],
        "inspection": parameters["inspection"],
        "staging": parameters["staging"],
        "ground": parameters["ground"],
        "corridor": {
            "id": "cable-service-corridor",
            "width_m": parameters["corridor_width_m"],
            "height_m": parameters["corridor_height_m"],
            "path_xz_m": parameters[f"{revision.lower()}_path_xz_m"],
        },
        "junction": {
            "id": "corridor-junction",
            "position_xz_m": parameters[f"junction_{revision.lower()}_xz_m"],
            "size_m": parameters["junction_size_m"],
        },
        "service_yard": parameters["service_yard"],
        "material_staging": parameters["material_staging"],
        "cad_from_world": {
            "units": "millimetres",
            "mapping": "(X,Y,Z)=(worldX,-worldZ,worldY)*1000",
        },
    }


def _document(plan):
    doc = App.newDocument(f"Factory{plan['revision']}")
    sheet = doc.addObject("Spreadsheet::Sheet", "Parameters")
    sheet.Label = "Editable design parameters (mm)"
    row = 0

    def parameter(alias, metres):
        nonlocal row
        row += 1
        sheet.set(f"A{row}", alias)
        sheet.set(f"B{row}", f"={metres * 1000:.8f} mm")
        sheet.setAlias(f"B{row}", alias)
        return f"Parameters.{alias}"

    def box(group, item):
        name = item["id"].replace("-", "_")
        obj = doc.addObject("Part::Box", name)
        obj.Label = item["id"]
        group.addObject(obj)
        x, y, z = [
            parameter(f"{name}_{axis}", value)
            for axis, value in zip(("x", "y", "z"), item["center_m"])
        ]
        width, height, depth = [
            parameter(f"{name}_{axis}", value)
            for axis, value in zip(("width", "height", "depth"), item["size_m"])
        ]
        for field, expression in {
            "Length": width,
            "Width": depth,
            "Height": height,
            "Placement.Base.x": f"{x} - {width}/2",
            "Placement.Base.y": f"-{z} - {depth}/2",
            "Placement.Base.z": f"{y} - {height}/2",
        }.items():
            obj.setExpression(field, expression)
        return obj

    halls = doc.addObject("App::DocumentObjectGroup", "Halls")
    solar = doc.addObject("App::DocumentObjectGroup", "SolarField")
    existing = doc.addObject("App::DocumentObjectGroup", "ExistingWorld")
    for item in plan["halls"]:
        box(halls, item)
    for item in plan["solar"]:
        box(solar, item)
    obstacles = [box(existing, plan[key]) for key in ("footing", "staging")]
    box(existing, plan["ground"])
    fixtures = doc.addObject("App::DocumentObjectGroup", "InspectionFixtures")
    box(fixtures, plan["inspection"])
    corridor = doc.addObject("App::DocumentObjectGroup", "Corridor")
    width = parameter("corridor_width", plan["corridor"]["width_m"])
    height = parameter("corridor_height", plan["corridor"]["height_m"])
    points = [
        (parameter(f"corridor_p{i}_x", x), parameter(f"corridor_p{i}_z", z))
        for i, (x, z) in enumerate(plan["corridor"]["path_xz_m"])
    ]
    for index, ((x1, z1), (x2, z2)) in enumerate(zip(points, points[1:])):
        obj = doc.addObject("Part::Box", f"CorridorSegment{index + 1}")
        corridor.addObject(obj)
        for field, expression in {
            "Length": f"abs({x2}-{x1})+{width}",
            "Width": f"abs({z2}-{z1})+{width}",
            "Height": height,
            "Placement.Base.x": f"({x1}+{x2})/2-(abs({x2}-{x1})+{width})/2",
            "Placement.Base.y": f"-({z1}+{z2})/2-(abs({z2}-{z1})+{width})/2",
        }.items():
            obj.setExpression(field, expression)
    x, z = plan["junction"]["position_xz_m"]
    box(
        corridor,
        {
            "id": plan["junction"]["id"],
            "center_m": [x, plan["junction"]["size_m"][1] / 2, z],
            "size_m": plan["junction"]["size_m"],
        },
    )
    doc.recompute()
    return doc, obstacles, corridor


def _export(plan, output, required_clearance):
    doc, obstacles, corridor = _document(plan)
    try:
        road = corridor.Group[0].Shape
        for segment in corridor.Group[1:]:
            road = road.fuse(segment.Shape)
        obstacle_checks = {}
        for obstacle in obstacles:
            overlap = road.common(obstacle.Shape).Volume / 1e9
            clearance = road.distToShape(obstacle.Shape)[0] / 1000
            obstacle_checks[obstacle.Label] = {
                "minimum_clearance_m": clearance,
                "overlap_m3": overlap,
                "passes": overlap <= 1e-9 and clearance >= required_clearance,
            }
        overlap = sum(item["overlap_m3"] for item in obstacle_checks.values())
        clearance = min(item["minimum_clearance_m"] for item in obstacle_checks.values())
        check = {
            "kernel": "FreeCAD/OCC",
            "freecad_version": App.Version()[:3],
            "occ_version": getattr(Part, "OCC_VERSION", "UNKNOWN"),
            "frame": plan["frame"],
            "revision_id": plan["revision_id"],
            "obstacles": obstacle_checks,
            "minimum_clearance_m": clearance,
            "overlap_m3": overlap,
            "required_clearance_m": required_clearance,
            "passes": all(item["passes"] for item in obstacle_checks.values()),
            "scope": "Static corridor and junction solids versus registered authored footing and staging occluder; not all-site, trajectory or physical acceptance.",
        }
        target = doc.getObject(plan["inspection"]["id"].replace("-", "_")).Shape.BoundBox
        measured_center = [target.Center.x / 1000, target.Center.z / 1000, -target.Center.y / 1000]
        measured_size = [target.XLength / 1000, target.ZLength / 1000, target.YLength / 1000]
        check["inspection_target"] = {
            "id": plan["inspection"]["id"],
            "center_m": measured_center,
            "size_m": measured_size,
            "passes": all(
                math.isclose(a, b, abs_tol=1e-9)
                for a, b in zip(
                    measured_center + measured_size,
                    plan["inspection"]["center_m"] + plan["inspection"]["size_m"],
                )
            ),
            "scope": "Registered final CAD target dimensions and position only; renderer initial offset is not a CAD revision.",
        }
        check["passes"] = check["passes"] and check["inspection_target"]["passes"]
        metadata = doc.addObject("App::FeaturePython", "GeometryCheck")
        metadata.Label = "Export-time check (rerun after design edits)"
        metadata.addProperty("App::PropertyString", "RevisionId").RevisionId = plan["revision_id"]
        metadata.addProperty(
            "App::PropertyString", "SourceClass"
        ).SourceClass = "AUTHORED_CONCEPT_ONLY"
        metadata.addProperty("App::PropertyString", "FeedbackEventId").FeedbackEventId = plan.get(
            "feedback_event_id", "NONE"
        )
        metadata.addProperty("App::PropertyDistance", "MinimumClearance").MinimumClearance = (
            clearance * 1000
        )
        metadata.addProperty("App::PropertyVolume", "OverlapVolume").OverlapVolume = overlap * 1e9
        metadata.addProperty("App::PropertyBool", "GeometricallyClear").GeometricallyClear = check[
            "passes"
        ]
        doc.recompute()
        stem = f"factory-{plan['revision'].lower()}"
        doc.saveAs(str(output / f"{stem}.FCStd"))
        Part.export(
            [obj for obj in doc.Objects if hasattr(obj, "Shape")], str(output / f"{stem}.step")
        )
        _write(output / f"plan-{plan['revision'].lower()}.json", plan)
        _write(output / f"check-{plan['revision'].lower()}.json", check)
        return check
    finally:
        App.closeDocument(doc.Name)


def build_factory(output, feedback_path=None, observation_path=None, world_path=None):
    """Export a fresh editable V1; V2 requires bound observation feedback and checks."""
    parameters = _read_json(PARAMETERS)
    plan = _plan(parameters, "V1")
    feedback = (
        _feedback(feedback_path, observation_path, world_path, plan)
        if feedback_path is not None
        else None
    )
    if feedback is None and (observation_path is not None or world_path is not None):
        raise ValueError("Observation/source inputs require a structured feedback event")
    output = Path(output)
    output.mkdir(parents=True, exist_ok=False)
    check = _export(plan, output, parameters["required_clearance_m"])
    result = {
        "status": "AWAITING_OBSERVATION_FEEDBACK",
        "v1_check": check,
        "parameters_sha256": hashlib.sha256(PARAMETERS.read_bytes()).hexdigest(),
        "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    }
    if feedback is not None:
        revised = _plan(parameters, "V2")
        revised["feedback_event_id"] = feedback["event_id"]
        revised_check = _export(revised, output, parameters["required_clearance_m"])
        if check["passes"] or check["overlap_m3"] <= 0 or not revised_check["passes"]:
            raise ValueError("Revision does not resolve a computed V1 interference")
        unchanged = [
            "halls",
            "solar",
            "inspection",
            "footing",
            "staging",
            "ground",
            "service_yard",
            "material_staging",
        ]
        if any(plan[key] != revised[key] for key in unchanged):
            raise ValueError("Revision changes unrelated existing or planned geometry")
        acceptance = {
            "schema": "engram.concept-revision-accepted.v1",
            "event_id": f"concept-revision-accepted-{_digest(revised)[:24]}",
            "authority": "authored-concept-only",
            "accepted_at_s": 53,
            "feedback_event_id": feedback["event_id"],
            "observation_sha256": feedback["observationSha256"],
            "source_world_sha256": feedback["sourceWorldSha256"],
            "revision_id": "factory-v2",
            "supersedes_revision_id": "factory-v1",
            "changed_object_ids": ["cable-service-corridor", "corridor-junction"],
            "geometry_check": revised_check,
        }
        revised["acceptance"] = acceptance
        _write(output / "plan-v2.json", revised)
        _write(output / "revision-accepted.json", acceptance)
        for source, name in [
            (feedback_path, "feedback.json"),
            (observation_path, "observation.json"),
            (world_path, "source-world.json"),
        ]:
            (output / name).write_bytes(Path(source).read_bytes())
        result.update(
            {
                "status": "CONCEPT_REVISION_ACCEPTED",
                "v2_check": revised_check,
                "acceptance": acceptance,
                "unchanged_geometry_sha256": _digest({key: plan[key] for key in unchanged}),
                "observed_bounds": feedback["observedBounds"],
                "registered_footing": plan["footing"],
            }
        )
    _write(output / "checks.json", result)
    (output / "parameters.json").write_bytes(PARAMETERS.read_bytes())
    _write(
        output / "manifest.json",
        {
            path.name: {
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                "bytes": path.stat().st_size,
            }
            for path in sorted(output.iterdir())
        },
    )
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--feedback", type=Path)
    parser.add_argument("--observation", type=Path)
    parser.add_argument("--source-world", type=Path)
    args = parser.parse_args()
    print(
        json.dumps(
            build_factory(args.output, args.feedback, args.observation, args.source_world), indent=2
        )
    )


if __name__ == "__main__":
    main()

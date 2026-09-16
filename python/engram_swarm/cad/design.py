"""Original, frozen construction design backed by actual CadQuery/OCCT solids.

Kernel geometry uses mm; every caller-facing coordinate/inertia uses SI. This
module checks design feasibility; it cannot authorize or verify a physical effect.
"""

from collections import Counter
from dataclasses import asdict
from graphlib import CycleError, TopologicalSorter
import hashlib
from importlib.metadata import version
from itertools import combinations
import json
import math
from pathlib import Path
import re

import cadquery as cq
from cadquery.occ_impl.exporters.assembly import exportAssembly, exportGLTF
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.gp import gp_Quaternion, gp_Trsf, gp_Vec

from .types import (
    Assembly,
    CadError,
    CadReference,
    Connector,
    FrozenGoal,
    Inspection,
    Mate,
    Artifact,
    ClearanceCheck,
    ManipulationCheck,
    MateCheck,
    PackageExport,
    PairClearance,
    Part,
    PlacedPart,
    PlanCheck,
    PlanProposal,
    PlanTask,
    Pose,
    RenderedView,
    Requirement,
    Tolerances,
    WorkerCapability,
)


_ROOT = Path(__file__).resolve().parents[3]
_RECIPE = _ROOT / "demo/swarm/cad/design-v1/recipe.json"
_NAME = re.compile(r"[a-z][a-z0-9._-]{0,63}\Z")


def _check_name(name):
    if not isinstance(name, str) or not _NAME.fullmatch(name):
        raise CadError("INVALID_ARGUMENT", "INVALID_LOCAL_NAME")


def _check_pose(pose):
    if (
        not isinstance(pose, Pose)
        or not isinstance(pose.xyz_m, tuple)
        or len(pose.xyz_m) != 3
        or not isinstance(pose.quaternion_xyzw, tuple)
        or len(pose.quaternion_xyzw) != 4
    ):
        raise CadError("INVALID_ARGUMENT", "INVALID_POSE")
    values = (*pose.xyz_m, *pose.quaternion_xyzw)
    if not all(type(v) in (int, float) and math.isfinite(v) for v in values):
        raise CadError("INVALID_ARGUMENT", "NONFINITE_POSE")
    if (
        any(abs(v) > 50 for v in pose.xyz_m)
        or abs(sum(v * v for v in pose.quaternion_xyzw) - 1) > 1e-6
    ):
        raise CadError("INVALID_ARGUMENT", "POSE_OUTSIDE_BOUND_OR_NONUNIT_QUATERNION")


def _location(pose, scale=1000):
    _check_pose(pose)
    transform = gp_Trsf()
    transform.SetRotation(gp_Quaternion(*pose.quaternion_xyzw))
    transform.SetTranslationPart(gp_Vec(*(v * scale for v in pose.xyz_m)))
    return cq.Location(transform)


def _world_connector(part_pose, connector_pose):
    combined = _location(part_pose, 1) * _location(connector_pose, 1)
    transform = combined.wrapped.Transformation()
    xyz = transform.TranslationPart()
    q = transform.GetRotation()
    return Pose((xyz.X(), xyz.Y(), xyz.Z()), (q.X(), q.Y(), q.Z(), q.W()))


def _canonical(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def _digest(value) -> str:
    return hashlib.sha256(_canonical(value)).hexdigest()


def _invalid_constant(_value):
    raise CadError("INVALID_DESIGN", "NONFINITE_RECIPE")


def _box(dimensions, bottom=0):
    x, y, z = dimensions
    return cq.Workplane("XY").box(x, y, z).translate((0, 0, bottom + z / 2))


def _rim(spec):
    x, y, z = spec["plate_mm"]
    height, width = spec["rim_height_mm"], spec["rim_width_mm"]
    rim = _box((x, y, height), z).cut(_box((x - 2 * width, y - 2 * width, height), z))
    return _box((x, y, z)).union(rim)


def _closed_tube(spec):
    x, y, z = spec["box_mm"]
    wall = spec["wall_mm"]
    return _box((x, y, z)).cut(_box((x - 2 * wall, y - 2 * wall, z - 2 * wall), wall))


def _templates(recipe):
    specs = recipe["templates"]
    spec = specs["solar-base"]
    shape = _box(spec["plate_mm"]).union(_box(spec["boss_mm"], spec["plate_mm"][2]))
    for x, y in spec["hole_centres_mm"]:
        hole = (
            cq.Workplane("XY")
            .center(x, y)
            .circle(spec["hole_diameter_mm"] / 2)
            .extrude(spec["plate_mm"][2])
        )
        shape = shape.cut(hole)
    result = {"solar-base": shape.val()}
    spec = specs["solar-mast"]
    x, y, z = spec["tube_mm"]
    wall = spec["wall_mm"]
    tube = _box((x, y, z)).cut(_box((x - 2 * wall, y - 2 * wall, z)))
    plate = spec["end_plate_mm"]
    result["solar-mast"] = tube.union(_box(plate)).union(_box(plate, z - plate[2])).val()
    result["solar-rail"] = _closed_tube(specs["solar-rail"]).val()
    result["solar-panel"] = _rim(specs["solar-panel"]).val()
    spec = specs["rack-base"]
    result["rack-base"] = (
        _box(spec["plate_mm"]).cut(_box((*spec["opening_mm"], spec["plate_mm"][2]))).val()
    )
    spec = specs["rack-side"]
    x, y, z = spec["frame_mm"]
    border = spec["border_mm"]
    result["rack-side"] = (
        _box((x, y, z)).cut(_box((x, y - 2 * border, z - 2 * border), border)).val()
    )
    result["rack-top-rail"] = _closed_tube(specs["rack-top-rail"]).val()
    result["rack-tray"] = _rim(specs["rack-tray"]).val()
    return result


def _grasp_frames(template, spec):
    side = (math.sqrt(0.5), 0.0, 0.0, math.sqrt(0.5))
    if template == "solar-panel":
        x, _, z = spec["plate_mm"]
        return (Pose((-x * 0.375 / 1000, 0, z / 1000)), Pose((x * 0.375 / 1000, 0, z / 1000)))
    if template == "solar-base":
        return (Pose((0, 0, (spec["plate_mm"][2] + spec["boss_mm"][2]) / 1000)),)
    if template == "solar-mast":
        _, y, z = spec["tube_mm"]
        return (Pose((0, -y / 2000, z / 2000), side),)
    if template in ("solar-rail", "rack-top-rail"):
        _, y, z = spec["box_mm"]
        return (Pose((0, -y / 2000, z / 2000), side),)
    if template == "rack-side":
        _, y, z = spec["frame_mm"]
        return (Pose((0, -y / 2000, z / 2000), side),)
    if template == "rack-base":
        y = (spec["plate_mm"][1] + spec["opening_mm"][1]) / 4
        return (Pose((0, -y / 1000, spec["plate_mm"][2] / 1000)),)
    return (Pose((0, 0, spec["plate_mm"][2] / 1000)),)


def _capability_map(capabilities):
    if not isinstance(capabilities, tuple) or not 1 <= len(capabilities) <= 7:
        raise CadError("INVALID_ARGUMENT", "INVALID_CAPABILITY_BOUND")
    result = {}
    for cap in capabilities:
        if (
            not isinstance(cap, WorkerCapability)
            or not isinstance(cap.worker_name, str)
            or re.fullmatch(r"[A-Z][A-Z0-9]{0,15}", cap.worker_name) is None
            or cap.worker_name in result
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_WORKER_BINDING")
        if (
            not isinstance(cap.manifest_sha256, str)
            or re.fullmatch(r"[0-9a-f]{64}", cap.manifest_sha256) is None
        ):
            raise CadError("INVALID_ARGUMENT", "MANIFEST_DIGEST_REQUIRED")
        if (
            not isinstance(cap.tool_names, tuple)
            or not 1 <= len(cap.tool_names) <= 4
            or any(
                tool not in ("assembly", "inspection", "pallet_transport", "service")
                for tool in cap.tool_names
            )
            or type(cap.cooperative_lift) is not bool
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_TOOL_BINDING")
        if (
            not all(
                type(v) in (int, float) and math.isfinite(v)
                for v in (cap.manipulation_payload_kg, cap.reach_m)
            )
            or not 0 <= cap.manipulation_payload_kg <= 30
            or not 0 < cap.reach_m <= 3
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_CAPABILITY_LIMIT")
        _check_pose(cap.workspace_pose)
        result[cap.worker_name] = cap
    return result


class Design:
    """One immutable candidate design; bind its hash in the trusted run owner.

    Loading/building CAD is an offline/trusted operation. A deployed model tool
    only receives inspection and validation methods on an already loaded Design.
    Assembly poses are local. Overview poses are for the exported drawing only;
    the runtime must separately freeze worksite anchors in its run configuration.
    """

    @classmethod
    def load_default(cls, *, accepted_goal_sha256: str | None = None) -> "Design":
        return cls(_RECIPE.read_bytes(), accepted_goal_sha256)

    def __init__(self, recipe_bytes: bytes, accepted_goal_sha256: str | None):
        if not isinstance(recipe_bytes, bytes) or len(recipe_bytes) > 16384:
            raise CadError("INVALID_DESIGN", "INVALID_RECIPE_BOUND")
        try:
            self._recipe = json.loads(recipe_bytes, parse_constant=_invalid_constant)
        except (ValueError, TypeError, RecursionError) as error:
            raise CadError("INVALID_DESIGN", "INVALID_RECIPE_JSON") from error
        self._recipe_bytes = recipe_bytes
        self.recipe_sha256 = hashlib.sha256(recipe_bytes).hexdigest()
        self.toolchain = {name: version(name) for name in ("cadquery", "cadquery-ocp")}
        self.source_sha256 = {
            name: hashlib.sha256(Path(__file__).with_name(name).read_bytes()).hexdigest()
            for name in ("__init__.py", "design.py", "types.py")
        }
        if self.toolchain != {"cadquery": "2.8.0", "cadquery-ocp": "7.9.3.1.1"}:
            raise CadError("UNSUPPORTED_PROFILE", "UNQUALIFIED_CAD_TOOLCHAIN")
        recipe = self._recipe
        if (
            recipe["recipe_version"],
            recipe["solar_count"],
            recipe["rack_count"],
            recipe["model_units"],
        ) != (1, 4, 2, "mm"):
            raise CadError("INVALID_DESIGN", "SOURCE_INVENTORY_OR_UNITS_MISMATCH")
        density = recipe["aluminium_density_kg_m3"]
        if (
            type(density) not in (int, float)
            or not math.isfinite(density)
            or not 0 < density <= 5000
        ):
            raise CadError("INVALID_DESIGN", "INVALID_MATERIAL_DENSITY")
        if recipe["templates"]["solar-panel"]["mass_kg"] != 16:
            raise CadError("INVALID_DESIGN", "SOURCE_PANEL_MASS_MISMATCH")
        self._shapes = _templates(recipe)
        self.tolerances = Tolerances(**recipe["tolerances"])
        if self.tolerances != Tolerances(
            0.02, math.radians(3), 0.02, 2.0, 0.005, 0.00001, 0.000000001
        ):
            raise CadError("INVALID_DESIGN", "UNQUALIFIED_TOLERANCE_REVISION")
        self._parts = {}
        self._mates = {}
        self._assemblies = {}
        self._build_instances()
        design_data = {
            "schema_version": 1,
            "recipe_sha256": self.recipe_sha256,
            "toolchain": self.toolchain,
            "source_sha256": self.source_sha256,
            "parts": [asdict(p) for p in self._parts.values()],
            "mates": [asdict(m) for m in self._mates.values()],
            "assemblies": [asdict(a) for a in self._assemblies.values()],
            "tolerances": asdict(self.tolerances),
            "frame": "m-kg-s; right-handed Z-up; quaternion xyzw; assembly-local",
        }
        self.design_sha256 = _digest(design_data)
        requirements = []
        for part_name in self._parts:
            for kind in ("part-present", "part-pose"):
                requirements.append(Requirement(f"{kind}:{part_name}", kind, part_name))
        for mate_name in self._mates:
            requirements.append(Requirement(f"mate:{mate_name}", "mate", mate_name))
        for assembly_name in self._assemblies:
            for kind in ("assembly-stable", "assembly-inspected"):
                requirements.append(Requirement(f"{kind}:{assembly_name}", kind, assembly_name))
        self.goal = FrozenGoal(self.design_sha256, tuple(requirements))
        self.goal_sha256 = _digest(asdict(self.goal))
        if accepted_goal_sha256 is not None and accepted_goal_sha256 != self.goal_sha256:
            raise CadError("GOAL_CONFLICT", "OPERATOR_REVISION_REQUIRED")

    def _build_instances(self):
        specs = self._recipe["templates"]

        def part(assembly, suffix, template, xyz_mm, connectors):
            name = f"{assembly}.{suffix}"
            shape = self._shapes[template]
            if not shape.isValid() or len(shape.Solids()) != 1:
                raise CadError("INVALID_DESIGN", "INVALID_OR_DISCONNECTED_PART")
            volume = shape.Volume() * 1e-9
            spec = specs[template]
            mass = spec.get("mass_kg", volume * self._recipe["aluminium_density_kg_m3"])
            density = mass / volume
            bounds = shape.BoundingBox()
            com = shape.Center().toTuple()
            # OCCT's geometric integral is mm^5. Density is kg/mm^3; the
            # resulting kg*mm^2 is multiplied by 1e-6 to obtain kg*m^2.
            inertia = tuple(
                tuple(value * (mass / shape.Volume()) * 1e-6 for value in row)
                for row in cq.Shape.matrixOfInertia(shape)
            )
            heavy = template == "solar-panel"
            if (
                not math.isfinite(volume)
                or volume <= 0
                or not math.isfinite(mass)
                or not 0 < mass <= (16 if heavy else 10)
                or not all(math.isfinite(v) for row in inertia for v in row)
            ):
                raise CadError("INVALID_DESIGN", "INVALID_MASS_PROPERTIES")
            grasps = _grasp_frames(template, spec)
            self._parts[name] = Part(
                name,
                assembly,
                template,
                tuple(round(v / 1000, 12) for v in (bounds.xlen, bounds.ylen, bounds.zlen)),
                volume,
                density,
                mass,
                tuple(v / 1000 for v in com),
                inertia,
                "uniform-equivalent composite, synthetic 16kg"
                if heavy
                else "uniform aluminium, synthetic 2700kg/m3",
                Pose(tuple(v / 1000 for v in xyz_mm)),
                tuple(
                    Connector(f"{name}.{label}", name, Pose(tuple(v / 1000 for v in xyz)))
                    for label, xyz in connectors
                ),
                grasps,
                2 if heavy else 1,
                tuple(spec["rgba"]),
            )

        def mate(assembly, label, support, installed, support_label, installed_label):
            name = f"{assembly}.{label}"
            self._mates[name] = Mate(
                name,
                assembly,
                f"{assembly}.{support}",
                f"{assembly}.{installed}",
                f"{assembly}.{support}.{support_label}",
                f"{assembly}.{installed}.{installed_label}",
            )

        def assembly(name, overview):
            self._assemblies[name] = Assembly(
                name,
                tuple(p.part_name for p in self._parts.values() if p.assembly_name == name),
                tuple(m.mate_name for m in self._mates.values() if m.assembly_name == name),
                Pose(overview),
            )

        base_h = specs["solar-base"]["plate_mm"][2] + specs["solar-base"]["boss_mm"][2]
        mast_h = specs["solar-mast"]["tube_mm"][2]
        rail_h = specs["solar-rail"]["box_mm"][2]
        for index in range(4):
            name = f"solar-{index + 1:02d}"
            part(name, "base", "solar-base", (0, 0, 0), (("mast-mount", (0, 0, base_h)),))
            part(
                name,
                "mast",
                "solar-mast",
                (0, 0, base_h),
                (("base-mount", (0, 0, 0)), ("rail-mount", (0, 0, mast_h))),
            )
            part(
                name,
                "rail",
                "solar-rail",
                (0, 0, base_h + mast_h),
                (("mast-mount", (0, 0, 0)), ("panel-mount", (0, 0, rail_h))),
            )
            part(
                name,
                "panel",
                "solar-panel",
                (0, 0, base_h + mast_h + rail_h),
                (("rail-mount", (0, 0, 0)),),
            )
            mate(name, "base-to-mast", "base", "mast", "mast-mount", "base-mount")
            mate(name, "mast-to-rail", "mast", "rail", "rail-mount", "mast-mount")
            mate(name, "rail-to-panel", "rail", "panel", "panel-mount", "rail-mount")
            assembly(name, (index * 1.8, -1.3, 0))

        base_x, _, base_h = specs["rack-base"]["plate_mm"]
        side_x, side_y, side_h = specs["rack-side"]["frame_mm"]
        side_offset = (base_x - side_x) / 2
        tray = specs["rack-tray"]
        tray_half_x = tray["plate_mm"][0] / 2
        tray_contact_y = (side_y - specs["rack-side"]["border_mm"]) / 2
        for index in range(2):
            name = f"rack-{index + 1:02d}"
            part(
                name,
                "base",
                "rack-base",
                (0, 0, 0),
                (
                    ("left-mount", (-side_offset, 0, base_h)),
                    ("right-mount", (side_offset, 0, base_h)),
                ),
            )
            for label, sign in (("left", -1), ("right", 1)):
                connectors = [("base-mount", (0, 0, 0)), ("top-mount", (0, 0, side_h))]
                for level in ("lower", "upper"):
                    connectors.append(
                        (
                            f"{level}-mount",
                            (-sign * side_x / 2, tray_contact_y, tray[f"{level}_bottom_mm"] + 10),
                        )
                    )
                part(
                    name, f"side-{label}", "rack-side", (sign * side_offset, 0, base_h), connectors
                )
                mate(
                    name,
                    f"base-to-{label}",
                    "base",
                    f"side-{label}",
                    f"{label}-mount",
                    "base-mount",
                )
            part(
                name,
                "top-rail",
                "rack-top-rail",
                (0, 0, base_h + side_h),
                (("left-mount", (-side_offset, 0, 0)), ("right-mount", (side_offset, 0, 0))),
            )
            for label in ("left", "right"):
                mate(
                    name,
                    f"{label}-to-top",
                    f"side-{label}",
                    "top-rail",
                    "top-mount",
                    f"{label}-mount",
                )
            for level in ("lower", "upper"):
                part(
                    name,
                    f"tray-{level}",
                    "rack-tray",
                    (0, 0, base_h + tray[f"{level}_bottom_mm"]),
                    (
                        ("left-mount", (-tray_half_x, tray_contact_y, 10)),
                        ("right-mount", (tray_half_x, tray_contact_y, 10)),
                    ),
                )
                for label in ("left", "right"):
                    mate(
                        name,
                        f"{label}-to-{level}",
                        f"side-{label}",
                        f"tray-{level}",
                        f"{level}-mount",
                        f"{label}-mount",
                    )
            assembly(name, (index * 1.8, 1.2, 0))

    def _reference(self, name: str) -> CadReference:
        return CadReference(self.design_sha256, self.goal_sha256, name)

    def inspect(self, cad_element_name: str) -> Inspection:
        """Only names in the immutable catalogue; no expressions, paths or eval."""
        _check_name(cad_element_name)
        if cad_element_name == "design":
            assemblies = tuple(self._assemblies.values())
            parts = tuple(self._parts.values())
            mates = tuple(self._mates.values())
        elif cad_element_name in self._assemblies:
            assembly = self._assemblies[cad_element_name]
            assemblies = (assembly,)
            parts = tuple(self._parts[name] for name in assembly.part_names)
            mates = tuple(self._mates[name] for name in assembly.mate_names)
        elif cad_element_name in self._parts:
            parts = (self._parts[cad_element_name],)
            assemblies = ()
            mates = tuple(
                m
                for m in self._mates.values()
                if cad_element_name in (m.support_part_name, m.installed_part_name)
            )
        elif cad_element_name in self._mates:
            mate = self._mates[cad_element_name]
            assemblies = ()
            parts = (self._parts[mate.support_part_name], self._parts[mate.installed_part_name])
            mates = (mate,)
        else:
            raise CadError("INVALID_ARGUMENT", "UNKNOWN_CAD_ELEMENT")
        names = (
            {p.part_name for p in parts}
            | {a.assembly_name for a in assemblies}
            | {m.mate_name for m in mates}
        )
        requirements = tuple(r for r in self.goal.requirements if r.cad_element_name in names)
        return Inspection(
            self._reference(cad_element_name),
            assemblies,
            parts,
            mates,
            requirements,
            self.tolerances,
        )

    def render(self, cad_element_name: str, view_name: str = "isometric") -> RenderedView:
        """Bounded 640x480 native hidden-line SVG of known geometry."""
        self.inspect(cad_element_name)
        views = {"isometric": (1, -1, 1), "top": (0, 0, 1), "front": (0, -1, 0), "side": (1, 0, 0)}
        if not isinstance(view_name, str) or view_name not in views:
            raise CadError("INVALID_ARGUMENT", "UNKNOWN_VIEW")
        svg = cq.exporters.getSVG(
            self._assembly(cad_element_name).toCompound(),
            {
                "width": 640,
                "height": 480,
                "projectionDir": views[view_name],
                "showHidden": False,
                "showAxes": False,
            },
        )
        if len(svg.encode()) > 524288:
            raise CadError("CAD_UNAVAILABLE", "RENDER_BOUND_EXCEEDED")
        return RenderedView(self._reference(cad_element_name), view_name, "image/svg+xml", svg)

    def _placed_shape(self, part_name: str, pose: Pose):
        _check_name(part_name)
        if part_name not in self._parts:
            raise CadError("INVALID_ARGUMENT", "UNKNOWN_PART")
        part = self._parts[part_name]
        return self._shapes[part.template_name].moved(_location(pose))

    @staticmethod
    def _separation(first, second):
        measured = BRepExtrema_DistShapeShape(first.wrapped, second.wrapped)
        if not measured.IsDone():
            raise CadError("CAD_UNAVAILABLE", "DISTANCE_QUERY_FAILED")
        distance = measured.Value() / 1000
        a, b = first.BoundingBox(), second.BoundingBox()
        box_overlaps = all(
            min(getattr(a, axis + "max"), getattr(b, axis + "max"))
            > max(getattr(a, axis + "min"), getattr(b, axis + "min")) + 1e-6
            for axis in "xyz"
        )
        overlap = 0.0
        if box_overlaps:
            operation = BRepAlgoAPI_Common(first.wrapped, second.wrapped)
            if not operation.IsDone():
                raise CadError("CAD_UNAVAILABLE", "INTERSECTION_QUERY_FAILED")
            intersection = cq.Shape.cast(operation.Shape())
            if not intersection.isValid():
                raise CadError("CAD_UNAVAILABLE", "INVALID_INTERSECTION_RESULT")
            overlap = intersection.Volume() * 1e-9
        if not math.isfinite(distance) or not math.isfinite(overlap):
            raise CadError("CAD_UNAVAILABLE", "NONFINITE_KERNEL_RESULT")
        return distance, overlap

    def validate_mate(self, mate_name: str, support_pose: Pose, installed_pose: Pose) -> MateCheck:
        """Static candidate geometry only; motion/contact/load/dwell need evidence.

        Poses must share one declared frame. Connector frames are virtual mating
        references that coincide at the intended join, not opposing face normals.
        """
        _check_name(mate_name)
        if mate_name not in self._mates:
            raise CadError("INVALID_ARGUMENT", "UNKNOWN_MATE")
        mate = self._mates[mate_name]
        support = self._parts[mate.support_part_name]
        installed = self._parts[mate.installed_part_name]
        first = next(
            c for c in support.connectors if c.connector_name == mate.support_connector_name
        )
        second = next(
            c for c in installed.connectors if c.connector_name == mate.installed_connector_name
        )
        a, b = (
            _world_connector(support_pose, first.pose),
            _world_connector(installed_pose, second.pose),
        )
        position_error = math.dist(a.xyz_m, b.xyz_m)
        dot = abs(sum(x * y for x, y in zip(a.quaternion_xyzw, b.quaternion_xyzw)))
        orientation_error = 2 * math.acos(min(1.0, dot))
        distance, overlap = self._separation(
            self._placed_shape(support.part_name, support_pose),
            self._placed_shape(installed.part_name, installed_pose),
        )
        contact = distance <= self.tolerances.geometric_contact_m
        feasible = (
            position_error <= self.tolerances.position_m
            and orientation_error <= self.tolerances.orientation_rad
            and contact
            and overlap <= self.tolerances.max_overlap_m3
        )
        return MateCheck(
            self._reference(mate_name),
            position_error,
            orientation_error,
            distance,
            overlap,
            contact,
            feasible,
        )

    def check_clearance(self, placements: tuple[PlacedPart, ...]) -> ClearanceCheck:
        """At most 28 distinct known solids, in one common candidate frame.

        Surface contact is permitted only for a predeclared mate pair. Passing
        this static test does not check a robot trajectory or grant occupancy.
        """
        if (
            not isinstance(placements, tuple)
            or not 1 <= len(placements) <= 28
            or not all(isinstance(p, PlacedPart) for p in placements)
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_PLACEMENT_BOUND")
        shapes = {}
        for placement in placements:
            shape = self._placed_shape(placement.part_name, placement.pose)
            if placement.part_name in shapes:
                raise CadError("INVALID_ARGUMENT", "DUPLICATE_PART")
            shapes[placement.part_name] = shape
        mated_pairs = {
            frozenset((m.support_part_name, m.installed_part_name)) for m in self._mates.values()
        }
        pairs = []
        for first, second in combinations(shapes, 2):
            distance, overlap = self._separation(shapes[first], shapes[second])
            required = (
                0.0
                if frozenset((first, second)) in mated_pairs
                else self.tolerances.non_mate_clearance_m
            )
            clear = distance + 1e-9 >= required and overlap <= self.tolerances.max_overlap_m3
            pairs.append(PairClearance(first, second, distance, overlap, required, clear))
        return ClearanceCheck(
            self._reference("design"), tuple(pairs), all(p.geometrically_clear for p in pairs)
        )

    def check_manipulation(
        self,
        part_name: str,
        part_pose: Pose,
        worker_names: tuple[str, ...],
        *,
        trusted_capabilities: tuple[WorkerCapability, ...],
    ) -> ManipulationCheck:
        """Necessary nominal load/reach checks, not a motion planner or receipt.

        The heavy panel requires distinct A1+L1 bindings, declared cooperation,
        an 8kg static share per arm and both frozen lifting frames in reach.
        Runtime still needs actual IK, load sharing, support and current grants.
        """
        self._placed_shape(part_name, part_pose)
        if (
            not isinstance(worker_names, tuple)
            or not 1 <= len(worker_names) <= 2
            or not all(
                isinstance(name, str) and re.fullmatch(r"[A-Z][A-Z0-9]{0,15}", name)
                for name in worker_names
            )
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_WORKER_NAMES")
        capabilities = _capability_map(trusted_capabilities)
        part = self._parts[part_name]
        issues = []
        if len(set(worker_names)) != len(worker_names):
            issues.append("DUPLICATE_WORKER")
        if len(worker_names) != part.minimum_manipulators:
            issues.append("MANIPULATOR_COUNT_MISMATCH")
        heavy = part.minimum_manipulators == 2
        if heavy and set(worker_names) != {"A1", "L1"}:
            issues.append("COOPERATIVE_PAIR_REQUIRED")
        per_worker = part.mass_kg / part.minimum_manipulators
        bindings = []
        for index, worker in enumerate(worker_names):
            cap = capabilities.get(worker)
            if cap is None:
                issues.append(f"UNBOUND_WORKER:{worker}")
                continue
            bindings.append(cap.manifest_sha256)
            if "assembly" not in cap.tool_names or (heavy and not cap.cooperative_lift):
                issues.append(f"CAPABILITY_MISMATCH:{worker}")
            if cap.manipulation_payload_kg + 1e-9 < per_worker:
                issues.append(f"PAYLOAD_EXCEEDED:{worker}")
            if index < len(part.grasp_frames):
                target = _world_connector(part_pose, part.grasp_frames[index])
                if math.dist(target.xyz_m, cap.workspace_pose.xyz_m) > cap.reach_m:
                    issues.append(f"OUTSIDE_NOMINAL_REACH:{worker}")
        return ManipulationCheck(
            self._reference(part_name),
            worker_names,
            tuple(bindings),
            per_worker,
            not issues,
            tuple(issues),
        )

    def validate_plan(
        self,
        proposal: PlanProposal,
        *,
        trusted_capabilities: tuple[WorkerCapability, ...],
        stock_part_names: tuple[str, ...],
    ) -> PlanCheck:
        """Validate a complete proposal against the immutable goal, never commit it.

        Capability bindings and stock are trusted caller inputs. Workcell poses
        are nominal assembly-local setups, not current robot state. Reservations,
        routes, energy, dynamic IK/contact and all authority remain outside CAD.
        """
        if (
            not isinstance(proposal, PlanProposal)
            or not isinstance(proposal.tasks, tuple)
            or not 1 <= len(proposal.tasks) <= 96
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_PLAN_BOUND")
        if (
            not isinstance(proposal.goal_sha256, str)
            or re.fullmatch(r"[0-9a-f]{64}", proposal.goal_sha256) is None
        ):
            raise CadError("INVALID_ARGUMENT", "INVALID_GOAL_DIGEST")
        capabilities = _capability_map(trusted_capabilities)
        if not isinstance(stock_part_names, tuple) or len(stock_part_names) > 56:
            raise CadError("INVALID_ARGUMENT", "INVALID_STOCK_BOUND")
        for name in stock_part_names:
            _check_name(name)
        issues = []
        if proposal.goal_sha256 != self.goal_sha256:
            issues.append("GOAL_HASH_MISMATCH")
        if Counter(stock_part_names) != Counter(self._parts.keys()):
            issues.append("STOCK_MISMATCH")
        tasks, by_element, covered = {}, {}, Counter()
        required = {r.requirement_name for r in self.goal.requirements}
        for task in proposal.tasks:
            if not isinstance(task, PlanTask):
                raise CadError("INVALID_ARGUMENT", "INVALID_TASK")
            _check_name(task.task_name)
            _check_name(task.cad_element_name)
            if (
                not isinstance(task.requirement_names, tuple)
                or not 1 <= len(task.requirement_names) <= 16
                or not all(isinstance(r, str) and len(r) <= 128 for r in task.requirement_names)
            ):
                raise CadError("INVALID_ARGUMENT", "INVALID_REQUIREMENT_BOUND")
            if not isinstance(task.depends_on, tuple) or len(task.depends_on) > 28:
                raise CadError("INVALID_ARGUMENT", "INVALID_DEPENDENCY_BOUND")
            for dependency in task.depends_on:
                _check_name(dependency)
            if (
                not isinstance(task.worker_names, tuple)
                or not 1 <= len(task.worker_names) <= 2
                or not all(
                    isinstance(w, str) and re.fullmatch(r"[A-Z][A-Z0-9]{0,15}", w)
                    for w in task.worker_names
                )
            ):
                raise CadError("INVALID_ARGUMENT", "INVALID_WORKER_NAMES")
            if task.task_name in tasks or task.cad_element_name in by_element:
                issues.append(f"DUPLICATE_TASK_OR_ELEMENT:{task.task_name}")
            tasks[task.task_name] = task
            by_element[task.cad_element_name] = task.task_name
            covered.update(task.requirement_names)
            if task.cad_element_name in self._parts:
                part = self._parts[task.cad_element_name]
                expected = {f"part-present:{part.part_name}", f"part-pose:{part.part_name}"}
                expected.update(
                    f"mate:{m.mate_name}"
                    for m in self._mates.values()
                    if m.installed_part_name == part.part_name
                )
                manipulation = self.check_manipulation(
                    part.part_name,
                    part.assembly_pose,
                    task.worker_names,
                    trusted_capabilities=trusted_capabilities,
                )
                issues.extend(f"{task.task_name}:{issue}" for issue in manipulation.issues)
            elif task.cad_element_name in self._assemblies:
                expected = {
                    f"assembly-stable:{task.cad_element_name}",
                    f"assembly-inspected:{task.cad_element_name}",
                }
                if len(task.worker_names) != 1 or any(
                    w not in capabilities or "inspection" not in capabilities[w].tool_names
                    for w in task.worker_names
                ):
                    issues.append(f"INSPECTION_CAPABILITY_REQUIRED:{task.task_name}")
            else:
                expected = set()
                issues.append(f"UNKNOWN_CAD_ELEMENT:{task.task_name}")
            if Counter(task.requirement_names) != Counter(expected):
                issues.append(f"TASK_REQUIREMENT_MISMATCH:{task.task_name}")
            if len(set(task.depends_on)) != len(task.depends_on):
                issues.append(f"DUPLICATE_DEPENDENCY:{task.task_name}")
        if set(covered) - required:
            issues.append("UNKNOWN_REQUIREMENTS")
        if required - set(covered):
            issues.append("MISSING_REQUIREMENTS")
        if any(count != 1 for count in covered.values()):
            issues.append("DUPLICATE_REQUIREMENTS")
        unknown_dependencies = any(d not in tasks for t in tasks.values() for d in t.depends_on)
        order = ()
        if unknown_dependencies:
            issues.append("UNKNOWN_DEPENDENCY")
        else:
            try:
                order = tuple(
                    TopologicalSorter(
                        {name: task.depends_on for name, task in tasks.items()}
                    ).static_order()
                )
            except CycleError:
                issues.append("DEPENDENCY_CYCLE")
        if order:
            ancestors = {}
            for name in order:
                ancestors[name] = set(tasks[name].depends_on)
                for dependency in tasks[name].depends_on:
                    ancestors[name].update(ancestors[dependency])
            for mate in self._mates.values():
                installed = by_element.get(mate.installed_part_name)
                support = by_element.get(mate.support_part_name)
                if installed is None or support is None or support not in ancestors[installed]:
                    issues.append(f"SUPPORT_DEPENDENCY_REQUIRED:{mate.mate_name}")
            for assembly in self._assemblies.values():
                inspection = by_element.get(assembly.assembly_name)
                if inspection is None or any(
                    by_element.get(part) not in ancestors[inspection]
                    for part in assembly.part_names
                ):
                    issues.append(f"INSPECTION_DEPENDENCIES_REQUIRED:{assembly.assembly_name}")
        return PlanCheck(
            self._reference("design"),
            not issues,
            tuple(issues),
            order if not issues else (),
            tuple(sorted(required & set(covered))),
        )

    def _assembly(self, name: str, scale: float = 1.0) -> cq.Assembly:
        inspection = self.inspect(name)
        assembly = cq.Assembly(name=name)
        for part in inspection.parts:
            xyz_m = part.assembly_pose.xyz_m if name not in self._parts else (0, 0, 0)
            if name == "design":
                overview = self._assemblies[part.assembly_name].overview_pose.xyz_m
                xyz_m = tuple(a + b for a, b in zip(xyz_m, overview))
            shape = self._shapes[part.template_name]
            if scale != 1.0:
                shape = shape.scale(scale)
            assembly.add(
                shape,
                name=part.part_name,
                color=cq.Color(*part.rgba),
                loc=cq.Location(tuple(v * 1000 * scale for v in xyz_m)),
            )
        return assembly

    def export_package(self, directory: Path) -> PackageExport:
        """Offline operator export only. Creates a new directory; never a model tool.

        STEP is explicitly mm. GLB vertices and translations are explicitly m;
        the qualified exporter applies Rx(-90deg): (x,y,z) -> (x,z,-y).
        This is an overview of the intended design, not an assembled simulation.
        """
        directory.mkdir(parents=True, exist_ok=False)
        (directory / "parts").mkdir()
        (directory / "views").mkdir()
        artifacts = []

        def record(relative, name, media):
            content = (directory / relative).read_bytes()
            artifacts.append(
                Artifact(relative, name, media, hashlib.sha256(content).hexdigest(), len(content))
            )

        for part in self._parts.values():
            relative = f"parts/{part.part_name}.step"
            self._shapes[part.template_name].exportStep(
                str(directory / relative), unit="MM", outputUnit="MM"
            )
            record(relative, part.part_name, "model/step")
        if not exportAssembly(
            self._assembly("design"),
            str(directory / "construction.step"),
            unit="MM",
            outputUnit="MM",
        ):
            raise CadError("CAD_UNAVAILABLE", "STEP_EXPORT_FAILED")
        record("construction.step", "design", "model/step")
        if not exportGLTF(
            self._assembly("design", scale=0.001),
            str(directory / "construction.glb"),
            tolerance=0.0001,
            angularTolerance=0.1,
        ):
            raise CadError("CAD_UNAVAILABLE", "GLB_EXPORT_FAILED")
        record("construction.glb", "design", "model/gltf-binary")
        (directory / "recipe.json").write_bytes(self._recipe_bytes)
        record("recipe.json", "design", "application/json")
        for name in ("design", *self._assemblies):
            relative = f"views/{name}.svg"
            (directory / relative).write_text(self.render(name).svg)
            record(relative, name, "image/svg+xml")
        for filename, value in (
            (
                "bom.json",
                {
                    "reference": asdict(self._reference("design")),
                    "parts": [asdict(p) for p in self._parts.values()],
                },
            ),
            ("goal.json", {"goal_sha256": self.goal_sha256, **asdict(self.goal)}),
            (
                "connectors.json",
                {
                    "reference": asdict(self._reference("design")),
                    "mates": [asdict(m) for m in self._mates.values()],
                    "connectors": [asdict(c) for p in self._parts.values() for c in p.connectors],
                },
            ),
        ):
            (directory / filename).write_bytes(
                json.dumps(value, sort_keys=True, indent=2, allow_nan=False).encode() + b"\n"
            )
            record(filename, "design", "application/json")
        manifest = {
            "schema_version": 1,
            "reference": asdict(self._reference("design")),
            "recipe_sha256": self.recipe_sha256,
            "source_sha256": self.source_sha256,
            "toolchain": self.toolchain,
            "source_kind": "AUTHORED",
            "asset_license": "Apache-2.0",
            "parts_count": len(self._parts),
            "assemblies": [asdict(a) for a in self._assemblies.values()],
            "tolerances": asdict(self.tolerances),
            "step_units": "mm",
            "public_frame": "metres, right-handed Z-up, quaternion xyzw",
            "glb_frame": "metres, right-handed Y-up; scene(x,y,z) -> glb(x,z,-y)",
            "overview_is_physical_state": False,
            "acceptance": "Candidate design. Trusted operator must bind goal and worksite anchors.",
            "artifacts": [asdict(a) for a in artifacts],
        }
        manifest_bytes = (
            json.dumps(manifest, sort_keys=True, indent=2, allow_nan=False).encode() + b"\n"
        )
        (directory / "manifest.json").write_bytes(manifest_bytes)
        return PackageExport(
            self._reference("design"), hashlib.sha256(manifest_bytes).hexdigest(), tuple(artifacts)
        )

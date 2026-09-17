"""Trusted preparation of the frozen CAD inventory as loose, dynamic stock.

No runtime pose setter, constraint activation, command or physical-success API.
The fixed STEP package is read through the asset importer's bounded nofollow
reader. OCCT derives meshes and planar-section collision prisms from those bytes.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass
import hashlib
import json
import math
from pathlib import Path
import tempfile
from typing import TYPE_CHECKING
import xml.etree.ElementTree as ET

import numpy as np

from tools.swarm import import_assets as assets

from .profiles import PhysicsError

if TYPE_CHECKING:
    from engram_swarm.cad.types import Part, Pose, Mate


MANIFEST_SHA256 = "27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7"
DESIGN_SHA256 = "f1a8edda6aca373e8a0587aab85b6e36572a456f91a5d7bf872b5504b9d3d764"
GOAL_SHA256 = "af5f4b8acfd057ae400a10f231681ad2ec8ba89dac8a7854d49096b83bcabb55"
VISUAL_DEFLECTION_M = 0.00002
COLLISION_DEFLECTION_M = 0.0002
MAX_VERTICES = 8192
MAX_PIECES = 256
# Versioned synthetic bolted-joint abstraction. These are constraint impedance
# and rotational-residual scale, not motor-force or acceptance-limit increases.
LATCH_PROFILE = {
    "schema_version": "engram.swarm-demo/cad-latch.v2",
    "solref": (0.02, 1.0),
    "solimp": (0.9999, 0.9999, 0.001, 0.5, 2.0),
    "torquescale_m": 0.5,
}


def _require(condition, reason):
    if not condition:
        raise PhysicsError("INVALID_CONSTRUCTION", reason)


def _numbers(values):
    return " ".join(format(float(value), ".17g") for value in values)


def _canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def _read(root, path, limit):
    with assets.local_file(root, path) as stream:
        raw = stream.read(limit + 1)
    _require(len(raw) <= limit, "CAD_ASSET_LIMIT")
    return raw


def _package(path, expected):
    _require(expected == MANIFEST_SHA256, "UNQUALIFIED_CAD_PACKAGE")
    with assets.directory(Path(path)) as root:
        raw = _read(root, "manifest.json", 128 * 1024)
        _require(hashlib.sha256(raw).hexdigest() == expected, "CAD_MANIFEST_MISMATCH")
        manifest = assets.strict_json(raw)
        files = {}
        for entry in manifest["artifacts"]:
            content = _read(root, entry["relative_path"], entry["bytes"])
            _require(
                len(content) == entry["bytes"]
                and hashlib.sha256(content).hexdigest() == entry["sha256"],
                "CAD_ASSET_MISMATCH",
            )
            files[entry["relative_path"]] = content
    return files


@dataclass(frozen=True)
class Mesh:
    vertices_m: tuple[tuple[float, float, float], ...]
    triangles: tuple[tuple[int, int, int], ...]


@dataclass(frozen=True)
class StockPart:
    # The frozen CAD Part/Pose types remain the only design/pose domain model.
    part: Part
    pose: Pose
    visual: Mesh
    collision_prisms: tuple[tuple[tuple[float, float, float], ...], ...]
    collision_volume_m3: float

    @property
    def body_name(self):
        return f"part.{self.part.part_name}"


def _mesh(shape, deflection_m):
    from OCP.BRepMesh import BRepMesh_IncrementalMesh
    from OCP.BRepTools import BRepTools

    # Absolute, not CadQuery's relative deflection. The original analytic STEP
    # surface remains authoritative; mesh/collision approximations are declared.
    BRepTools.Clean_s(shape.wrapped)
    mesher = BRepMesh_IncrementalMesh(shape.wrapped, deflection_m * 1000, False, 0.3, False)
    _require(mesher.IsDone(), "CAD_MESH_FAILED")
    vertices, triangles = shape.tessellate(deflection_m * 1000, 0.3)
    points = tuple(tuple(float(v) / 1000 for v in point.toTuple()) for point in vertices)
    _require(
        4 <= len(points) <= MAX_VERTICES and 1 <= len(triangles) <= 2 * MAX_VERTICES,
        "CAD_MESH_LIMIT",
    )
    _require(all(math.isfinite(v) for point in points for v in point), "CAD_MESH_NONFINITE")
    return Mesh(points, tuple(triangles))


def _check_step(shape, part):
    import cadquery as cq

    bounds = shape.BoundingBox()
    _require(shape.isValid() and len(shape.Solids()) == 1, "CAD_SOLID_INVALID")
    volume = shape.Volume() * 1e-9
    inertia = np.array(cq.Shape.matrixOfInertia(shape)) * part.density_kg_m3 * 1e-15
    _require(
        np.allclose(
            (bounds.xlen / 1000, bounds.ylen / 1000, bounds.zlen / 1000),
            part.dimensions_m,
            rtol=0,
            atol=1e-8,
        )
        and math.isclose(volume, part.volume_m3, rel_tol=0, abs_tol=1e-10)
        and np.allclose(
            np.array(shape.Center().toTuple()) / 1000, part.center_of_mass_m, rtol=0, atol=1e-9
        )
        and np.allclose(inertia, part.inertia_kg_m2, rtol=0, atol=1e-8),
        "STEP_BOM_MISMATCH",
    )
    return bounds, volume


def _cook(shape, part):
    """The eight frozen solids are piecewise Z-extrusions, including their holes."""
    import cadquery as cq

    bounds, volume = _check_step(shape, part)
    visual = _mesh(shape, VISUAL_DEFLECTION_M)
    levels = sorted({round(vertex.Center().z, 8) for vertex in shape.Vertices()})
    _require(2 <= len(levels) <= 8, "CAD_SECTION_LIMIT")
    pieces, cooked_volume = [], 0.0
    for lower, upper in zip(levels, levels[1:]):
        slab = cq.Solid.makeBox(
            bounds.xlen + 2,
            bounds.ylen + 2,
            upper - lower,
            (bounds.xmin - 1, bounds.ymin - 1, lower),
        )
        section = shape.intersect(slab)
        _require(section.isValid(), "CAD_SECTION_FAILED")
        for face in section.Faces():
            face_bounds = face.BoundingBox()
            if abs(face_bounds.zmin - lower) > 1e-6 or face_bounds.zlen > 1e-6:
                continue
            _require(face.geomType() == "PLANE", "CAD_NONPRISMATIC_SECTION")
            surface = _mesh(face, COLLISION_DEFLECTION_M)
            for indices in surface.triangles:
                triangle = np.array([surface.vertices_m[index] for index in indices])
                area = (
                    abs(float(np.cross(triangle[1] - triangle[0], triangle[2] - triangle[0])[2]))
                    / 2
                )
                _require(area > 1e-12, "CAD_DEGENERATE_COLLISION")
                prism = tuple(
                    (float(point[0]), float(point[1]), z / 1000)
                    for z in (lower, upper)
                    for point in triangle
                )
                pieces.append(prism)
                cooked_volume += area * (upper - lower) / 1000
    _require(1 <= len(pieces) <= MAX_PIECES, "CAD_COLLISION_LIMIT")
    # Prisms preserve every aperture. Circular holes are polygonal; this bound
    # refuses a whole-solid convex hull or another unsupported section recipe.
    _require(abs(cooked_volume - volume) <= 2e-7, "CAD_COLLISION_VOLUME_MISMATCH")
    return visual, tuple(pieces), cooked_volume


def _placements(raw, expected, parts):
    from engram_swarm.cad.types import Pose

    _require(isinstance(raw, bytes) and len(raw) <= 16384, "STOCK_LIMIT")
    _require(hashlib.sha256(raw).hexdigest() == expected, "STOCK_DIGEST_MISMATCH")
    data = assets.strict_json(raw)
    _require(
        isinstance(data, dict)
        and set(data)
        == {
            "schema_version",
            "source_profile_sha256",
            "static_scene_sha256",
            "design_sha256",
            "goal_sha256",
            "parts",
        },
        "STOCK_FIELDS",
    )
    _require(
        data["schema_version"] == "engram.swarm-demo/loose-construction-stock.v1"
        and data["design_sha256"] == DESIGN_SHA256
        and data["goal_sha256"] == GOAL_SHA256,
        "STOCK_DESIGN_MISMATCH",
    )
    _require(isinstance(data["parts"], list) and len(data["parts"]) == 28, "STOCK_INVENTORY")
    poses = {}
    for record in data["parts"]:
        _require(isinstance(record, dict) and set(record) == {"part_name", "pose"}, "STOCK_FIELDS")
        name, pose = record["part_name"], record["pose"]
        _require(isinstance(name, str) and name in parts and name not in poses, "STOCK_INVENTORY")
        _require(
            isinstance(pose, dict) and set(pose) == {"xyz_m", "quaternion_xyzw"}, "STOCK_FIELDS"
        )
        xyz, quaternion = pose["xyz_m"], pose["quaternion_xyzw"]
        _require(
            isinstance(xyz, list)
            and len(xyz) == 3
            and isinstance(quaternion, list)
            and len(quaternion) == 4,
            "STOCK_POSE",
        )
        _require(
            all(type(v) in (float, int) and math.isfinite(v) for v in (*xyz, *quaternion))
            and abs(sum(v * v for v in quaternion) - 1) <= 1e-9,
            "STOCK_POSE",
        )
        poses[name] = Pose(tuple(xyz), tuple(quaternion))
    return data, poses


def _stock_bounds(parts):
    import mujoco

    bounds = []
    for item in parts:
        qx, qy, qz, qw = item.pose.quaternion_xyzw
        rotation = np.zeros(9)
        mujoco.mju_quat2Mat(rotation, np.array((qw, qx, qy, qz)))
        vertices = np.array(item.visual.vertices_m) @ rotation.reshape(3, 3).T + item.pose.xyz_m
        lower, upper = vertices.min(0), vertices.max(0)
        _require(
            lower[0] >= -13
            and upper[0] <= -9
            and lower[1] >= 3
            and upper[1] <= 9
            and 0.0099 <= lower[2] <= 0.0101
            and upper[2] <= 0.15,
            "STOCK_OUTSIDE_QUALIFIED_ZONE_OR_HEIGHT",
        )
        for other_lower, other_upper in bounds:
            _require(
                any(upper[:2] + 0.025 <= other_lower[:2])
                or any(other_upper[:2] + 0.025 <= lower[:2]),
                "STOCK_OVERLAP",
            )
        bounds.append((lower, upper))


@dataclass(frozen=True)
class Construction:
    """Immutable trusted stock input. Names are CAD-local, never canonical UUIDs."""

    parts: tuple[StockPart, ...]
    sha256: str
    stock_sha256: str
    source_profile_sha256: str
    static_scene_sha256: str
    source_sha256: str
    mates: tuple[Mate, ...] = ()

    @classmethod
    def load(
        cls, export_root: Path, *, manifest_sha256: str, stock: bytes, stock_sha256: str
    ) -> "Construction":
        from engram_swarm.cad import CadError, Design
        import cadquery as cq

        try:
            files = _package(export_root, manifest_sha256)
            design = Design.load_default(accepted_goal_sha256=GOAL_SHA256)
            _require(design.design_sha256 == DESIGN_SHA256, "CAD_DESIGN_MISMATCH")
            inspection = design.inspect("design")
            catalogue = {p.part_name: p for p in inspection.parts}
            data, poses = _placements(stock, stock_sha256, catalogue)
            parts, templates = [], {}
            with tempfile.TemporaryDirectory(prefix="engram-construction-step-") as temporary:
                path = Path(temporary) / "part.step"
                for name, part in catalogue.items():
                    # Bytes were hash-checked from one nofollow descriptor. OCCT
                    # opens this private copy, never a raced caller-owned path.
                    path.write_bytes(files[f"parts/{name}.step"])
                    shape = cq.importers.importStep(str(path)).val()
                    if part.template_name not in templates:
                        templates[part.template_name] = _cook(shape, part)
                    else:
                        _check_step(shape, part)
                    visual, prisms, volume = templates[part.template_name]
                    parts.append(StockPart(part, poses[name], visual, prisms, volume))
            _stock_bounds(parts)
            source = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
            digest = hashlib.sha256(
                _canonical(
                    {
                        "manifest_sha256": manifest_sha256,
                        "stock_sha256": stock_sha256,
                        "source_sha256": source,
                        "parts": [asdict(p) for p in parts],
                        "mates": [asdict(m) for m in inspection.mates],
                        "visual_deflection_m": VISUAL_DEFLECTION_M,
                        "collision_deflection_m": COLLISION_DEFLECTION_M,
                        "friction": [0.8, 0.005, 0.0001],
                        "latch_profile": LATCH_PROFILE,
                    }
                )
            ).hexdigest()
            return cls(
                tuple(parts),
                digest,
                stock_sha256,
                data["source_profile_sha256"],
                data["static_scene_sha256"],
                source,
                inspection.mates,
            )
        except (OSError, assets.ImportFailure, CadError, KeyError, TypeError, ValueError) as error:
            if isinstance(error, PhysicsError):
                raise
            raise PhysicsError("INVALID_CONSTRUCTION", "CAD_OR_STOCK_PREPARATION_FAILED") from error

    def compose(self, root: ET.Element, profile_sha256: str, static_scene_sha256: str):
        """Trusted World constructor only; never exposed through a model tool."""
        _require(self.source_profile_sha256 == profile_sha256, "CONSTRUCTION_PROFILE_MISMATCH")
        _require(self.static_scene_sha256 == static_scene_sha256, "CONSTRUCTION_SCENE_MISMATCH")
        root.find("compiler").set("inertiafromgeom", "auto")
        asset = ET.SubElement(root, "asset")
        world = root.find("worldbody")
        created = set()
        for item in self.parts:
            part, template = item.part, item.part.template_name
            if template not in created:
                created.add(template)
                ET.SubElement(
                    asset,
                    "mesh",
                    name=f"cad.{template}.visual",
                    inertia="exact",
                    vertex=_numbers(v for point in item.visual.vertices_m for v in point),
                    face=" ".join(str(i) for tri in item.visual.triangles for i in tri),
                )
                for index, prism in enumerate(item.collision_prisms):
                    ET.SubElement(
                        asset,
                        "mesh",
                        name=f"cad.{template}.collision.{index}",
                        vertex=_numbers(v for point in prism for v in point),
                    )
            qx, qy, qz, qw = item.pose.quaternion_xyzw
            body = ET.SubElement(
                world,
                "body",
                name=item.body_name,
                pos=_numbers(item.pose.xyz_m),
                quat=_numbers((qw, qx, qy, qz)),
            )
            ET.SubElement(body, "freejoint", name=f"{item.body_name}.free", align="false")
            frames = [(f"part.{c.connector_name}", c.pose) for c in part.connectors]
            frames += [
                (f"{item.body_name}.grasp.{i}", pose) for i, pose in enumerate(part.grasp_frames)
            ]
            for name, pose in frames:
                qx, qy, qz, qw = pose.quaternion_xyzw
                ET.SubElement(
                    body,
                    "site",
                    name=name,
                    pos=_numbers(pose.xyz_m),
                    quat=_numbers((qw, qx, qy, qz)),
                    size=".001",
                    rgba="0 0 0 0",
                )
            inertia = part.inertia_kg_m2
            ET.SubElement(
                body,
                "inertial",
                pos=_numbers(part.center_of_mass_m),
                mass=str(part.mass_kg),
                fullinertia=_numbers(
                    (
                        inertia[0][0],
                        inertia[1][1],
                        inertia[2][2],
                        inertia[0][1],
                        inertia[0][2],
                        inertia[1][2],
                    )
                ),
            )
            ET.SubElement(
                body,
                "geom",
                name=f"{item.body_name}.visual",
                type="mesh",
                mesh=f"cad.{template}.visual",
                contype="0",
                conaffinity="0",
                mass="0",
                group="2",
                rgba=_numbers(part.rgba),
            )
            for index in range(len(item.collision_prisms)):
                ET.SubElement(
                    body,
                    "geom",
                    name=f"{item.body_name}.collision.{index}",
                    type="mesh",
                    mesh=f"cad.{template}.collision.{index}",
                    mass="0",
                    group="3",
                    friction="0.8 0.005 0.0001",
                    rgba="0 0 0 0",
                )

        equality = root.find("equality")
        if equality is None:
            equality = ET.SubElement(root, "equality")
        for mate in self.mates:
            ET.SubElement(
                equality,
                "weld",
                name=f"assembly.{mate.mate_name}",
                site1=f"part.{mate.support_connector_name}",
                site2=f"part.{mate.installed_connector_name}",
                active="false",
                solref=_numbers(LATCH_PROFILE["solref"]),
                solimp=_numbers(LATCH_PROFILE["solimp"]),
                torquescale=str(LATCH_PROFILE["torquescale_m"]),
            )

#!/usr/bin/env python3
"""Author original static Gaussian surfaces and matching box colliders, offline.

RAD v1 encoding follows Spark v2.1.0 rust/spark-lib/src/rad.rs. No copied
world, capture, trained reconstruction, external texture or generation service.
"""

import argparse
import base64
import hashlib
import json
import math
from pathlib import Path
import struct
import xml.etree.ElementTree as ET

STEP = 0.14
ROOT_HALF = math.sqrt(0.5)
ZONES = [
    ("assembly-a", (-4, 4, 0), (3, 2, 0.1), (0.35, 0.68, 0.73)),
    ("assembly-b", (-4, -3, 0), (3, 2, 0.1), (0.35, 0.68, 0.73)),
    ("rack-build", (2, 6, 0), (2, 2, 0.1), (0.62, 0.72, 0.80)),
    ("service", (10.5, 4, 0), (2.2, 2.3, 0.1), (0.87, 0.63, 0.27)),
    ("charge", (10.5, -5, 0), (2.2, 2.3, 0.1), (0.48, 0.73, 0.43)),
    ("stock", (-11, 6, 0), (2, 3, 0.1), (0.61, 0.66, 0.75)),
    ("transfer", (2, -6, 0), (2, 2, 0.1), (0.87, 0.63, 0.27)),
    ("quarantine", (10.5, 8.5, 0), (2.2, 1, 0.1), (0.76, 0.38, 0.35)),
]
# name, center [m], half extents [m], base RGB. Every visible solid has the same
# box in scene.xml; surface markings have no height or collision geometry.
BOXES = [
    ("floor", (0, 0, -0.15), (15, 11, 0.15), (0.29, 0.34, 0.38)),
    ("north-wall", (0, 11, 1.6), (15, 0.15, 1.6), (0.43, 0.53, 0.60)),
    ("west-wall", (-15, 0, 1.6), (0.15, 11, 1.6), (0.36, 0.46, 0.53)),
    ("east-wall", (15, 0, 1.6), (0.15, 11, 1.6), (0.40, 0.50, 0.57)),
    ("south-wall-left", (-10, -11, 1.6), (5, 0.15, 1.6), (0.39, 0.48, 0.55)),
    ("south-wall-right", (8, -11, 1.6), (7, 0.15, 1.6), (0.39, 0.48, 0.55)),
    ("service-wall-north", (7, 6.5, 1.6), (0.15, 4.5, 1.6), (0.38, 0.49, 0.55)),
    ("service-wall-south", (7, -6.5, 1.6), (0.15, 4.5, 1.6), (0.38, 0.49, 0.55)),
    ("service-lintel", (7, 0, 3.0), (0.15, 2, 0.2), (0.72, 0.58, 0.29)),
    ("authored-barrier", (2.5, -2, 0.6), (0.15, 0.7, 0.6), (0.80, 0.56, 0.24)),
]
for x in (-13, -3, 7, 13):
    BOXES.extend(
        [
            (f"north-post-{x}", (x, 10.6, 2.2), (0.18, 0.25, 2.2), (0.18, 0.25, 0.30)),
            (f"south-post-{x}", (x, -10.6, 2.2), (0.18, 0.25, 2.2), (0.18, 0.25, 0.30)),
            (f"roof-beam-{x}", (x, 0, 4.2), (0.16, 10.7, 0.20), (0.27, 0.36, 0.41)),
        ]
    )


def packed_json(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def pad(data, alignment, fill=b"\0"):
    return data + fill * (-len(data) % alignment)


def gaussian_surfaces():
    points = []
    for name, center, half, color in BOXES:
        for axis in range(3):
            for side in (-1, 1):
                if name == "floor" and (axis != 2 or side != 1):
                    continue
                u, v = [a for a in range(3) if a != axis]
                nu, nv = [math.ceil(2 * half[a] / STEP) for a in (u, v)]
                for j in range(nv + 1):
                    for i in range(nu + 1):
                        p = list(center)
                        p[axis] += side * half[axis]
                        p[u] += -half[u] + 2 * half[u] * i / nu
                        p[v] += -half[v] + 2 * half[v] * j / nv
                        tint = 0.96 + 0.035 * math.sin(p[0] * 17.3 + p[1] * 13.7 + p[2] * 21.1)
                        rgb = tuple(c * tint for c in color)
                        if name == "floor":
                            x, y, _ = p
                            # Concrete joints and original painted work-zone outlines.
                            if (
                                abs(x / 3 - round(x / 3)) < 0.012
                                or abs(y / 3 - round(y / 3)) < 0.012
                            ):
                                rgb = tuple(c * 0.72 for c in rgb)
                            for _, (zx, zy, _), (hx, hy, _), paint in ZONES:
                                dx, dy = abs(x - zx), abs(y - zy)
                                if dx <= hx and dy <= hy:
                                    rgb = tuple(
                                        0.88 * c + 0.12 * a for c, a in zip(rgb, paint, strict=True)
                                    )
                                if (
                                    dx <= hx + 0.08
                                    and dy <= hy + 0.08
                                    and (abs(dx - hx) < 0.08 or abs(dy - hy) < 0.08)
                                ):
                                    rgb = paint
                            if -1.7 < y < 1.7 and -14 < x < 14 and abs(abs(y) - 1.4) < 0.07:
                                rgb = (0.72, 0.73, 0.67)
                        elif "wall" in name:
                            if 0.3 < p[2] < 0.5:
                                rgb = (0.78, 0.62, 0.30)
                            elif abs(p[2] - 2.85) < 0.055:
                                rgb = (0.64, 0.80, 0.82)
                        orientation = [(0, ROOT_HALF, 0), (ROOT_HALF, 0, 0), (0, 0, 0)][axis]
                        points.append((p, 0.98, rgb, (0.095, 0.095, 0.012), orientation))
    return points


def rad_bytes(points):
    payload = bytearray()
    properties = []
    for index, (name, dims) in enumerate(
        (("center", 3), ("alpha", 1), ("rgb", 3), ("scales", 3), ("orientation", 3))
    ):
        values = [
            float(p[index] if dims == 1 else p[index][component])
            for component in range(dims)
            for p in points
        ]
        segment = struct.pack(f"<{len(values)}f", *values)
        properties.append(
            {"offset": len(payload), "bytes": len(segment), "property": name, "encoding": "f32"}
        )
        payload.extend(pad(segment, 8))
    chunk_meta = packed_json(
        {
            "version": 1,
            "base": 0,
            "count": len(points),
            "payloadBytes": len(payload),
            "maxSh": 0,
            "properties": properties,
        }
    )
    chunk = (
        b"RADC"
        + struct.pack("<I", len(chunk_meta))
        + pad(chunk_meta, 8)
        + struct.pack("<Q", len(payload))
        + payload
    )
    meta = packed_json(
        {
            "version": 1,
            "type": "gsplat",
            "count": len(points),
            "maxSh": 0,
            "chunkSize": len(points),
            "allChunkBytes": len(chunk),
            "chunks": [{"offset": 0, "bytes": len(chunk)}],
            "comment": "Original Engram AUTHORED parametric worksite; not a capture or trained reconstruction.",
        }
    )
    return b"RAD0" + struct.pack("<I", len(meta)) + pad(meta, 8) + chunk


def collider_bytes():
    vertices, indices = [], []
    faces = ((0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5))
    for _, center, half, _ in BOXES:
        base = len(vertices)
        vertices.extend(
            tuple(center[a] + half[a] * (1 if i & (1 << a) else -1) for a in range(3))
            for i in range(8)
        )
        for a, b, c, d in faces:
            indices.extend(base + i for i in (a, b, c, a, c, d))
    position_data = struct.pack(f"<{3 * len(vertices)}f", *(n for p in vertices for n in p))
    binary = position_data + struct.pack(f"<{len(indices)}I", *indices)
    gltf = {
        "asset": {"version": "2.0", "generator": "Engram original worksite author v1"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        # glTF world is Y-up. Mesh-local positions are canonical Z-up; this
        # explicit node rotation is inverted by the viewer's format adapter.
        "nodes": [{"mesh": 0, "rotation": [-ROOT_HALF, 0, 0, ROOT_HALF]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "buffers": [{"byteLength": len(binary)}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": len(position_data)},
            {"buffer": 0, "byteOffset": len(position_data), "byteLength": 4 * len(indices)},
        ],
        "accessors": [
            {
                "bufferView": 0,
                "componentType": 5126,
                "count": len(vertices),
                "type": "VEC3",
                "min": [min(p[a] for p in vertices) for a in range(3)],
                "max": [max(p[a] for p in vertices) for a in range(3)],
            },
            {"bufferView": 1, "componentType": 5125, "count": len(indices), "type": "SCALAR"},
        ],
    }
    header = pad(packed_json(gltf), 4, b" ")
    return (
        struct.pack("<4sIII4s", b"glTF", 2, 28 + len(header) + len(binary), len(header), b"JSON")
        + header
        + struct.pack("<I4s", len(binary), b"BIN\0")
        + binary
    )


def probes():
    nx, ny, nz = 7, 5, 3
    atlas = []
    # Analytic ambient-only SH coefficients (not a baked-lighting claim).
    # The padded atlas layout matches the pinned upstream runtime's v2 format.
    for volume in range(7):
        for _z in range(nz + 2):
            for y in range(ny):
                for x in range(nx):
                    atlas.extend(
                        [0.95 + x * 0.025, 1.06 + y * 0.018, 1.13, 0]
                        if volume == 0
                        else [0, 0, 0, 0]
                    )
    return {
        "version": 2,
        "resolution": [nx, ny, nz],
        "boundingBox": {"min": [-15, -11, 0], "max": [15, 11, 4.5]},
        "intensity": 1,
        "saturation": 1,
        "atlas": base64.b64encode(struct.pack(f"<{len(atlas)}f", *atlas)).decode(),
    }


def build(output, robot_visuals=None):
    output.mkdir(parents=True, exist_ok=True)
    model = ET.Element("mujoco", model="engram-authored-worksite-v1")
    ET.SubElement(model, "option", timestep="0.002", gravity="0 0 -9.81")
    world = ET.SubElement(model, "worldbody")
    for name, center, half, color in BOXES:
        ET.SubElement(
            world,
            "geom",
            name=name,
            type="box",
            pos=" ".join(map(str, center)),
            size=" ".join(map(str, half)),
            rgba=" ".join(map(str, (*color, 1))),
            friction="0.9 0.01 0.001",
        )
    ET.indent(model)
    rights = """Original Engram authored Gaussian worksite v1
Copyright 2026 Engram contributors. Licensed under Apache-2.0.
All world geometry, surface colors, collider boxes, zone markings, navigation
metadata and analytic ambient irradiance values were authored for this repository.
No third-party scene assets, textures, captures, trained reconstruction, World
Labs output or paid generation were used. This is an AUTHORED parametric Gaussian
representation. Probes are authored analytic ambient coefficients, not a bake.
RAD format follows Spark v2.1.0's documented source decoder; file format knowledge
does not make this world a derivative of the upstream sci-fi scene.
Navigation corridors are design metadata, not a verified planner or navmesh.
"""
    points = gaussian_surfaces()
    files = {
        "world.rad": ("SPLAT_RAD", rad_bytes(points)),
        "collider.glb": ("MESH_GLB", collider_bytes()),
        "light-probes.json": ("LIGHT_PROBES", packed_json(probes()) + b"\n"),
        "navigation.json": (
            "NAVIGATION",
            packed_json(
                {
                    "schema_version": "engram.swarm-demo/authored-navigation.v1",
                    "units": "m",
                    "up_axis": "Z",
                    "qualification": "UNQUALIFIED_DESIGN_METADATA",
                    "corridors": [
                        {
                            "id": "service-door",
                            "from_m": [5, 0, 0],
                            "to_m": [9, 0, 0],
                            "width_m": 4,
                            "height_m": 2.8,
                        }
                    ],
                    "static_box_count": len(BOXES),
                    "gaussian_count": len(points),
                }
            )
            + b"\n",
        ),
        "scene.xml": ("PHYSICS_RECIPE", ET.tostring(model) + b"\n"),
        "RIGHTS.txt": ("RIGHTS_DOCUMENT", rights.encode()),
    }
    if robot_visuals is not None:
        visual_bytes = robot_visuals.read_bytes()
        if len(visual_bytes) > 16_000_000 or visual_bytes[:4] != b"glTF":
            raise ValueError("invalid robot visual GLB")
        meta_length = struct.unpack("<I", visual_bytes[12:16])[0]
        meta = json.loads(visual_bytes[20 : 20 + meta_length])
        recipe_hash = hashlib.sha256(files["scene.xml"][1]).hexdigest()
        if meta["asset"]["extras"]["sourceStaticRecipeSha256"] != recipe_hash:
            raise ValueError("robot visual model was not composed with this static scene")
        files["robot-visuals.glb"] = ("MESH_GLB", visual_bytes)
    entries = []
    for path, (kind, data) in files.items():
        (output / path).write_bytes(data)
        entries.append(
            {
                "path": path,
                "kind": kind,
                "sha256": hashlib.sha256(data).hexdigest(),
                "size_bytes": len(data),
                "provenance": "AUTHORED",
                "license_note": "Original parametric Gaussian worksite; Apache-2.0; see RIGHTS.txt.",
                "rights": {
                    "status": "PERMITTED",
                    "holder": "Engram contributors",
                    "license_id": "Apache-2.0",
                    "redistribution_allowed": True,
                    "evidence_path": "RIGHTS.txt",
                },
            }
        )
    manifest = {
        "schema_version": "engram.swarm-demo/scene.v1",
        "asset_schema_version": "engram.swarm-demo/asset.v1",
        "scene_id": "authored-worksite-v1",
        "source_kind": "AUTHORED",
        "units": "m",
        "up_axis": "Z",
        "assets": entries,
        "physics_recipe_path": "scene.xml",
        "view_from_scene": {
            "position_m": [0, 0, 0],
            "quaternion_xyzw": [-ROOT_HALF, 0, 0, ROOT_HALF],
        },
        "work_zones": [
            {
                "id": name,
                "center": {"position_m": list(center), "quaternion_xyzw": [0, 0, 0, 1]},
                "half_extents_m": list(half),
            }
            for name, center, half, _ in ZONES
        ],
        "evidence_class": "PREPARED_SIMULATION_ASSET",
    }
    (output / "scene-package.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(
        json.dumps(
            {
                "status": "AUTHORED",
                "output": str(output),
                "gaussians": len(points),
                "scene_sha256": hashlib.sha256(packed_json(manifest) + b"\n").hexdigest(),
            }
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--robot-visuals", type=Path)
    args = parser.parse_args()
    if not args.output.is_absolute():
        parser.error("--output must be absolute")
    build(args.output, args.robot_visuals)

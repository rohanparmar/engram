#!/usr/bin/env python3
"""Offline construction scene preparation from the registered native CAD world.

Run with the locked Python/Node toolchain. No downloads or simulation stepping;
the GLB holds body-local geometry only. Poses come from native snapshots at runtime.
"""

import argparse
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

from engram_swarm.sim import World, load_profile
from engram_swarm.sim.construction import Construction, MANIFEST_SHA256
from tools.swarm.import_assets import directory, local_file, read_json


ROOT = Path(__file__).resolve().parents[3]
STOCK_SHA256 = "24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b"
SCENE_SHA256 = "5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b"
RIGHTS = """Construction visualization additions — Apache-2.0

Copyright Engram contributors. Original parametrically authored CAD design:
demo/swarm/cad/design-v1, not copied product CAD or third-party robot models.
The 28 visible part meshes are MuJoCo's compiled mesh vertices/faces from the
actual CadQuery STEP-reimported parts, preserving the native geom-local frame.
Robot primitives and the unchanged static worksite retain RIGHTS.txt.
Geometry is redistributed under this repository's Apache-2.0 license.
CadQuery 2.8.0 (Apache-2.0), cadquery-ocp 7.9.3.1.1/Open CASCADE 7.9.3
(LGPL-2.1 with exception), MuJoCo 3.13.0 (Apache-2.0), and Three.js 0.184.0
(MIT) are tools; their source is not embedded in this generated geometry.
See docs/campaigns/swarm-demo/cad-qualification.md and
docs/campaigns/swarm-demo/construction-qualification.md for cooking limits,
license provenance, and the distinction between loose parts and verified work.
"""


def packed(value):
    return (
        json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n"
    ).encode()


def build(output, node, *, full=False, navigation_v14=False, profile_sha256=None):
    if (navigation_v14 or profile_sha256) and not full:
        raise ValueError("profile selection requires the full installed tuple")
    if navigation_v14 and profile_sha256:
        raise ValueError("select exactly one explicit profile")
    original = ROOT / "demo/swarm/assets/authored-worksite-v1"
    manifest = read_json(original / "scene-package.json")
    copied = {}
    with directory(original) as source:
        for entry in manifest["assets"]:
            if entry["path"] == "robot-visuals.glb":
                continue
            with local_file(source, entry["path"]) as stream:
                raw = stream.read(entry["size_bytes"] + 1)
            if (
                len(raw) != entry["size_bytes"]
                or hashlib.sha256(raw).hexdigest() != entry["sha256"]
            ):
                raise ValueError("original authored asset mismatch")
            copied[entry["path"]] = raw
    scene = copied["scene.xml"]
    if hashlib.sha256(scene).hexdigest() != SCENE_SHA256:
        raise ValueError("unregistered static recipe")
    if full:
        from engram_swarm.sim.composition import (
            FULL_PROFILE_SHA256,
            NAVIGATION_PROFILE_SHA256,
            INSTALLED_TUPLES,
            construction_service_components,
        )

        world = World(
            "offline-full-visual-export",
            **construction_service_components(
                bytes.fromhex(
                    profile_sha256
                    or (NAVIGATION_PROFILE_SHA256 if navigation_v14 else FULL_PROFILE_SHA256)
                )
            ),
        )
        stock = world._construction
    else:
        stock_root = ROOT / "demo/swarm/physics/construction-v1"
        stock = Construction.load(
            ROOT / "demo/swarm/cad/design-v1/export",
            manifest_sha256=MANIFEST_SHA256,
            stock=(stock_root / "stock.json").read_bytes(),
            stock_sha256=STOCK_SHA256,
        )
        world = World(
            "offline-construction-visual-export",
            profile=load_profile(stock_root / "profile.json"),
            static_scene_mjcf=scene.decode(),
            static_scene_sha256=SCENE_SHA256,
            construction=stock,
        )
    names = {body.body_name for body in world.snapshot().presentation}
    metadata = {
        "schema_version": "engram.swarm-demo/mujoco-robot-visuals.v1",
        "units": "m",
        "up_axis": "Z",
        "quaternion_order": "xyzw",
        "source_profile_sha256": world.profile.sha256,
        "source_model_sha256": world.model_sha256,
        "source_static_recipe_sha256": world.static_scene_sha256,
        "source_construction_sha256": stock.sha256,
        "source_stock_sha256": stock.stock_sha256,
        "source_design_manifest_sha256": MANIFEST_SHA256,
        "source_construction_code_sha256": stock.source_sha256,
        "geometries": [asdict(g) for g in world.visual_geometry() if g.body_name in names],
        "meshes": [asdict(m) for m in world.visual_meshes()],
    }
    if (len(names), len(metadata["geometries"]), len(metadata["meshes"])) != (
        (81, 111, 28) if full else (49, 42, 28)
    ):
        raise ValueError("unregistered construction body/geometry roster")
    output.mkdir(parents=True, exist_ok=False)
    for name, raw in copied.items():
        (output / name).write_bytes(raw)
    native = output / "native-visuals.json"
    native.write_bytes(packed(metadata))
    visual = output / "robot-visuals.glb"
    subprocess.run(
        [node, str(ROOT / "ui/swarm/tools/export-robot-visuals.mjs"), str(native), str(visual)],
        check=True,
        timeout=30,
    )
    if full:
        static_names = {g.attrib.get("name") for g in ET.fromstring(scene).iter("geom")}
        fixed = {
            **metadata,
            "meshes": [],
            "geometries": [
                asdict(g)
                for g in world.visual_geometry()
                if g.body_name == "world" and g.name not in static_names
            ],
        }
        if len(fixed["geometries"]) != 9:
            raise ValueError("unregistered full static fixture roster")
        fixed_native = output / "native-fixed-visuals.json"
        fixed_native.write_bytes(packed(fixed))
        subprocess.run(
            [
                node,
                str(ROOT / "ui/swarm/tools/export-robot-visuals.mjs"),
                str(fixed_native),
                str(output / "fixed-visuals.glb"),
            ],
            check=True,
            timeout=30,
        )
    (output / "CAD-RIGHTS.txt").write_text(RIGHTS)
    visual_entry = next(e for e in manifest["assets"] if e["path"] == visual.name)
    visual_entry["license_note"] = (
        "Original native robot/CAD geometry; Apache-2.0; see CAD-RIGHTS.txt."
    )
    visual_entry["rights"]["evidence_path"] = "CAD-RIGHTS.txt"
    visual_entry["size_bytes"] = visual.stat().st_size
    visual_entry["sha256"] = hashlib.sha256(visual.read_bytes()).hexdigest()
    manifest["assets"].append(
        {
            **visual_entry,
            "path": "CAD-RIGHTS.txt",
            "kind": "RIGHTS_DOCUMENT",
            "size_bytes": len(RIGHTS.encode()),
            "sha256": hashlib.sha256(RIGHTS.encode()).hexdigest(),
        }
    )
    if full:
        fixed_raw = (output / "fixed-visuals.glb").read_bytes()
        manifest["assets"].append(
            {
                **visual_entry,
                "path": "fixed-visuals.glb",
                "size_bytes": len(fixed_raw),
                "sha256": hashlib.sha256(fixed_raw).hexdigest(),
            }
        )
    manifest["scene_id"] = (
        INSTALLED_TUPLES[profile_sha256][0].name.replace(
            "construction-full-", "construction-full-worksite-"
        )
        if profile_sha256
        else "construction-full-worksite-v14"
        if navigation_v14
        else "construction-full-worksite-v18"
        if full
        else "construction-worksite-v1"
    )
    (output / "scene-package.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(
        json.dumps(
            {
                "status": "PREPARED_SIMULATION_ASSET",
                "body_count": len(names),
                "scene_hash": hashlib.sha256(packed(manifest)).hexdigest(),
                "native_visuals_sha256": hashlib.sha256(native.read_bytes()).hexdigest(),
                **{key: value for key, value in metadata.items() if key.startswith("source_")},
            },
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new absolute output directory")
    parser.add_argument("--node", default="node", help="locked Node executable on the managed PATH")
    parser.add_argument(
        "--full", action="store_true", help="export the installed full construction/service tuple"
    )
    parser.add_argument(
        "--navigation-v14", action="store_true", help="select the explicit v14 navigation tuple"
    )
    args = parser.parse_args()
    if not args.output.is_absolute():
        parser.error("output must be absolute")
    build(args.output, args.node, full=args.full, navigation_v14=args.navigation_v14)

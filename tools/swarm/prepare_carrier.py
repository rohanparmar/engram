"""Generate an explicit original-stock carrier commissioning tuple, never dispatch."""

from pathlib import Path
from dataclasses import asdict
import hashlib
import json
import math
import shutil
import subprocess

from engram_swarm.sim.profiles import load_profile_bytes

ROOT = Path(__file__).resolve().parents[2]
DIRECTORY = ROOT / "demo/swarm/physics/construction-carrier-v2"
SCENE_DIRECTORY = ROOT / "demo/swarm/assets/construction-carrier-worksite-v2"


def export_scene(*, version=2):
    """Cook metadata from the exact registered native tuple at tick zero."""
    from engram_swarm.sim import World
    from engram_swarm.sim.composition import construction_service_components

    directory = ROOT / f"demo/swarm/physics/construction-carrier-v{version}"
    scene_directory = ROOT / f"demo/swarm/assets/construction-carrier-worksite-v{version}"
    digest = load_profile_bytes((directory / "profile.json").read_bytes()).sha256
    components = construction_service_components(bytes.fromhex(digest))
    world = World("offline-carrier-scene", **components)
    source = ROOT / "demo/swarm/assets/construction-full-worksite-v12"
    scene_directory.mkdir(exist_ok=True)
    for path in source.iterdir():
        if path.is_file():
            shutil.copyfile(path, scene_directory / path.name)
    geometries = {row.name: asdict(row) for row in world.visual_geometry()}
    meshes = {row.name: asdict(row) for row in world.visual_meshes()}
    for name, glb in (
        ("native-visuals.json", "robot-visuals.glb"),
        ("native-fixed-visuals.json", "fixed-visuals.glb"),
    ):
        prior = json.loads((source / name).read_bytes())
        # Preserve the original visibility selection, but measure every selected
        # primitive and mesh anew from this compiled model.
        prior["geometries"] = [geometries[row["name"]] for row in prior["geometries"]]
        prior["meshes"] = [meshes[row["name"]] for row in prior["meshes"]]
        prior.update(
            source_profile_sha256=world.profile.sha256,
            source_model_sha256=world.model_sha256,
            source_construction_sha256=world.construction_sha256,
            source_stock_sha256=components["construction"].stock_sha256,
            source_construction_code_sha256=components["construction"].source_sha256,
        )
        target = scene_directory / name
        target.write_text(
            json.dumps(prior, sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n"
        )
        subprocess.run(
            [
                "node",
                str(ROOT / "ui/swarm/tools/export-robot-visuals.mjs"),
                str(target),
                str(scene_directory / glb),
            ],
            check=True,
        )
    package = json.loads((source / "scene-package.json").read_bytes())
    package["scene_id"] = scene_directory.name
    for entry in package["assets"]:
        data = (scene_directory / entry["path"]).read_bytes()
        entry.update(sha256=hashlib.sha256(data).hexdigest(), size_bytes=len(data))
    raw = (json.dumps(package, indent=2) + "\n").encode()
    (scene_directory / "scene-package.json").write_bytes(raw)
    print("scene", hashlib.sha256(raw).hexdigest(), "model", world.model_sha256)


def generate(*, version=2):
    if version not in (2, 3):
        raise ValueError("unsupported carrier tuple version")
    directory = ROOT / f"demo/swarm/physics/construction-carrier-v{version}"
    original = ROOT / "demo/swarm/physics/construction-v1"
    service = ROOT / "demo/swarm/physics/construction-full-v12"
    profile = json.loads((service / "profile.json").read_bytes())
    profile["profile_id"] = f"engram.swarm.original-stock-carrier-commissioning.v{version}"
    starts = {"A1": (-9.7, 8.7, -math.pi / 2), "C2": (-6.9, 9.8, math.pi)}
    for robot in profile["robots"]:
        if robot["name"] in starts:
            x, y, yaw = starts[robot["name"]]
            robot["start_xy_m"], robot["start_yaw_rad"] = [x, y], yaw
    profile["zones"] += [
        dict(name=name, x_m=x, y_m=y, yaw_rad=yaw)
        for name, x, y, yaw in (
            ("carrier-load", -7.8, 9.8, math.pi),
            ("carrier-delivery", -7.5, 9.8, math.pi),
            ("arm-back", -9.7, 9.8, -math.pi / 2),
            ("arm-handoff", -9.7, 9.8, 0.0),
            ("arm-retrieve", -9.4, 9.8, 0.0),
        )
    ]

    def encode(value):
        return (json.dumps(value, indent=2, allow_nan=False) + "\n").encode()

    profile_raw = encode(profile)
    physics = load_profile_bytes(profile_raw)
    stock = json.loads((original / "stock.json").read_bytes())
    stock["source_profile_sha256"] = physics.sha256
    carrier = dict(
        name="C2-base-support",
        carrier_name="C2",
        part_name="solar-04.base",
        pose=dict(
            xyz_m=[0.85, 0, -0.12],
            quaternion_xyzw=[0, 0, -math.sin(math.pi / 4), math.cos(math.pi / 4)],
        ),
    )
    raw = {
        "profile.json": profile_raw,
        "stock.json": encode(stock),
        "carrier.json": encode(carrier),
    }
    floors = [
        p
        for p in json.loads((service / "routes.json").read_bytes())["parents"]
        if p.get("part_name", "").endswith(".base")
    ]
    raw["floor-targets.json"] = encode(
        [
            {"name": p["destination_name"], "part_name": p["part_name"], "pose": p["target_pose"]}
            for p in floors
        ]
    )
    raw.update(
        {
            name: (service / name).read_bytes()
            for name in ("battery.json", "energy.json", "charging.json")
        }
    )
    manifest = json.loads((service / "manifest.json").read_bytes())
    manifest["schema_version"] = f"engram.swarm.carrier-commissioning-tuple.v{version}"
    if version == 3:
        raw["pickup-trajectory.json"] = encode({"solar-04.base": 0.35})
    manifest["qualification"] = (
        "Commissioned A1/C2 starts; unchanged original28 CAD/stock; no original-start/full-goal acceptance"
    )
    manifest["files"] = {name: hashlib.sha256(data).hexdigest() for name, data in raw.items()}
    raw["manifest.json"] = encode(manifest)
    directory.mkdir(exist_ok=True)
    for name, data in raw.items():
        (directory / name).write_bytes(data)
    print(physics.sha256, hashlib.sha256(raw["manifest.json"]).hexdigest())


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--balanced", action="store_true", help="author explicit carrier-v3 trajectory"
    )
    args = parser.parse_args()
    version = 3 if args.balanced else 2
    generate(version=version)
    export_scene(version=version)

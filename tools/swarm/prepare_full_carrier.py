"""Author an explicit full-v16-derived original-start carrier tuple, never dispatch."""

import hashlib
import json
import math
from pathlib import Path

from engram_swarm.sim.profiles import load_profile_bytes

ROOT = Path(__file__).resolve().parents[2]
DIRECTORY = ROOT / "demo/swarm/physics/construction-full-carrier-v1"
SCENE_DIRECTORY = ROOT / "demo/swarm/assets/construction-full-worksite-carrier-v1"
BASE_DIRECTORY = ROOT / "demo/swarm/physics/construction-full-v16"
PROFILE_SHA256 = "b13e552f438417263024ae94c38913193bd8f5da729d803406194dbff0ed8219"
PARENT = "solar-04.base"
APPROACH_TASK = "approach-C2-carrier"


def generate():
    """Preserve original geometry, starts, requirements and every earlier tuple."""

    def read(directory, name):
        return json.loads((directory / name).read_bytes())

    def encode(value):
        return (json.dumps(value, indent=2, allow_nan=False) + "\n").encode()

    carrier = ROOT / "demo/swarm/physics/construction-carrier-v3"
    profile = read(BASE_DIRECTORY, "profile.json")
    profile["profile_id"] = "engram.swarm.construction-full-carrier.v1"
    old_names = {z["name"] for z in profile["zones"]}
    profile["zones"].extend(
        z for z in read(carrier, "profile.json")["zones"] if z["name"] not in old_names
    )
    # The x=-2 corridor crosses the installed rack-02 base. This path remains
    # between the original bases and parked C3; physical traversal is a gate.
    approach = []
    for index, (x, y, yaw) in enumerate(
        (
            (-3, 0, math.pi),
            (-3.8, 0, math.pi / 2),
            (-3.8, 2.8, math.pi / 2),
            (-3.8, 5.6, math.pi / 2),
            (-3.8, 8.4, math.pi / 2),
            (-3.8, 9.5, math.pi),
            (-5.4, 9.5, math.pi),
            (-6.9, 9.8, math.pi),
            (-7.8, 9.8, math.pi),
        )
    ):
        name = f"carrier-approach-{index:02d}"
        profile["zones"].append(dict(name=name, x_m=x, y_m=y, yaw_rad=yaw))
        approach.append(
            dict(
                stage_name=name,
                robot_name="C2",
                operation="navigate",
                zone_name=name,
                target_xy_yaw=[x, y, yaw],
                max_duration_ticks=5000,
                max_speed_m_s=0.15 if index == 8 else 0.45,
                completes_task=index == 8,
            )
        )
    # The retained direct join approaches C2's mast. A1 keeps custody and takes
    # the south/east bypass; no command moves or releases the reserved carrier.
    bypass = []
    for name, target, reverse, speed in (
        ("exit-retreat", (-9.7, 9.8, 0), True, 0.05),
        ("exit-south-turn", (-9.7, 9.8, -math.pi / 2), False, 0.05),
        ("exit-south-leg", (-9.7, 8.7, -math.pi / 2), False, 0.05),
        ("exit-south-east", (-8, 7.95, -math.pi / 2), False, 0.12),
        ("exit-east", (-5.5, 7.95, 0), False, 0.12),
        ("exit-north-turn", (-5.5, 7.95, math.pi / 2), False, 0.12),
        ("exit-north-leg", (-5.5, 9.5, math.pi / 2), False, 0.12),
        ("exit-east-turn", (-5.5, 9.5, 0), False, 0.12),
        ("exit-original-join", (-6.5, 9.5, 0), True, 0.05),
    ):
        zone = "carrier-" + name
        x, y, yaw = target
        profile["zones"].append(dict(name=zone, x_m=x, y_m=y, yaw_rad=yaw))
        bypass.append(
            dict(
                stage_name=name,
                robot_name="A1",
                operation="loaded_transport",
                zone_name=zone,
                target_xy_yaw=list(target),
                max_duration_ticks=30000,
                max_speed_m_s=speed,
                reverse=reverse,
                completes_task=False,
            )
        )
    physics = load_profile_bytes(encode(profile))
    routes = read(BASE_DIRECTORY, "routes.json")
    parent = next(p for p in routes["parents"] if p["task_name"] == PARENT)
    assert len(parent["stages"]) == 19 and parent["stages"][12]["operation"] == "loaded_transport"
    inserted = []
    for name, operation, zone, ticks, speed in (
        ("fork-place", "place", None, 15000, 0.03),
        ("fork-carry", "loaded_transport", "carrier-delivery", 20000, 0.03),
        ("arm-follow", "navigate", "arm-retrieve", 5000, 0.12),
        ("fork-retrieve", "pickup", None, 15000, 0.03),
    ):
        stage = dict(
            stage_name=name,
            robot_name="A1",
            operation=operation,
            max_duration_ticks=ticks,
            max_speed_m_s=speed,
            completes_task=False,
        )
        if zone:
            z = next(z for z in profile["zones"] if z["name"] == zone)
            stage.update(zone_name=zone, target_xy_yaw=[z["x_m"], z["y_m"], z["yaw_rad"]])
        if operation == "loaded_transport":
            stage["reverse"] = True
        inserted.append(stage)
    parent["stages"][13:13] = inserted + bypass
    routes["carrier_approach"] = approach
    routes["pickup_lateral_targets"][PARENT] = 0.35
    stock = read(BASE_DIRECTORY, "stock.json")
    stock["source_profile_sha256"] = physics.sha256
    raw = {
        name: (BASE_DIRECTORY / name).read_bytes()
        for name in ("battery.json", "energy.json", "charging.json")
    }
    raw.update(
        {
            "profile.json": encode(profile),
            "stock.json": encode(stock),
            "routes.json": encode(routes),
            "carrier.json": (carrier / "carrier.json").read_bytes(),
            "floor-targets.json": (carrier / "floor-targets.json").read_bytes(),
        }
    )
    manifest = read(BASE_DIRECTORY, "manifest.json")
    manifest["schema_version"] = "engram.swarm.full-carrier-tuple.v1"
    manifest["qualification"] = (
        "Original starts and stock; carrier insertion unqualified until measured"
    )
    manifest["files"] = {n: hashlib.sha256(b).hexdigest() for n, b in raw.items()}
    raw["manifest.json"] = encode(manifest)
    DIRECTORY.mkdir(exist_ok=True)
    for name, data in raw.items():
        (DIRECTORY / name).write_bytes(data)
    return physics.sha256, hashlib.sha256(raw["manifest.json"]).hexdigest()


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--export-scene", action="store_true")
    args = parser.parse_args()
    if args.export_scene:
        from demo.swarm.assets.author_construction import build

        build(SCENE_DIRECTORY, "node", full=True, profile_sha256=PROFILE_SHA256)
    else:
        print(*generate())

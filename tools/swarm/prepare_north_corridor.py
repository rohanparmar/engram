"""Author the explicit lower loaded corridor, retaining all older tuple bytes."""

import hashlib
import json
from pathlib import Path

from engram_swarm.sim.profiles import load_profile_bytes

ROOT = Path(__file__).resolve().parents[2]


def generate(root=ROOT):
    base = root / "demo/swarm/physics/construction-full-v18"
    output = root / "demo/swarm/physics/construction-full-v19"

    def read(name):
        return json.loads((base / name).read_bytes())

    def encode(value):
        return (json.dumps(value, indent=2, allow_nan=False) + "\n").encode()

    routes, profile = read("routes.json"), read("profile.json")
    profile["profile_id"] = "engram.swarm.construction-full.v19"
    changes = {
        "solar-03.base": {
            "s12-A1-carry": 9.5,
            **{f"s{n:02d}-A1-carry": 9.2 for n in range(13, 17)},
        },
        "solar-04.base": {f"s{n:02d}-A1-carry": 9.2 for n in range(13, 17)},
    }
    for parent in routes["parents"]:
        for stage in parent["stages"]:
            y = changes.get(parent["task_name"], {}).get(stage["stage_name"])
            if y is None:
                continue
            assert stage["operation"] == "loaded_transport" and not stage["reverse"]
            assert stage["target_xy_yaw"][1] in (9.5, 9.65)
            stage["target_xy_yaw"][1] = y
            stage["zone_name"] = f"north-v19-{parent['task_name']}-{stage['stage_name']}"
            x, _, yaw = stage["target_xy_yaw"]
            profile["zones"].append(dict(name=stage["zone_name"], x_m=x, y_m=y, yaw_rad=yaw))
    profile_bytes = encode(profile)
    digest = load_profile_bytes(profile_bytes).sha256
    stock = read("stock.json")
    stock["source_profile_sha256"] = digest
    raw = {n: (base / n).read_bytes() for n in ("battery.json", "charging.json", "energy.json")}
    raw.update(
        {"profile.json": profile_bytes, "routes.json": encode(routes), "stock.json": encode(stock)}
    )
    manifest = read("manifest.json")
    manifest["schema_version"] = "engram.swarm.construction-full-tuple.v19"
    manifest["files"] = {n: hashlib.sha256(b).hexdigest() for n, b in raw.items()}
    raw["manifest.json"] = encode(manifest)
    output.mkdir(exist_ok=True)
    for name, data in raw.items():
        (output / name).write_bytes(data)
    return digest, hashlib.sha256(raw["manifest.json"]).hexdigest()


if __name__ == "__main__":
    print(*generate())

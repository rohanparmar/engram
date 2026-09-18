"""Author explicit slower final mast approaches, preserving all older tuples."""

import hashlib
import json
from pathlib import Path

from engram_swarm.sim.profiles import load_profile_bytes

ROOT = Path(__file__).resolve().parents[2]


def generate(root=ROOT):
    base = root / "demo/swarm/physics/construction-full-v19"
    output = root / "demo/swarm/physics/construction-full-v20"

    def read(name):
        return json.loads((base / name).read_bytes())

    def encode(value):
        return (json.dumps(value, indent=2, allow_nan=False) + "\n").encode()

    routes, profile = read("routes.json"), read("profile.json")
    profile["profile_id"] = "engram.swarm.construction-full.v20"
    changed = set()
    for parent in routes["parents"]:
        if parent["task_name"] not in {"solar-02.mast", "solar-03.mast", "solar-04.mast"}:
            continue
        stage = parent["stages"][-2]
        assert stage["operation"] == "loaded_transport" and stage["max_speed_m_s"] == 0.12
        assert parent["stages"][-1]["operation"] == "place"
        stage["max_speed_m_s"] = 0.05
        changed.add(parent["task_name"])
    assert len(changed) == 3
    profile_bytes = encode(profile)
    digest = load_profile_bytes(profile_bytes).sha256
    stock = read("stock.json")
    stock["source_profile_sha256"] = digest
    raw = {n: (base / n).read_bytes() for n in ("battery.json", "charging.json", "energy.json")}
    raw.update(
        {"profile.json": profile_bytes, "routes.json": encode(routes), "stock.json": encode(stock)}
    )
    manifest = read("manifest.json")
    manifest["schema_version"] = "engram.swarm.construction-full-tuple.v20"
    manifest["files"] = {n: hashlib.sha256(b).hexdigest() for n, b in raw.items()}
    raw["manifest.json"] = encode(manifest)
    output.mkdir(exist_ok=True)
    for name, data in raw.items():
        (output / name).write_bytes(data)
    return digest, hashlib.sha256(raw["manifest.json"]).hexdigest()


if __name__ == "__main__":
    print(*generate())

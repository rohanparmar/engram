"""Exercise the production launcher against an owned native world and database."""

import hashlib
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import EVIDENCE, ROOT, cleanup, run, setup

SOURCE_PATHS = [
    "python/engram_swarm/sim/world.py",
    "python/engram_swarm/sim/native_material.py",
    "python/engram_swarm/sim/construction.py",
    "python/engram_swarm/sim/bootstrap.py",
    "python/engram_swarm/sim/gateway_state.py",
    "demo/swarm/assets/construction-worksite-v1/native-visuals.json",
    "demo/swarm/assets/construction-worksite-v1/scene-package.json",
    "demo/swarm/missions/construction-c1-navigate-v1.json",
    "tools/swarm/launch.py",
    "tests/swarm/g1/test_launch.py",
    "tests/swarm/g1/run_launch.py",
    "services/inspector-api/src/swarm/launch.rs",
    "services/inspector-api/src/swarm/launch_runtime.rs",
    "services/hub/src/mission/mod.rs",
    "services/hub/src/mission/presentation.rs",
    "services/inspector-api/src/swarm/bootstrap.rs",
    "services/inspector-api/src/swarm/launch_viewer.rs",
    "services/inspector-api/src/swarm/driver.rs",
    "services/inspector-api/src/swarm/driver_observations.rs",
    "services/inspector-api/src/bin/engram-swarm.rs",
    ".cache/swarm-cargo-target/debug/engram-swarm",
]


def snapshot(name):
    entries = []
    for relative in SOURCE_PATHS:
        data = (ROOT / relative).read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        entries.append({"path": relative, "sha256": digest})
        if not relative.startswith(".cache/"):
            destination = EVIDENCE / "sources" / digest
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(data)
    (EVIDENCE / f"{name}.json").write_text(json.dumps(entries, indent=2) + "\n")
    return entries


before = snapshot("source-before")
record = setup()
try:
    environment = {
        **os.environ,
        "PYTHONPATH": f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}",
        "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_UI_ROOT": os.environ["ENGRAM_SWARM_TEST_UI_ROOT"],
        "ENGRAM_SWARM_LAUNCH_BINARY": str(ROOT / ".cache/swarm-cargo-target/debug/engram-swarm"),
    }
    run(
        "launcher",
        [
            sys.executable,
            "-B",
            "-m",
            "unittest",
            "discover",
            "-s",
            "tests/swarm/g1",
            "-p",
            "test_launch.py",
            "-v",
        ],
        env=environment,
    )
finally:
    cleanup(record)
    after = snapshot("source-after")
    if before != after:
        raise RuntimeError("integration source changed during run")

"""Owned DB and real compiled runtime qualification for coordinator replacement."""

import hashlib
import json
from pathlib import Path

from tests.swarm.full_material.run_service import main
from tests.swarm.mission.harness import EVIDENCE, ROOT


def snapshot(name):
    paths = {
        "services/hub/src/events.rs",
        "tools/swarm/launch.py",
        "Cargo.lock",
        "tests/swarm/g1/test_generation_restart.py",
        "tests/swarm/g1/run_generation_restart.py",
        "tests/swarm/g1/restart_database.py",
        "tests/swarm/full_material/run_service.py",
        "tests/swarm/mission/harness.py",
        "gen/python/engram/demo/v1/swarm_pb2.py",
    }
    for pattern in (
        "services/hub/src/mission/*.rs",
        "services/inspector-api/src/swarm/*.rs",
        "python/engram_swarm/**/*.py",
    ):
        paths.update(str(path.relative_to(ROOT)) for path in ROOT.glob(pattern))
    entries = []
    for relative in sorted(paths):
        raw = (ROOT / relative).read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        output = EVIDENCE / "sources" / digest
        output.parent.mkdir(exist_ok=True)
        output.write_bytes(raw)
        entries.append({"path": relative, "sha256": digest})
    (EVIDENCE / f"source-{name}.json").write_text(json.dumps(entries, indent=2) + "\n")
    return entries


if __name__ == "__main__":
    before = snapshot("before")
    try:
        main(
            test_module="tests.swarm.g1.test_generation_restart",
            command_name="generation-runtime",
            release=True,
        )
    finally:
        after = snapshot("after")
        if before != after:
            raise RuntimeError("runtime qualification source changed")

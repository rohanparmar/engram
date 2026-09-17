#!/usr/bin/env python3
"""Owned offline public native odometry delivery qualification."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
if sys.argv[1:] not in ([], ["--private"]):
    raise SystemExit("usage: run.py [--private]")
os.environ.setdefault(
    "ENGRAM_SWARM_EVIDENCE_DIR",
    str(ROOT / ".cache/swarm-evidence/odometry" / f"run-{time.time_ns()}"),
)
sys.path.insert(0, str(ROOT / "tests/swarm/mission"))
from harness import EVIDENCE, cleanup, run, setup  # noqa: E402

sources = [
    *sorted((ROOT / "tests/swarm/odometry").glob("*.rs")),
    Path(__file__),
    ROOT / "services/inspector-api/tests/swarm_native_odometry.rs",
    ROOT / "services/inspector-api/src/swarm/driver.rs",
    ROOT / "services/inspector-api/src/swarm/driver_journal.rs",
    ROOT / "services/inspector-api/src/swarm/gateway.rs",
    ROOT / "services/hub/src/mission/execution_observations.rs",
    ROOT / "tests/swarm/g1/gateway_bridge.py",
    ROOT / "tests/swarm/execution_owner/fixture.rs",
    ROOT / "tests/swarm/execution_owner/gateway.rs",
    ROOT / "tests/swarm/bootstrap/cold_process.rs",
    ROOT / "crates/engram-core/src/signature.rs",
    ROOT / "services/hub/src/mission/execution_verification.rs",
    ROOT / "services/hub/src/mission/execution_artifacts.rs",
    ROOT / "python/engram_swarm/sim/world.py",
    ROOT / "python/engram_swarm/sim/gateway_state.py",
    ROOT / "python/engram_swarm/sim/gateway_checkpoint.py",
    ROOT / "python/engram_swarm/sim/transport.py",
    ROOT / "python/engram_swarm/sim/profiles.py",
    ROOT / "demo/swarm/physics/g1-profile.json",
]
collector = ROOT / "services/inspector-api/src/swarm/driver_observations.rs"
if collector.exists():
    sources.append(collector)
hashes = {}
for source in sources:
    relative = source.relative_to(ROOT)
    raw = source.read_bytes()
    destination = EVIDENCE / "sources" / relative
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(raw)
    hashes[str(relative)] = hashlib.sha256(raw).hexdigest()
(EVIDENCE / "source-hashes.json").write_text(json.dumps(hashes, indent=2) + "\n")
run("source-head", ["git", "rev-parse", "HEAD"])
run("source-diff", ["git", "diff", "--binary", "HEAD"])
environment = {
    **os.environ,
    "ENGRAM_SWARM_EVIDENCE_DIR": str(EVIDENCE.resolve()),
    "CARGO_NET_OFFLINE": "true",
    "UV_OFFLINE": "1",
    "COREPACK_ENABLE_NETWORK": "0",
    "ENGRAM_MISE_NO_DOWNLOAD": "1",
    "ENGRAM_CONFORMANCE_OFFLINE": "1",
    "PYTHONDONTWRITEBYTECODE": "1",
    "CARGO_BUILD_JOBS": "2",
    "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
}
record = None if sys.argv[1:] else setup()
try:
    if record:
        environment.update(
            {
                "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
                "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
            }
        )
    run(
        "native-odometry",
        [
            str(ROOT / "scripts/mise.sh"),
            "exec",
            "--",
            "cargo",
            "test",
            "--offline",
            "--locked",
            "-p",
            "engram-inspector-api",
            "--test",
            "swarm_native_odometry",
            "--",
            *([] if record is None else ["--include-ignored"]),
            "--nocapture",
            "--test-threads=1",
            "--skip",
            "cold::collector_process",
        ],
        env=environment,
    )
    if record:
        for pointer in EVIDENCE.rglob("private-runtime.root"):
            runtime = Path(pointer.read_text().strip())
            assert runtime.parent == ROOT / ".cache/gw"
            assert json.loads((runtime / "gateway-process.json").read_text())["exit_code"] == 0
            assert not (runtime / "capture.stderr").read_bytes(), "native teardown failed"
            assert not (runtime / "gateway.sock").exists(), "owned native socket remained"
finally:
    if record:
        cleanup(record)

#!/usr/bin/env python3
"""Production bootstrap seam in a fresh owned, offline PostgreSQL database."""

from __future__ import annotations

import os
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import EVIDENCE, ROOT, cleanup, run, setup

sources = []
for relative in [
    "services/inspector-api/src/swarm/bootstrap.rs",
    "services/inspector-api/src/swarm/bootstrap_fleet.rs",
    "services/inspector-api/src/swarm/authored_g1.rs",
    "services/inspector-api/src/swarm/bootstrap_postgres.rs",
    "services/inspector-api/tests/swarm_bootstrap.rs",
    "services/hub/src/events.rs",
    "services/hub/src/mission/mod.rs",
    "services/hub/src/mission/retained_setup.rs",
    "services/hub/src/robots/mod.rs",
    "tests/swarm/bootstrap/candidate.rs",
    "tests/swarm/bootstrap/fleet.rs",
    "tests/swarm/bootstrap/generation_policy.rs",
    "tests/swarm/bootstrap/cold_process.rs",
    "tests/swarm/bootstrap/authored.rs",
    "tests/swarm/bootstrap/native_probe.py",
    "demo/swarm/missions/g1-c1-navigate-v1.json",
    "demo/swarm/physics/g1-profile.json",
    "demo/swarm/robots/g1-visuals.json",
    "demo/swarm/assets/authored-worksite-v1/scene-package.json",
    "demo/swarm/assets/authored-worksite-v1/scene.xml",
    "python/engram_swarm/sim/bootstrap.py",
    "python/engram_swarm/sim/transport.py",
    "python/engram_swarm/sim/gateway_state.py",
    "python/engram_swarm/sim/gateway_wire.py",
    "python/engram_swarm/sim/world.py",
    "python/engram_swarm/sim/profiles.py",
    "python/engram_swarm/sim/controllers.py",
    "tools/swarm/import_assets.py",
    "tests/swarm/bootstrap/provision.rs",
    "tests/swarm/bootstrap/run.py",
    "tests/swarm/mission/harness.py",
    "services/hub/src/mission/execution_policy_schema.json",
    "config/event-integrity/draft-m1-002-profile.json",
    "Cargo.lock",
]:
    content = (ROOT / relative).read_bytes()
    digest = hashlib.sha256(content).hexdigest()
    destination = EVIDENCE / "sources" / digest
    destination.parent.mkdir(exist_ok=True)
    destination.write_bytes(content)
    sources.append({"path": relative, "sha256": digest})
(EVIDENCE / "sources.json").write_text(json.dumps(sources, indent=2) + "\n")
run("source-head", ["git", "rev-parse", "HEAD"])
run("source-status", ["git", "status", "--short", "--branch"])

record = setup()
try:
    environment = {
        **os.environ,
        "CARGO_NET_OFFLINE": "true",
        "UV_OFFLINE": "1",
        "COREPACK_ENABLE_NETWORK": "0",
        "ENGRAM_MISE_NO_DOWNLOAD": "1",
        "ENGRAM_CONFORMANCE_OFFLINE": "1",
        "PYTHONDONTWRITEBYTECODE": "1",
        "CARGO_TARGET_DIR": str(
            Path(os.environ.get("CARGO_TARGET_DIR", ROOT / ".cache/swarm-cargo-target")).resolve()
        ),
        "CARGO_BUILD_JOBS": "2",
        "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
    }
    run(
        "bootstrap",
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
            "swarm_bootstrap",
            "--",
            "--include-ignored",
            "--nocapture",
            "--skip",
            "cold_read_process",
            *sys.argv[1:],
        ],
        env=environment,
    )
finally:
    cleanup(record)
    after = [
        {
            "path": entry["path"],
            "sha256": hashlib.sha256((ROOT / entry["path"]).read_bytes()).hexdigest(),
        }
        for entry in sources
    ]
    (EVIDENCE / "sources-after.json").write_text(json.dumps(after, indent=2) + "\n")
    if after != sources:
        raise RuntimeError("bootstrap source changed during qualification")

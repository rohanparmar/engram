#!/usr/bin/env python3
"""Owned canonical/native generation reconciliation; no provider or LIVE activation."""

import hashlib
import json
import os
from pathlib import Path
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
os.environ.setdefault(
    "ENGRAM_SWARM_EVIDENCE_DIR",
    str(ROOT / ".cache/swarm-evidence/generation" / str(time.time_ns())),
)
sys.path.insert(0, str(ROOT / "tests/swarm/mission"))
from harness import EVIDENCE, cleanup, run, setup  # noqa: E402

sources = [
    ROOT / "tests/swarm/g1/generation_native.rs",
    ROOT / "tests/swarm/g1/generation_frame.py",
    ROOT / "tests/swarm/g1/generation-frame.pb",
    ROOT / "tests/swarm/g1/generation_run.py",
    *sorted((ROOT / "services/inspector-api/src/swarm").glob("driver*.rs")),
    *sorted((ROOT / "services/inspector-api/src/swarm").glob("gateway*.rs")),
    ROOT / "services/hub/src/mission/mod.rs",
    ROOT / "services/inspector-api/tests/swarm_native_generation.rs",
    *sorted((ROOT / "python/engram_swarm").rglob("*.py")),
]
receipts = {}
for path in sources:
    relative = path.relative_to(ROOT)
    target = EVIDENCE / "sources" / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    content = path.read_bytes()
    target.write_bytes(content)
    receipts[str(relative)] = hashlib.sha256(content).hexdigest()
(EVIDENCE / "source-hashes.json").write_text(json.dumps(receipts, indent=2) + "\n")
run("source-head", ["git", "rev-parse", "HEAD"])
run("source-diff", ["git", "diff", "--binary", "HEAD"])
run(
    "generation-wire-golden",
    [sys.executable, "-B", str(ROOT / "tests/swarm/g1/generation_frame.py")],
)
record = setup()
try:
    run(
        "canonical-generation",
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
            "swarm_native_generation",
            "--",
            "--ignored",
            "--nocapture",
        ],
        env={
            **os.environ,
            "CARGO_NET_OFFLINE": "true",
            "UV_OFFLINE": "1",
            "COREPACK_ENABLE_NETWORK": "0",
            "ENGRAM_MISE_NO_DOWNLOAD": "1",
            "ENGRAM_CONFORMANCE_OFFLINE": "1",
            "PYTHONDONTWRITEBYTECODE": "1",
            "CARGO_BUILD_JOBS": "1",
            "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        },
    )
    runtime = Path((EVIDENCE / "private-runtime.root").read_text().strip())
    assert runtime.parent == ROOT / ".cache/gw"
    assert json.loads((runtime / "gateway-process.json").read_text())["exit_code"] == 0
    assert not (runtime / "capture.stderr").read_bytes(), "native bridge teardown failed"
    assert not (runtime / "gateway.sock").exists(), "owned native socket remained"
finally:
    cleanup(record)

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

sources = sorted(
    {
        p.resolve()
        for folder in [
            "services/hub/src/mission",
            "services/inspector-api/src/swarm",
            "tests/swarm/restart_full",
            "tests/swarm/execution_owner",
            "tests/swarm/g1",
            "python/engram_swarm",
            "proto",
            "gen",
        ]
        for p in (ROOT / folder).rglob("*")
        if p.is_file()
        and p.suffix in {".rs", ".py", ".proto", ".pb", ".json"}
        and "evidence" not in p.parts
        and "__pycache__" not in p.parts
    }
    | {
        Path(__file__).resolve(),
        ROOT / "Cargo.lock",
        ROOT / "services/inspector-api/tests/swarm_checkpoint.rs",
    }
)
receipts = {}
for path in sources:
    relative = path.relative_to(ROOT)
    target = EVIDENCE / "sources" / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    content = path.read_bytes()
    target.write_bytes(content)
    receipts[str(relative)] = hashlib.sha256(content).hexdigest()
(EVIDENCE / "source-hashes.json").write_text(json.dumps(receipts, indent=2) + "\n")
run("source-status", ["git", "status", "--porcelain=v1"])
run("source-head", ["git", "rev-parse", "HEAD"])
run("source-diff", ["git", "diff", "--binary", "HEAD"])
run(
    "generation-wire-golden",
    [sys.executable, "-B", str(ROOT / "tests/swarm/g1/generation_frame.py")],
)
record = setup()
try:
    run(
        "resting-native",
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
            "swarm_checkpoint",
            "--",
            "--ignored",
            "--nocapture",
            *(
                sys.argv[1:]
                or [
                    "--exact",
                    "resting_native::resting_restore_verifies_fresh_execution_and_mixed_boot_reseal",
                ]
            ),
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
    try:
        run(
            "original-events",
            [
                "docker",
                "exec",
                record["container"],
                "psql",
                "--no-psqlrc",
                "--username",
                "postgres",
                "--dbname",
                "engram",
                "--tuples-only",
                "--no-align",
                "--command",
                "SELECT encode(protobuf, 'hex') FROM engram.event_admission_records ORDER BY tenant_id,site_id,event_id",
            ],
            check=False,
        )
    finally:
        after = {
            str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sources
        }
        (EVIDENCE / "source-after.json").write_text(json.dumps(after, indent=2) + "\n")
        run("head-after", ["git", "rev-parse", "HEAD"])
        run("status-after", ["git", "status", "--porcelain=v1"])
        cleanup(record)
        if after != receipts:
            raise RuntimeError("qualification source changed during test")

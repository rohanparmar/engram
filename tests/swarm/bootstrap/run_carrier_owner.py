"""Owned-DB v7 authority negatives; never synthesizes a physical Outcome."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import EVIDENCE, ROOT, cleanup, run, setup


def snapshot(name):
    paths = subprocess.check_output(
        [
            "git",
            "ls-files",
            "services/hub",
            "services/inspector-api/src/swarm",
            "tests/swarm/bootstrap",
            "proto/engram/demo",
            "Cargo.lock",
        ],
        cwd=ROOT,
        text=True,
    ).splitlines()
    value = {
        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "status": subprocess.check_output(["git", "status", "--short"], cwd=ROOT, text=True),
        "sources": [
            {"path": p, "sha256": hashlib.sha256((ROOT / p).read_bytes()).hexdigest()}
            for p in paths
        ],
    }
    (EVIDENCE / name).write_text(json.dumps(value, indent=2) + "\n")


snapshot("before.json")
record = setup()
try:
    environment = {
        **os.environ,
        "CARGO_NET_OFFLINE": "true",
        "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
        "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
    }
    result = run(
        "carrier-owner",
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
            "carrier_owner",
            "--",
            "--include-ignored",
            "--nocapture",
        ],
        env=environment,
        check=False,
    )
    exported = run(
        "canonical-events",
        [
            "docker",
            "exec",
            record["container"],
            "psql",
            "-U",
            "postgres",
            "-d",
            "engram",
            "-Atc",
            "SELECT encode(protobuf, 'hex') FROM engram.event_admission_records ORDER BY tenant_id,site_id,event_id",
        ],
    )
    events = EVIDENCE / "canonical-events"
    events.mkdir()
    for line in exported.stdout.splitlines():
        raw = bytes.fromhex(line.decode("ascii"))
        (events / (hashlib.sha256(raw).hexdigest() + ".pb")).write_bytes(raw)
    if result.returncode:
        raise RuntimeError("carrier owner qualification failed; original Events retained")
finally:
    cleanup(record)
    snapshot("after.json")

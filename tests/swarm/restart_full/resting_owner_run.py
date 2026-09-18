"""Owned DB resting-restore owner checks; no native or LIVE acceptance."""

import hashlib
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import ROOT, EVIDENCE, cleanup, run, setup  # noqa: E402

sources = sorted(
    {
        p
        for folder in (
            "services/hub/src/mission",
            "crates/engram-mission/src",
            "tests/swarm/execution_owner",
            "tests/swarm/restart_full",
        )
        for p in (ROOT / folder).rglob("*")
        if p.is_file()
        and p.suffix in {".rs", ".py", ".json"}
        and "evidence" not in p.parts
        and "__pycache__" not in p.parts
    }
    | {ROOT / "services/hub/tests/swarm_restore.rs", ROOT / "Cargo.lock"}
)


def snapshot(name):
    pins = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sources}
    (EVIDENCE / f"source-{name}.json").write_text(json.dumps(pins, indent=2) + "\n")
    run(f"head-{name}", ["git", "rev-parse", "HEAD"])
    run(f"status-{name}", ["git", "status", "--porcelain=v1"])
    return pins


before = snapshot("before")
run("source-diff", ["git", "diff", "--binary", "HEAD"])
record = setup()
environment = {
    **os.environ,
    "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
    "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
}
try:
    run(
        "resting-owner",
        [
            str(ROOT / "scripts/mise.sh"),
            "exec",
            "--",
            "cargo",
            "test",
            "--offline",
            "--locked",
            "-p",
            "engram-hub",
            "--test",
            "swarm_restore",
            "--",
            "--ignored",
            "--nocapture",
            *sys.argv[1:],
        ],
        env=environment,
    )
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
                "SELECT encode(protobuf,'hex') FROM engram.event_admission_records ORDER BY event_id",
            ],
            check=False,
        )
        assert snapshot("after") == before, "source changed during qualification"
    finally:
        cleanup(record)

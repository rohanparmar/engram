"""Run the public runtime deadline fault against an explicitly retained binary."""

import hashlib
import json
import os
from pathlib import Path
import sys

from tests.swarm.mission.harness import EVIDENCE, ROOT, cleanup, run, setup
from tests.swarm.g1.run_generation_restart import snapshot as runtime_snapshot


def snapshot(name):
    entries = runtime_snapshot(name)
    for relative in (
        "tests/swarm/g1/test_terminal_capture_deadline.py",
        "tests/swarm/g1/run_terminal_capture_deadline.py",
    ):
        raw = (ROOT / relative).read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        (EVIDENCE / "sources" / digest).write_bytes(raw)
        entries.append({"path": relative, "sha256": digest})
    entries.sort(key=lambda item: item["path"])
    (EVIDENCE / f"source-{name}.json").write_text(json.dumps(entries, indent=2) + "\n")
    return entries


if __name__ == "__main__":
    binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"]).resolve()
    (EVIDENCE / "binary.json").write_text(
        json.dumps(
            dict(path=str(binary), sha256=hashlib.sha256(binary.read_bytes()).hexdigest()), indent=2
        )
        + "\n"
    )
    before = snapshot("before")
    record = None
    try:
        record = setup()
        environment = {
            **os.environ,
            "PYTHONPATH": f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}",
            "PYTHONDONTWRITEBYTECODE": "1",
            "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        }
        result = run(
            "cumulative-deadline",
            [
                sys.executable,
                "-B",
                "-m",
                "unittest",
                "-v",
                "tests.swarm.g1.test_terminal_capture_deadline",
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
            raise RuntimeError("actual deadline negative failed; original evidence retained")
    finally:
        if record is not None:
            cleanup(record)
        after = snapshot("after")
        if before != after:
            raise RuntimeError("deadline qualification source changed")

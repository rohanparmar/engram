"""Own an isolated database and run the full-world canonical service fixture."""

import hashlib
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import EVIDENCE, ROOT, cleanup, run, setup


def main(
    test_module="tests.swarm.full_material.test_canonical_service",
    command_name="canonical-service",
    cargo_config=None,
    release=False,
):
    record = None
    try:
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / ".cache/swarm-cargo-target"))
        run(
            "compiled-launcher",
            [
                str(ROOT / "scripts/mise.sh"),
                "exec",
                "--",
                "env",
                f"CARGO_TARGET_DIR={target}",
                "cargo",
                *(["--config", cargo_config] if cargo_config else []),
                "build",
                *(["--release"] if release else []),
                "--offline",
                "--locked",
                "-p",
                "engram-inspector-api",
                "--bin",
                "engram-swarm",
            ],
        )
        record = setup()
        environment = {
            **os.environ,
            "PYTHONPATH": f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}",
            "PYTHONDONTWRITEBYTECODE": "1",
            "ENGRAM_SWARM_LAUNCH_BINARY": str(
                target / ("release" if release else "debug") / "engram-swarm"
            ),
            "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        }
        result = run(
            command_name,
            [
                sys.executable,
                "-B",
                "-m",
                "unittest",
                test_module,
                "-v",
            ],
            env=environment,
            check=False,
        )
        # This database contains only this fixture's fresh site. Retain admitted
        # public Event bytes before owned cleanup, including on startup failure.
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
            raise RuntimeError("canonical service fixture failed; retained public receipts")
    finally:
        if record is not None:
            cleanup(record)


if __name__ == "__main__":
    main()

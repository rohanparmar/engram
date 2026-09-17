"""Own an isolated database and run the full-world canonical service fixture."""

import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import ROOT, cleanup, run, setup


def main():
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
                "build",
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
            "ENGRAM_SWARM_LAUNCH_BINARY": str(target / "debug/engram-swarm"),
            "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        }
        run(
            "canonical-service",
            [
                sys.executable,
                "-B",
                "-m",
                "unittest",
                "tests.swarm.full_material.test_canonical_service",
                "-v",
            ],
            env=environment,
        )
    finally:
        if record is not None:
            cleanup(record)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Run real mission tests against a private PostgreSQL instance, offline."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess

from harness import EVIDENCE, ROOT, run, setup


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--database-receipt",
        type=Path,
        help="reuse only a receipt for this harness's labeled container",
    )
    args = parser.parse_args()
    environment = {
        **os.environ,
        "CARGO_NET_OFFLINE": "true",
        "UV_OFFLINE": "1",
        "COREPACK_ENABLE_NETWORK": "0",
        "ENGRAM_MISE_NO_DOWNLOAD": "1",
        "ENGRAM_CONFORMANCE_OFFLINE": "1",
        "PYTHONDONTWRITEBYTECODE": "1",
        "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
        "CARGO_BUILD_JOBS": "2",
    }
    record = json.loads(args.database_receipt.read_text()) if args.database_receipt else setup()
    owned = run(
        "owner-check",
        [
            "docker",
            "inspect",
            "--format",
            '{{index .Config.Labels "org.engram.swarm-mission"}}',
            record["container"],
        ],
    )
    if owned.stdout.decode().strip() != record["owner"]:
        raise RuntimeError("database receipt ownership mismatch")
    port = record["port"]
    environment.update(
        ENGRAM_SWARM_TEST_URL=f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{port}/engram",
        ENGRAM_SWARM_TEST_ADMIN_URL=f"postgresql://postgres:postgres@127.0.0.1:{port}/engram",
        ENGRAM_SWARM_TEST_CONTAINER=record["container"],
        ENGRAM_SWARM_TEST_OWNER=record["owner"],
    )
    (EVIDENCE / "environment.json").write_text(
        json.dumps(
            {
                key: environment[key]
                for key in [
                    "CARGO_NET_OFFLINE",
                    "UV_OFFLINE",
                    "COREPACK_ENABLE_NETWORK",
                    "ENGRAM_MISE_NO_DOWNLOAD",
                    "ENGRAM_CONFORMANCE_OFFLINE",
                    "PYTHONDONTWRITEBYTECODE",
                    "CARGO_TARGET_DIR",
                    "CARGO_BUILD_JOBS",
                    "ENGRAM_TOOL_CACHE_DIR",
                    "ENGRAM_MISE_ROOT",
                ]
                if key in environment
            },
            indent=2,
        )
        + "\n"
    )
    wrapper = [str(ROOT / "scripts/mise.sh"), "exec", "--"]
    try:
        run(
            "reducer",
            wrapper + ["cargo", "test", "--offline", "--locked", "-p", "engram-mission"],
            env=environment,
        )
        run(
            "admission-validator",
            wrapper
            + [
                "cargo",
                "test",
                "--offline",
                "--locked",
                "-p",
                "engram-hub",
                "--test",
                "swarm_mission",
                "--",
                "--exact",
                "registered_history_requires_bounded_known_only_payload",
            ],
            env=environment,
        )
        run(
            "postgres-process",
            wrapper
            + [
                "cargo",
                "test",
                "--offline",
                "--locked",
                "-p",
                "engram-hub",
                "--test",
                "swarm_mission",
                "--",
                "--ignored",
                "--exact",
                "mission_transaction_roundtrip",
                "--nocapture",
            ],
            env=environment,
        )
        run(
            "paged-history",
            wrapper
            + [
                "cargo",
                "test",
                "--offline",
                "--locked",
                "-p",
                "engram-hub",
                "--test",
                "swarm_mission",
                "--",
                "--ignored",
                "--exact",
                "mission_paged_history_refuses_gaps",
                "--nocapture",
            ],
            env=environment,
        )
    finally:
        # A supplied receipt stays available for diagnosis; normal invocations
        # remove only the exact newly created and ownership-checked container.
        if not args.database_receipt:
            result = subprocess.run(
                [
                    "docker",
                    "inspect",
                    "--format",
                    '{{index .Config.Labels "org.engram.swarm-mission"}}',
                    record["container"],
                ],
                capture_output=True,
            )
            if result.returncode == 0 and result.stdout.decode().strip() == record["owner"]:
                run("cleanup", ["docker", "rm", "--force", "--volumes", record["container"]])
            else:
                raise RuntimeError("owned database cleanup identity no longer matches")
    print(
        f"Mission transaction slice PASS; full SW-07/SW-08 acceptance remains pending. Evidence: {EVIDENCE}"
    )


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Run an explicitly implemented swarm task suite; never infer a passing task."""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
SUITES = {
    "SW-00": "tests/swarm/test_foundation.py",
    "SW-01": "tests/swarm/contracts/run.py",
    "SW-06": "tests/swarm/native/run.py",
    "SW-11": "tests/swarm/agents/run.py",
    "SW-18": "tests/swarm/fleet/run.py",
}


def main() -> int:
    target = sys.argv[1] if len(sys.argv) == 2 else ""
    plan = ROOT / "docs/campaigns/swarm-demo/source-v1/TASKS.jsonl"
    known = {json.loads(line)["id"] for line in plan.read_text().splitlines() if line.strip()}
    if target not in known:
        print(f"UNKNOWN_TARGET: {target!r}", file=sys.stderr)
        return 2
    suite = SUITES.get(target)
    if suite is None or not (ROOT / suite).is_file():
        print(f"NOT_IMPLEMENTED: {target}", file=sys.stderr)
        return 3
    os.chdir(ROOT)
    if target in {"SW-06", "SW-18"}:
        os.execvp(
            "uv",
            [
                "uv",
                "run",
                "--frozen",
                "--group",
                "swarm",
                "--group",
                "conformance",
                "python",
                "-B",
                str(ROOT / suite),
            ],
        )
    os.execv(sys.executable, [sys.executable, str(ROOT / suite)])
    return 1  # execv either replaces this process or raises.


if __name__ == "__main__":
    raise SystemExit(main())

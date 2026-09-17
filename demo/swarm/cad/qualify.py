"""Offline original CAD export. This utility is never a model-callable tool."""

import argparse
from dataclasses import asdict
from datetime import datetime, timezone
import json
from pathlib import Path
import platform
import sys
import time

from engram_swarm.cad import Design


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="New export directory")
    args = parser.parse_args()
    started = time.monotonic()
    design = Design.load_default()
    exported = design.export_package(args.output)
    summary = {
        "mode": "DETERMINISTIC_CAD_ONLY",
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "python": platform.python_version(),
        "platform": platform.platform(),
        "toolchain": design.toolchain,
        "reference": asdict(exported.reference),
        "manifest_sha256": exported.manifest_sha256,
        "recipe_sha256": design.recipe_sha256,
        "source_sha256": design.source_sha256,
        "part_count": len(design.inspect("design").parts),
        "mate_count": len(design.inspect("design").mates),
        "requirement_count": len(design.goal.requirements),
        "export_bytes": sum(a.bytes for a in exported.artifacts),
        "wall_seconds": time.monotonic() - started,
        "command": [sys.executable, *sys.argv],
        "physical_execution_or_goal_acceptance_claimed": False,
        "independent_verification_command": "PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python .venv/bin/python -m unittest discover -s tests/swarm/cad -v",
    }
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Run native simulation seams; never infer full campaign acceptance or select LIVE."""

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT), str(ROOT / "python"), str(ROOT / "gen/python")]


def main() -> int:
    print("SW-06 NATIVE_COMPONENT_QUALIFICATION; campaign acceptance remains separate.", flush=True)
    suite = unittest.TestSuite()
    for name in (
        "physics",
        "energy",
        "mechanisms",
        "charging",
        "wear",
        "assembly",
        "battery_swap",
        "manipulation",
        "carrier",
        "reorientation",
        "mobile_service",
        "repair",
        "final_goal",
    ):
        for path in sorted((ROOT / "tests/swarm" / name).glob("test_*.py")):
            suite.addTests(
                unittest.defaultTestLoader.loadTestsFromName(f"tests.swarm.{name}.{path.stem}")
            )
    return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())

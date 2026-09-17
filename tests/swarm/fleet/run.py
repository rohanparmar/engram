#!/usr/bin/env python3
"""Exercise the fleet scheduler; local fixture results are not LIVE acceptance."""

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT), str(ROOT / "python"), str(ROOT / "gen/python")]

if __name__ == "__main__":
    print(
        "SW-18 LOCAL_SCHEDULER_QUALIFICATION; native/LIVE acceptance remains separate.", flush=True
    )
    suite = unittest.defaultTestLoader.discover(str(Path(__file__).parent), pattern="test_*.py")
    raise SystemExit(0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1)

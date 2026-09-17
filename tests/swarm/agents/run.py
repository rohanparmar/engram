#!/usr/bin/env python3
"""SW-11 local installed-driver and budget checks. Never selects LIVE."""

from pathlib import Path
import os
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]


def main() -> int:
    environment = ROOT / ".venv"
    interpreter = environment / "bin/python"
    if not interpreter.is_file():
        print(
            "DEPENDENCY_UNAVAILABLE: run the authorized pinned local setup first", file=sys.stderr
        )
        return 3
    if Path(sys.prefix).resolve() != environment.resolve():
        os.execv(str(interpreter), [str(interpreter), "-B", __file__])
    print(
        "SW-11 LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE; G1 and LIVE acceptance remain separate.",
        flush=True,
    )
    suite = unittest.defaultTestLoader.discover(str(Path(__file__).parent), pattern="test_*.py")
    return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())

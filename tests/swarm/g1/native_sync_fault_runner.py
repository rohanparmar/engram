"""Cargo target runner: install test-only DYLD settings at the native exec boundary."""

from __future__ import annotations

import os
from pathlib import Path
import platform
import sys


def main() -> None:
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        raise SystemExit("native sync fault runner requires arm64 macOS")
    if len(sys.argv) < 2:
        raise SystemExit("native test binary required")
    library = Path(os.environ.get("ENGRAM_SWARM_SYNC_FAULT_LIBRARY", ""))
    marker = Path(os.environ.get("ENGRAM_SWARM_SYNC_FAULT_MARKER", ""))
    if not library.is_absolute() or not library.is_file() or not marker.is_absolute():
        raise SystemExit("absolute test library and marker paths required")
    binary = Path(sys.argv[1]).resolve(strict=True)
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise SystemExit("executable native test binary required")
    environment = dict(os.environ)
    environment["DYLD_INSERT_LIBRARIES"] = str(library)
    os.execve(binary, [str(binary), *sys.argv[2:]], environment)


if __name__ == "__main__":
    main()

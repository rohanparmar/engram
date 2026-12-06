"""Path-compatibility shim for `sdk/python/engram_ai/cli.py`."""

from .engram_ai.cli import *  # noqa: F401,F403
from .engram_ai.cli import main  # noqa: F401

if __name__ == "__main__":
    raise SystemExit(main())

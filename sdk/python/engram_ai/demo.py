"""Path-compatibility shim for `sdk/python/engram_ai/demo.py`."""

from .engram_ai.demo import *  # noqa: F401,F403
from .engram_ai.demo import main  # noqa: F401

if __name__ == "__main__":
    raise SystemExit(main())

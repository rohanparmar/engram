"""Path-compatibility shim re-exporting `engram_ai` when `PYTHONPATH=sdk/python` is used."""

from .engram_ai import *  # noqa: F401,F403
from .engram_ai import __all__, __version__  # noqa: F401

"""Shared Python utilities for the Engram source workspace."""

from pkgutil import extend_path

from .version import BuildInfo, collect_build_info, ensure_protocol_compatible

__path__ = extend_path(__path__, __name__)

__all__ = ["BuildInfo", "collect_build_info", "ensure_protocol_compatible"]

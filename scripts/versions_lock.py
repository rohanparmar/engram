#!/usr/bin/env python3
"""Load versions.lock with controlled diagnostics for required table shapes."""

from __future__ import annotations

from pathlib import Path
import tomllib


class VersionsLockError(ValueError):
    """The lock could not be decoded or lacks a required mapping table."""


def load_versions_lock(path: Path, *, required_tables: tuple[str, ...] = ()) -> dict[str, object]:
    try:
        with path.open("rb") as handle:
            versions = tomllib.load(handle)
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise VersionsLockError(f"{path.name} is unreadable: {error}") from error

    for table_name in required_tables:
        if table_name not in versions:
            raise VersionsLockError(f"{path.name} missing [{table_name}] table")
        if not isinstance(versions[table_name], dict):
            raise VersionsLockError(f"{path.name} malformed [{table_name}] table")
    return versions

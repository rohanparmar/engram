#!/usr/bin/env python3
"""Load versions.lock with controlled diagnostics for required table shapes."""

from __future__ import annotations

from pathlib import Path
import tomllib


class VersionsLockError(ValueError):
    """The lock could not be decoded or lacks a required mapping table."""


def load_versions_lock(
    path: Path,
    *,
    required_tables: tuple[str, ...] = (),
    mapping_entry_tables: tuple[str, ...] = (),
    mapping_entry_string_fields: tuple[str, ...] = (),
    mapping_entry_mapping_fields: tuple[str, ...] = (),
) -> dict[str, object]:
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
    for table_name in mapping_entry_tables:
        table = versions.get(table_name)
        if not isinstance(table, dict):
            raise VersionsLockError(f"{path.name} malformed [{table_name}] table")
        for entry_name, entry in table.items():
            if not isinstance(entry, dict):
                raise VersionsLockError(f"{path.name} malformed [{table_name}.{entry_name}] table")
            for field_name in mapping_entry_string_fields:
                if not isinstance(entry.get(field_name), str):
                    raise VersionsLockError(
                        f"{path.name} malformed [{table_name}.{entry_name}].{field_name}"
                    )
            for field_name in mapping_entry_mapping_fields:
                if not isinstance(entry.get(field_name), dict):
                    raise VersionsLockError(
                        f"{path.name} malformed [{table_name}.{entry_name}].{field_name}"
                    )
    return versions

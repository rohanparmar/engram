#!/usr/bin/env python3
"""Remove one precisely scoped disposable directory, or fail closed."""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path


class CleanupRefused(ValueError):
    """The requested deletion is outside the caller-declared safe scope."""


def remove_temp_dir(target: Path, allowed_parent: Path, required_prefix: str) -> None:
    if not target.is_absolute():
        raise CleanupRefused("target must be absolute")
    if not allowed_parent.is_absolute():
        raise CleanupRefused("allowed parent must be absolute")
    if (
        not required_prefix
        or Path(required_prefix).name != required_prefix
        or required_prefix in {".", ".."}
    ):
        raise CleanupRefused("required prefix must be a non-empty basename prefix")

    try:
        resolved_parent = allowed_parent.resolve(strict=True)
    except OSError as error:
        raise CleanupRefused("allowed parent must resolve to an existing directory") from error
    if not resolved_parent.is_dir():
        raise CleanupRefused("allowed parent must resolve to an existing directory")
    if target.is_symlink():
        raise CleanupRefused("target must not be a symlink")
    try:
        resolved_target_parent = target.parent.resolve(strict=True)
    except OSError as error:
        raise CleanupRefused("target parent must resolve to the allowed parent") from error
    if resolved_target_parent != resolved_parent:
        raise CleanupRefused("target must be a direct child of the allowed parent")
    if not target.name.startswith(required_prefix):
        raise CleanupRefused("target name does not match the required prefix")
    if not target.exists():
        return
    if not target.is_dir():
        raise CleanupRefused("target must be a directory")
    if not shutil.rmtree.avoids_symlink_attacks:
        raise CleanupRefused("platform cleanup is not symlink-attack resistant")

    shutil.rmtree(target)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, type=Path)
    parser.add_argument("--allowed-parent", required=True, type=Path)
    parser.add_argument("--required-prefix", required=True)
    args = parser.parse_args()
    try:
        remove_temp_dir(args.target, args.allowed_parent, args.required_prefix)
    except (CleanupRefused, OSError) as error:
        print(f"Scoped temporary-directory cleanup refused: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Report strict, source-grounded Engram build and protocol identity."""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import asdict, dataclass
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import tomllib
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
MAX_SOURCE_DATE_EPOCH = 253_402_300_799
MAX_PROTOCOL_VERSION_BYTES = 128
SEMVER = re.compile(
    r"^(0|[1-9][0-9]*)\."
    r"(0|[1-9][0-9]*)\."
    r"(0|[1-9][0-9]*)"
    r"(?:-((?:0|[1-9][0-9]*|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)"
    r"(?:\.(?:0|[1-9][0-9]*|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*))*))?"
    r"(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$"
)
GIT_SHA = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")


class VersionMetadataError(RuntimeError):
    """Static or build-time version metadata is invalid."""


class ProtocolCompatibilityError(ValueError):
    """A protocol version is malformed or belongs to an incompatible major."""

    def __init__(self, code: str, message: str) -> None:
        super().__init__(f"{code}: {message}")
        self.code = code


@dataclass(frozen=True)
class ProtocolMetadata:
    current: str
    supported: tuple[str, ...]
    compatible_major: int
    stability: str


@dataclass(frozen=True)
class StaticMetadata:
    schema_version: int
    release_version: str
    database_schema_version: int
    model_versions: tuple[str, ...]
    policy_versions: tuple[str, ...]
    emp: ProtocolMetadata


@dataclass(frozen=True)
class BuildInfo:
    metadata_schema_version: int
    release_version: str
    build_version: str
    git_sha: str
    git_dirty: bool
    build_timestamp: str
    build_timestamp_unix_seconds: int
    emp: dict[str, Any]
    database_schema_version: int
    model_versions: tuple[str, ...]
    policy_versions: tuple[str, ...]

    def as_json_object(self) -> dict[str, Any]:
        value = asdict(self)
        value["model_versions"] = list(self.model_versions)
        value["policy_versions"] = list(self.policy_versions)
        return value

    def to_json(self) -> str:
        return json.dumps(self.as_json_object(), separators=(",", ":"), sort_keys=True)


def parse_semver(value: str, *, field: str) -> tuple[int, int, int]:
    if (
        not isinstance(value, str)
        or not value
        or not value.isascii()
        or len(value) > MAX_PROTOCOL_VERSION_BYTES
    ):
        raise VersionMetadataError(f"{field} must be a canonical SemVer 2.0.0 value")
    match = SEMVER.fullmatch(value)
    if match is None:
        raise VersionMetadataError(f"{field} must be a canonical SemVer 2.0.0 value")
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def _strict_string_list(value: object, field: str) -> tuple[str, ...]:
    if not isinstance(value, list) or any(not isinstance(item, str) for item in value):
        raise VersionMetadataError(f"{field} must be an array of strings")
    values = tuple(value)
    if any(not item or item != item.strip() or "," in item for item in values):
        raise VersionMetadataError(f"{field} contains an empty or non-canonical version")
    if len(values) != len(set(values)):
        raise VersionMetadataError(f"{field} contains duplicate versions")
    return values


def load_static_metadata(root: Path = ROOT) -> StaticMetadata:
    path = root / "config/version-metadata.toml"
    try:
        document = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, tomllib.TOMLDecodeError) as error:
        raise VersionMetadataError(f"cannot read {path}: {error}") from error
    expected_top = {
        "schema_version",
        "release_version",
        "database_schema_version",
        "model_versions",
        "policy_versions",
        "emp",
    }
    if set(document) != expected_top:
        raise VersionMetadataError("version metadata has missing or unknown top-level keys")
    emp = document.get("emp")
    if not isinstance(emp, dict) or set(emp) != {
        "current",
        "supported",
        "compatible_major",
        "stability",
    }:
        raise VersionMetadataError("version metadata has missing or unknown EMP keys")

    schema_version = document.get("schema_version")
    release_version = document.get("release_version")
    database_schema_version = document.get("database_schema_version")
    if (
        not isinstance(schema_version, int)
        or isinstance(schema_version, bool)
        or schema_version != 1
    ):
        raise VersionMetadataError("unsupported version metadata schema")
    if not isinstance(release_version, str):
        raise VersionMetadataError("release_version must be a string")
    _, _, _ = parse_semver(release_version, field="release_version")
    if "+" in release_version:
        raise VersionMetadataError("release_version must not contain build metadata")
    if (
        not isinstance(database_schema_version, int)
        or isinstance(database_schema_version, bool)
        or database_schema_version <= 0
    ):
        raise VersionMetadataError("database_schema_version must be a positive integer")

    current = emp.get("current")
    compatible_major = emp.get("compatible_major")
    stability = emp.get("stability")
    if not isinstance(current, str):
        raise VersionMetadataError("emp.current must be a string")
    emp_major, _, _ = parse_semver(current, field="emp.current")
    supported = _strict_string_list(emp.get("supported"), "emp.supported")
    supported_majors = {parse_semver(version, field="emp.supported")[0] for version in supported}
    if not isinstance(compatible_major, int) or isinstance(compatible_major, bool):
        raise VersionMetadataError("emp.compatible_major must be an integer")
    if compatible_major <= 0 or compatible_major != emp_major:
        raise VersionMetadataError("EMP current and compatible major disagree")
    if supported_majors != {compatible_major}:
        raise VersionMetadataError("EMP supported versions cross a compatibility major")
    if current not in supported:
        raise VersionMetadataError("EMP current version is absent from supported versions")
    if stability != "DRAFT_NOT_RELEASED":
        raise VersionMetadataError("the bootstrap protocol must remain DRAFT_NOT_RELEASED")

    try:
        version_file = (root / "VERSION").read_text(encoding="utf-8").strip()
    except (OSError, UnicodeError) as error:
        raise VersionMetadataError(f"cannot read {root / 'VERSION'}: {error}") from error
    if version_file != release_version:
        raise VersionMetadataError("VERSION and version metadata disagree")
    model_versions = _strict_string_list(document.get("model_versions"), "model_versions")
    policy_versions = _strict_string_list(document.get("policy_versions"), "policy_versions")
    for model_version in model_versions:
        parse_semver(model_version, field="model_versions")
    for policy_version in policy_versions:
        parse_semver(policy_version, field="policy_versions")
    return StaticMetadata(
        schema_version=schema_version,
        release_version=release_version,
        database_schema_version=database_schema_version,
        model_versions=model_versions,
        policy_versions=policy_versions,
        emp=ProtocolMetadata(
            current=current,
            supported=supported,
            compatible_major=compatible_major,
            stability=stability,
        ),
    )


def _git(root: Path, *arguments: str) -> str:
    path = os.environ.get("PATH")
    if path is None:
        raise VersionMetadataError("PATH is absent for Git execution")
    # Preserve non-Git platform state required to launch a process (notably
    # Windows SystemRoot/PATHEXT/TEMP), but remove every present or future
    # Git-namespaced input plus the two user-config roots. Then re-add only the
    # controlled Git inputs below and bind the intended checkout explicitly.
    # The two ENGRAM overrides bypass this subprocess when they own identity.
    git_environment = {
        name: value
        for name, value in os.environ.items()
        if not name.upper().startswith("GIT_") and name.upper() not in {"HOME", "XDG_CONFIG_HOME"}
    }
    git_environment.update(
        {
            "LC_ALL": "C",
            "GIT_OPTIONAL_LOCKS": "0",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_SYSTEM": os.devnull,
            "GIT_CONFIG_COUNT": "0",
        }
    )
    try:
        completed = subprocess.run(
            [
                "git",
                "-C",
                str(root),
                "--git-dir",
                str(root / ".git"),
                "--work-tree",
                str(root),
                "--no-optional-locks",
                *arguments,
            ],
            env=git_environment,
            check=False,
            capture_output=True,
            text=True,
        )
    except OSError as error:
        raise VersionMetadataError(f"cannot execute git: {error}") from error
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip() or "no diagnostic"
        raise VersionMetadataError(f"git {' '.join(arguments)} failed: {diagnostic}")
    return completed.stdout.strip()


def _git_sha(root: Path, environment: Mapping[str, str]) -> str:
    value = environment.get("ENGRAM_BUILD_GIT_SHA")
    if value is None:
        value = _git(root, "rev-parse", "--verify", "HEAD")
    if GIT_SHA.fullmatch(value) is None:
        raise VersionMetadataError("Git SHA must be 40 or 64 lowercase hexadecimal characters")
    return value


def _git_dirty(root: Path, environment: Mapping[str, str]) -> bool:
    value = environment.get("ENGRAM_BUILD_GIT_DIRTY")
    if value is not None:
        if value not in {"0", "1"}:
            raise VersionMetadataError("ENGRAM_BUILD_GIT_DIRTY must be exactly 0 or 1")
        return value == "1"
    return bool(_git(root, "status", "--porcelain=v1", "--untracked-files=normal", "--"))


def _build_timestamp(environment: Mapping[str, str]) -> int:
    value = environment.get("SOURCE_DATE_EPOCH")
    if value is None:
        timestamp = int(time.time())
    else:
        if not re.fullmatch(r"0|[1-9][0-9]*", value):
            raise VersionMetadataError("SOURCE_DATE_EPOCH must be a canonical non-negative integer")
        timestamp = int(value)
    if timestamp > MAX_SOURCE_DATE_EPOCH:
        raise VersionMetadataError("SOURCE_DATE_EPOCH exceeds 9999-12-31T23:59:59Z")
    if timestamp < 0:
        raise VersionMetadataError("build timestamp cannot be before the Unix epoch")
    return timestamp


def collect_build_info(
    root: Path = ROOT, environment: Mapping[str, str] | None = None
) -> BuildInfo:
    root = root.resolve()
    environment = os.environ if environment is None else environment
    metadata = load_static_metadata(root)
    sha = _git_sha(root, environment)
    dirty = _git_dirty(root, environment)
    timestamp = _build_timestamp(environment)
    dirty_suffix = ".dirty" if dirty else ""
    return BuildInfo(
        metadata_schema_version=metadata.schema_version,
        release_version=metadata.release_version,
        build_version=f"{metadata.release_version}+g{sha[:12]}{dirty_suffix}",
        git_sha=sha,
        git_dirty=dirty,
        build_timestamp=(
            datetime(1970, 1, 1, tzinfo=timezone.utc) + timedelta(seconds=timestamp)
        ).strftime("%Y-%m-%dT%H:%M:%SZ"),
        build_timestamp_unix_seconds=timestamp,
        emp={
            "current": metadata.emp.current,
            "supported": list(metadata.emp.supported),
            "compatible_major": metadata.emp.compatible_major,
            "stability": metadata.emp.stability,
        },
        database_schema_version=metadata.database_schema_version,
        model_versions=metadata.model_versions,
        policy_versions=metadata.policy_versions,
    )


def ensure_protocol_compatible(
    peer: str, metadata: StaticMetadata | None = None
) -> tuple[int, int, int]:
    metadata = load_static_metadata() if metadata is None else metadata
    try:
        parsed = parse_semver(peer, field="peer protocol version")
    except VersionMetadataError as error:
        bounded = peer[:80] + ("…" if len(peer) > 80 else "")
        raise ProtocolCompatibilityError(
            "ENGRAM_PROTOCOL_VERSION_INVALID", f"invalid SemVer {bounded!r}"
        ) from error
    if parsed[0] != metadata.emp.compatible_major:
        raise ProtocolCompatibilityError(
            "ENGRAM_PROTOCOL_VERSION_MISMATCH",
            f"protocol {peer} has incompatible major; this build accepts major "
            f"{metadata.emp.compatible_major}",
        )
    return parsed


def _usage() -> None:
    print(
        "Usage:\n"
        "  engram version\n"
        "  engram version --json\n"
        "  engram version --check-protocol <SEMVER>",
        file=sys.stderr,
    )


def main(arguments: list[str] | None = None) -> int:
    arguments = list(sys.argv[1:] if arguments is None else arguments)
    if arguments and arguments[0] == "version":
        arguments.pop(0)
    try:
        if not arguments:
            info = collect_build_info()
            print(f"Engram {info.build_version}")
            print(f"Git SHA: {info.git_sha}")
            print(f"Built: {info.build_timestamp}")
            print(f"EMP: {info.emp['current']} ({info.emp['stability']})")
            print(f"Database schema: {info.database_schema_version}")
            return 0
        if arguments == ["--json"]:
            print(collect_build_info().to_json())
            return 0
        if len(arguments) == 2 and arguments[0] == "--check-protocol":
            ensure_protocol_compatible(arguments[1])
            print(f"compatible protocol version: {arguments[1]}")
            return 0
        if arguments in (["--help"], ["-h"]):
            _usage()
            return 0
        _usage()
        return 2
    except ProtocolCompatibilityError as error:
        print(error, file=sys.stderr)
        return 3
    except VersionMetadataError as error:
        print(f"ENGRAM_VERSION_METADATA_INVALID: {error}", file=sys.stderr)
        return 4


if __name__ == "__main__":
    raise SystemExit(main())

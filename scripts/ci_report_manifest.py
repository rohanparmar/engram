#!/usr/bin/env python3
"""Write and verify bounded, nonempty CI test/coverage report manifests."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[1]
MAX_REPORT_BYTES = 10 * 1024 * 1024
MAX_MANIFEST_BYTES = 64 * 1024
REQUIRED_FILES = {
    "rust": {"platform.txt", "test.log", "coverage.txt", "coverage.lcov"},
    "python": {"platform.txt", "test.log", "coverage.txt", "coverage.xml"},
    "typescript": {"platform.txt", "typecheck.log", "test.log", "coverage.txt"},
    "cpp": {"platform.txt", "test.log", "coverage.txt", "coverage.data"},
}
ARCHITECTURES = {"x86_64", "arm64", "local"}


class ReportError(RuntimeError):
    """A report is absent, stale, malformed, or outside the artifact boundary."""


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def safe_report_dir(raw: Path) -> Path:
    raw_absolute = raw.absolute()
    if raw_absolute.is_symlink():
        raise ReportError(f"report directory is symlinked: {raw_absolute}")
    report_dir = raw_absolute.resolve()
    boundary = (ROOT / ".cache/ci/reports").resolve()
    if not report_dir.is_relative_to(boundary) or report_dir == boundary:
        raise ReportError(f"report directory must be a child of {boundary}")
    if not report_dir.is_dir() or report_dir.is_symlink():
        raise ReportError(f"report directory is absent or symlinked: {report_dir}")
    return report_dir


def validate_semantics(report_dir: Path, language: str, architecture: str) -> None:
    if language not in REQUIRED_FILES:
        raise ReportError(f"unknown report language: {language}")
    if architecture not in ARCHITECTURES:
        raise ReportError(f"unknown report architecture: {architecture}")
    report_entries = list(report_dir.iterdir())
    actual = {path.name for path in report_entries if path.name != "manifest.json"}
    expected = REQUIRED_FILES[language]
    if actual != expected:
        raise ReportError(
            f"report file set differs for {language}: "
            f"missing={sorted(expected - actual)}, unexpected={sorted(actual - expected)}"
        )
    manifest = report_dir / "manifest.json"
    if manifest.exists() and (manifest.is_symlink() or not manifest.is_file()):
        raise ReportError("report manifest path is not a regular file")
    for name in sorted(expected):
        path = report_dir / name
        if path.is_symlink() or not path.is_file():
            raise ReportError(f"report file is absent or symlinked: {name}")
        size = path.stat().st_size
        if size <= 0 or size > MAX_REPORT_BYTES:
            raise ReportError(f"report file has invalid size {size}: {name}")

    platform = (report_dir / "platform.txt").read_text(encoding="utf-8")
    for expected_line in (
        f"language={language}\n",
        f"architecture_assertion={architecture}\n",
        "kernel=",
        "machine=",
    ):
        if expected_line not in platform:
            raise ReportError(f"platform receipt is missing {expected_line.strip()!r}")

    coverage = (report_dir / "coverage.txt").read_text(encoding="utf-8")
    markers = {
        "rust": ("golden_event_unit.rs", "TOTAL"),
        "python": ("test_golden_event_unit.py", "TOTAL"),
        "typescript": ("start of coverage report", "event_pb.ts", "all files"),
        "cpp": ("golden_event_unit.cpp",),
    }[language]
    if any(marker not in coverage for marker in markers):
        raise ReportError(f"{language} coverage summary lacks genuine source markers")

    if language == "rust":
        raw = (report_dir / "coverage.lcov").read_text(encoding="utf-8")
        if "SF:" not in raw or "DA:" not in raw:
            raise ReportError("Rust LCOV evidence has no source or line data")
    elif language == "python":
        raw = (report_dir / "coverage.xml").read_text(encoding="utf-8")
        if "<coverage" not in raw or "line-rate=" not in raw:
            raise ReportError("Python XML evidence has no coverage root or line rate")
    elif language == "cpp":
        raw = (report_dir / "coverage.data").read_text(encoding="utf-8")
        if "golden_event_unit.cpp" not in raw or not ("DA:" in raw or "Source:" in raw):
            raise ReportError("C++ coverage data has no instrumented source lines")


def entries(report_dir: Path, language: str) -> list[dict[str, object]]:
    return [
        {
            "path": name,
            "bytes": (report_dir / name).stat().st_size,
            "sha256": sha256(report_dir / name),
        }
        for name in sorted(REQUIRED_FILES[language])
    ]


def write_manifest(report_dir: Path, language: str, architecture: str) -> None:
    validate_semantics(report_dir, language, architecture)
    payload = {
        "schema_version": 1,
        "language": language,
        "architecture": architecture,
        "files": entries(report_dir, language),
    }
    (report_dir / "manifest.json").write_text(
        json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )


def verify_manifest(report_dir: Path, language: str, architecture: str) -> None:
    validate_semantics(report_dir, language, architecture)
    manifest = report_dir / "manifest.json"
    if manifest.is_symlink() or not manifest.is_file():
        raise ReportError("report manifest is absent or symlinked")
    manifest_size = manifest.stat().st_size
    if manifest_size <= 0 or manifest_size > MAX_MANIFEST_BYTES:
        raise ReportError(f"report manifest has invalid size {manifest_size}")
    try:
        payload = json.loads(manifest.read_text(encoding="utf-8"))
    except (UnicodeError, json.JSONDecodeError) as error:
        raise ReportError(f"report manifest is malformed: {error}") from error
    expected = {
        "schema_version": 1,
        "language": language,
        "architecture": architecture,
        "files": entries(report_dir, language),
    }
    if payload != expected:
        raise ReportError("report manifest metadata, sizes, or SHA-256 hashes differ")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("write", "verify"))
    parser.add_argument("--report-dir", type=Path, required=True)
    parser.add_argument("--language", required=True)
    parser.add_argument("--architecture", required=True)
    arguments = parser.parse_args()
    try:
        report_dir = safe_report_dir(arguments.report_dir)
        if arguments.action == "write":
            write_manifest(report_dir, arguments.language, arguments.architecture)
        else:
            verify_manifest(report_dir, arguments.language, arguments.architecture)
    except (OSError, UnicodeError, ReportError) as error:
        print(f"CI report validation failed: {error}", file=sys.stderr)
        return 1
    print(
        f"CI report manifest {arguments.action} passed for "
        f"{arguments.language}/{arguments.architecture}."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

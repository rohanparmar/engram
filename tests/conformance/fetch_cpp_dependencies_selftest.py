#!/usr/bin/env python3
"""Negative controls for C++ dependency checksum and extraction safety."""

from __future__ import annotations

import hashlib
import io
import tarfile
import tempfile
from pathlib import Path

from fetch_cpp_dependencies import (
    DependencyError,
    load_lock,
    prepare,
    secure_extract,
    verify_checksum,
)


def make_archive(path: Path, member: tarfile.TarInfo, body: bytes = b"fixture\n") -> None:
    with tarfile.open(path, "w:gz") as archive:
        if member.isfile():
            member.size = len(body)
            archive.addfile(member, io.BytesIO(body))
        else:
            archive.addfile(member)


def expect_failure(label: str, operation: object) -> None:
    try:
        operation()  # type: ignore[operator]
    except DependencyError:
        return
    raise AssertionError(f"negative control unexpectedly passed: {label}")


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="engram-cpp-fetch-selftest-") as directory:
        root = Path(directory)

        good = root / "good.tar.gz"
        make_archive(good, tarfile.TarInfo("fixture/source.cc"))
        expected = hashlib.sha256(good.read_bytes()).hexdigest()
        verify_checksum(good, expected)
        secure_extract(good, root / "good-out", "fixture")

        tampered = root / "tampered.tar.gz"
        tampered.write_bytes(good.read_bytes() + b"tampered")
        expect_failure("checksum tamper", lambda: verify_checksum(tampered, expected))

        traversal = root / "traversal.tar.gz"
        make_archive(traversal, tarfile.TarInfo("fixture/../escape"))
        expect_failure(
            "archive traversal",
            lambda: secure_extract(traversal, root / "traversal-out", "fixture"),
        )

        symlink = root / "symlink.tar.gz"
        symlink_member = tarfile.TarInfo("fixture/link")
        symlink_member.type = tarfile.SYMTYPE
        symlink_member.linkname = "../../escape"
        make_archive(symlink, symlink_member)
        expect_failure(
            "archive symlink", lambda: secure_extract(symlink, root / "symlink-out", "fixture")
        )

        base_entry = {
            "name": "abseil-cpp",
            "version": "1.0.0",
            "url": "https://github.com/example/archive.tar.gz",
            "sha256": "0" * 64,
            "archive_bytes": 1,
            "extracted_bytes": 1,
            "member_count": 1,
            "root_directory": "fixture",
            "license": "Apache-2.0",
            "source": "https://github.com/example/source",
        }

        def unsafe_lock(field: str, value: str, label: str) -> None:
            archives = []
            for name in ("abseil-cpp", "blake3", "monocypher", "protobuf"):
                entry = dict(base_entry, name=name)
                archives.append(entry)
            archives[0][field] = value
            lock = root / f"{label}.json"
            lock.write_text(
                __import__("json").dumps({"schema_version": 1, "archives": archives}),
                encoding="utf-8",
            )
            expect_failure(label, lambda: load_lock(lock))

        unsafe_lock("version", "../escape", "unsafe version")
        unsafe_lock("root_directory", ".", "dot root")
        unsafe_lock("root_directory", "..", "dotdot root")
        unsafe_lock("root_directory", "/absolute", "absolute root")

        linked_cache_target = root / "linked-cache-target"
        linked_cache_target.mkdir()
        linked_cache = root / "linked-cache"
        linked_cache.symlink_to(linked_cache_target, target_is_directory=True)
        real_lock = Path(__file__).parent / "cpp" / "dependencies.lock.json"
        expect_failure(
            "cache root symlink", lambda: prepare(real_lock, linked_cache, offline=True)
        )

    print("C++ dependency fetcher selftests passed.")


if __name__ == "__main__":
    main()

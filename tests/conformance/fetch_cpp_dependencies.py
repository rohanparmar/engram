#!/usr/bin/env python3
"""Fetch and securely extract exact C++ conformance dependencies."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import tarfile
import tempfile
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import NoReturn


ALLOWED_HOSTS = {"github.com", "static.crates.io"}
ALLOWED_REDIRECT_HOSTS = ALLOWED_HOSTS | {"release-assets.githubusercontent.com"}
SAFE_COMPONENT = re.compile(r"[A-Za-z0-9][A-Za-z0-9._+-]*\Z")


class DependencyError(RuntimeError):
    """A dependency failed a provenance or extraction invariant."""


@dataclass(frozen=True)
class Archive:
    name: str
    version: str
    url: str
    sha256: str
    archive_bytes: int
    extracted_bytes: int
    member_count: int
    root_directory: str
    license: str
    source: str


def _fail(message: str) -> NoReturn:
    raise DependencyError(message)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_checksum(path: Path, expected: str) -> None:
    actual = sha256_file(path)
    if actual != expected:
        _fail(f"checksum mismatch for {path.name}: expected {expected}, got {actual}")


def _normalize_relative(parts: tuple[str, ...]) -> tuple[str, ...]:
    normalized: list[str] = []
    for part in parts:
        if part in {"", "."}:
            continue
        if part == "..":
            if not normalized:
                _fail("archive link target escapes its root")
            normalized.pop()
        else:
            normalized.append(part)
    return tuple(normalized)


def _validate_member(member: tarfile.TarInfo, expected_root: str) -> None:
    name = PurePosixPath(member.name)
    if name.is_absolute() or not name.parts or name.parts[0] != expected_root:
        _fail(f"archive member escapes expected root {expected_root!r}: {member.name!r}")
    if any(part in {"", ".", ".."} for part in name.parts):
        _fail(f"archive member has unsafe path components: {member.name!r}")
    if member.islnk():
        _fail(f"archive hard links are forbidden: {member.name!r}")
    if member.issym():
        target = PurePosixPath(member.linkname)
        if target.is_absolute():
            _fail(f"archive symlink has absolute target: {member.name!r}")
        resolved = _normalize_relative(name.parent.parts + target.parts)
        if not resolved or resolved[0] != expected_root:
            _fail(f"archive symlink escapes expected root: {member.name!r}")
    elif not (member.isfile() or member.isdir()):
        _fail(f"archive special files are forbidden: {member.name!r}")


def secure_extract(
    archive_path: Path,
    destination: Path,
    expected_root: str,
    *,
    expected_bytes: int | None = None,
    expected_members: int | None = None,
) -> Path:
    destination.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive_path, mode="r:*") as archive:
        members = archive.getmembers()
        if not members:
            _fail(f"empty dependency archive: {archive_path}")
        if expected_members is not None and len(members) != expected_members:
            _fail(
                f"archive member-count mismatch: expected {expected_members}, got {len(members)}"
            )
        extracted_bytes = sum(member.size for member in members if member.isfile())
        if expected_bytes is not None and extracted_bytes != expected_bytes:
            _fail(
                f"archive expanded-size mismatch: expected {expected_bytes}, got {extracted_bytes}"
            )
        for member in members:
            _validate_member(member, expected_root)
        archive.extractall(destination, members=members, filter="data")

    extracted = destination / expected_root
    if not extracted.is_dir() or extracted.is_symlink():
        _fail(f"expected extracted root is missing or unsafe: {extracted}")
    root = extracted.resolve()
    for path in extracted.rglob("*"):
        mode = path.lstat().st_mode
        if not (stat.S_ISREG(mode) or stat.S_ISDIR(mode) or stat.S_ISLNK(mode)):
            _fail(f"extracted special file is forbidden: {path}")
        if not path.resolve().is_relative_to(root):
            _fail(f"extracted path escapes dependency root: {path}")
    return extracted


def load_lock(lock_path: Path) -> list[Archive]:
    raw = json.loads(lock_path.read_text(encoding="utf-8"))
    if set(raw) != {"schema_version", "archives"} or raw["schema_version"] != 1:
        _fail("unsupported C++ dependency lock schema")
    if not isinstance(raw["archives"], list) or not raw["archives"]:
        _fail("C++ dependency lock must contain archives")

    expected_keys = {
        "name",
        "version",
        "url",
        "sha256",
        "archive_bytes",
        "extracted_bytes",
        "member_count",
        "root_directory",
        "license",
        "source",
    }
    archives: list[Archive] = []
    names: set[str] = set()
    for item in raw["archives"]:
        if not isinstance(item, dict) or set(item) != expected_keys:
            _fail("C++ dependency lock entry has unexpected fields")
        string_keys = expected_keys - {"archive_bytes", "extracted_bytes", "member_count"}
        if not all(isinstance(item[key], str) and item[key] for key in string_keys):
            _fail("C++ dependency lock string fields must be non-empty")
        if not all(
            isinstance(item[key], int) and item[key] > 0
            for key in ("archive_bytes", "extracted_bytes", "member_count")
        ):
            _fail("C++ dependency size and member pins must be positive integers")
        parsed = urllib.parse.urlparse(item["url"])
        if parsed.scheme != "https" or parsed.hostname not in ALLOWED_HOSTS:
            _fail(f"dependency URL is not on the HTTPS allowlist: {item['url']}")
        if len(item["sha256"]) != 64 or any(
            char not in "0123456789abcdef" for char in item["sha256"]
        ):
            _fail(f"invalid SHA-256 pin for {item['name']}")
        if not SAFE_COMPONENT.fullmatch(item["name"]) or item["name"] in {".", ".."}:
            _fail(f"invalid dependency name: {item['name']!r}")
        if not SAFE_COMPONENT.fullmatch(item["version"]) or item["version"] in {".", ".."}:
            _fail(f"invalid dependency version: {item['version']!r}")
        root = PurePosixPath(item["root_directory"])
        if (
            root.is_absolute()
            or item["root_directory"] in {".", ".."}
            or not SAFE_COMPONENT.fullmatch(item["root_directory"])
            or root.parts != (item["root_directory"],)
        ):
            _fail(f"invalid archive root for {item['name']}")
        if item["name"] in names:
            _fail(f"duplicate dependency name: {item['name']}")
        names.add(item["name"])
        archives.append(Archive(**item))

    if names != {"abseil-cpp", "blake3", "monocypher", "protobuf"}:
        _fail(f"unexpected exact C++ dependency set: {sorted(names)}")
    return sorted(archives, key=lambda archive: archive.name)


def _download(archive: Archive, destination: Path) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    descriptor, temporary_name = tempfile.mkstemp(
        prefix=f".{archive.name}.", suffix=".download", dir=destination.parent
    )
    os.close(descriptor)
    temporary = Path(temporary_name)
    try:
        request = urllib.request.Request(
            archive.url,
            headers={"User-Agent": "Engram-M0-005-dependency-fetcher/1"},
        )
        with urllib.request.urlopen(request, timeout=120) as response, temporary.open(
            "wb"
        ) as output:
            final_url = urllib.parse.urlparse(response.geturl())
            if final_url.scheme != "https" or final_url.hostname not in ALLOWED_REDIRECT_HOSTS:
                _fail(f"dependency redirect left the HTTPS host allowlist: {response.geturl()}")
            header_size = response.headers.get("Content-Length")
            if header_size is not None and int(header_size) != archive.archive_bytes:
                _fail(
                    f"download size header mismatch for {archive.name}: "
                    f"expected {archive.archive_bytes}, got {header_size}"
                )
            downloaded = 0
            while True:
                chunk = response.read(1024 * 1024)
                if not chunk:
                    break
                downloaded += len(chunk)
                if downloaded > archive.archive_bytes:
                    _fail(
                        f"download size exceeds pin for {archive.name}: "
                        f"expected {archive.archive_bytes}"
                    )
                output.write(chunk)
            if downloaded != archive.archive_bytes:
                _fail(
                    f"download size mismatch for {archive.name}: expected {archive.archive_bytes}, "
                    f"got {downloaded}"
                )
        verify_checksum(temporary, archive.sha256)
        os.replace(temporary, destination)
    finally:
        temporary.unlink(missing_ok=True)


def prepare(lock_path: Path, cache_root: Path, offline: bool) -> Path:
    archives = load_lock(lock_path)
    if cache_root.is_symlink():
        _fail(f"dependency cache root must not be a symlink: {cache_root}")
    downloads = cache_root / "downloads"
    sources = cache_root / "sources"
    if downloads.is_symlink() or sources.is_symlink():
        _fail("dependency cache downloads and sources must not be symlink boundaries")
    sources.mkdir(parents=True, exist_ok=True)

    for archive in archives:
        suffix = ".crate" if archive.url.endswith(".crate") else ".tar.gz"
        cached = downloads / f"{archive.name}-{archive.version}{suffix}"
        if cached.is_symlink():
            _fail(f"cached dependency archive must not be a symlink: {cached}")
        if cached.exists():
            if cached.stat().st_size != archive.archive_bytes:
                _fail(
                    f"cached size mismatch for {archive.name}: expected {archive.archive_bytes}, "
                    f"got {cached.stat().st_size}"
                )
            verify_checksum(cached, archive.sha256)
        elif offline:
            _fail(f"offline cache miss for {archive.name}: {cached}")
        else:
            _download(archive, cached)

        temporary = Path(tempfile.mkdtemp(prefix=f".{archive.name}.", dir=sources))
        try:
            extracted = secure_extract(
                cached,
                temporary,
                archive.root_directory,
                expected_bytes=archive.extracted_bytes,
                expected_members=archive.member_count,
            )
            target = sources / archive.name
            old_target = sources / f".{archive.name}.old"
            if target.is_symlink() or old_target.is_symlink():
                _fail(f"dependency source cache contains a symlink boundary: {archive.name}")
            if old_target.exists():
                shutil.rmtree(old_target)
            if target.exists():
                os.replace(target, old_target)
            os.replace(extracted, target)
            if old_target.exists():
                shutil.rmtree(old_target)
        finally:
            shutil.rmtree(temporary, ignore_errors=True)

    receipt = {
        "schema_version": 1,
        "archives": [
            {
                "name": archive.name,
                "version": archive.version,
                "sha256": archive.sha256,
                "archive_bytes": archive.archive_bytes,
                "extracted_bytes": archive.extracted_bytes,
                "member_count": archive.member_count,
            }
            for archive in archives
        ],
    }
    (cache_root / "receipt.json").write_text(
        json.dumps(receipt, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    return sources


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--lock", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    arguments = parser.parse_args()
    try:
        cache = Path(os.path.abspath(arguments.cache))
        sources = prepare(arguments.lock.resolve(), cache, arguments.offline)
    except (
        DependencyError,
        OSError,
        tarfile.TarError,
        urllib.error.URLError,
        json.JSONDecodeError,
    ) as error:
        print(f"C++ dependency preparation failed: {error}", file=os.sys.stderr)
        return 1
    print(sources)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

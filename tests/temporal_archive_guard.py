#!/usr/bin/env python3
"""Exercise the Temporal archive guard against safe and hostile tar fixtures."""

from __future__ import annotations

import io
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

from container_digests import (
    TEMPORAL_REVIEWED_CONTAINERS,
    temporal_archive_guard_script,
)


IMAGE = TEMPORAL_REVIEWED_CONTAINERS["alpine_3_23_5"]["reference"]
ROOT = "temporal-valid"
PAYLOAD = b"payload\n"
MEMBERS = 3
REGULAR_BYTES = len(PAYLOAD)
SYMLINKS = 1


def _entry(
    name: str,
    kind: str,
    *,
    data: bytes = b"",
    target: str = "",
) -> tuple[str, str, bytes, str]:
    return name, kind, data, target


def _write_archive(path: Path, entries: list[tuple[str, str, bytes, str]]) -> None:
    """Write TarInfo records directly; never extract a fixture on the host."""
    with tarfile.open(path, "w:gz", format=tarfile.USTAR_FORMAT) as archive:
        for name, kind, data, target in entries:
            info = tarfile.TarInfo(name)
            info.mode = 0o755 if kind == "dir" else 0o644
            info.mtime = 0
            info.uid = 0
            info.gid = 0
            if kind == "dir":
                info.type = tarfile.DIRTYPE
                archive.addfile(info)
            elif kind == "file":
                info.type = tarfile.REGTYPE
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
            elif kind == "symlink":
                info.type = tarfile.SYMTYPE
                info.linkname = target
                archive.addfile(info)
            elif kind == "hardlink":
                info.type = tarfile.LNKTYPE
                info.linkname = target
                archive.addfile(info)
            elif kind == "fifo":
                info.type = tarfile.FIFOTYPE
                archive.addfile(info)
            elif kind == "device":
                info.type = tarfile.CHRTYPE
                info.devmajor = 1
                info.devminor = 3
                archive.addfile(info)
            else:
                raise ValueError(f"unknown fixture member kind: {kind}")


def _valid_entries() -> list[tuple[str, str, bytes, str]]:
    return [
        _entry(f"{ROOT}/", "dir"),
        _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
        _entry(f"{ROOT}/link.txt", "symlink", target="./payload.txt"),
    ]


def _guard(
    *,
    archive_name: str = "archive.tar.gz",
    members: int = MEMBERS,
    regular_bytes: int = REGULAR_BYTES,
    link_path: str = "link.txt",
    link_target: str = "./payload.txt",
) -> str:
    extract = "/tmp/temporal-archive"
    link = f"{extract}/{link_path}"
    return temporal_archive_guard_script(
        f"/fixtures/{archive_name}",
        "/tmp/temporal-paths",
        "/tmp/temporal-types",
        root=ROOT,
        members=members,
        regular_bytes=regular_bytes,
        symlinks=SYMLINKS,
        allow_symlinks=True,
        extraction_dir=extract,
        archive_links=(f"{ROOT}/{link_path} -> {link_target}",),
        links=(
            (
                link,
                link_target,
                f"{extract}/{link_target.removeprefix('./')}",
                f"{extract}/{link_target.removeprefix('./')}",
            ),
        ),
    )


def _run_in_container(docker: str, archive: Path, script: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            docker,
            "run",
            "--rm",
            "--network",
            "none",
            "-v",
            f"{archive.parent}:/fixtures:ro",
            "--entrypoint",
            "sh",
            IMAGE,
            "-eu",
            "-c",
            script,
        ],
        check=False,
        capture_output=True,
        text=True,
    )


def _case(
    root: Path,
    name: str,
    entries: list[tuple[str, str, bytes, str]],
    *,
    archive_bytes: bytes | None = None,
) -> tuple[str, Path]:
    directory = root / name
    directory.mkdir()
    archive = directory / "archive.tar.gz"
    if archive_bytes is None:
        _write_archive(archive, entries)
    else:
        archive.write_bytes(archive_bytes)
    return name, archive


def _assert_case(
    docker: str,
    archive: Path,
    script: str,
    *,
    expected_success: bool,
) -> None:
    result = _run_in_container(docker, archive, script)
    if expected_success and result.returncode != 0:
        raise AssertionError(
            f"valid Temporal archive was rejected (rc={result.returncode}):\n"
            f"{result.stdout}\n{result.stderr}"
        )
    if not expected_success and result.returncode == 0:
        raise AssertionError("hostile Temporal archive was accepted")


def main() -> int:
    docker = shutil.which("docker")
    if docker is None:
        print("Docker is required for Temporal archive guard integration tests", file=sys.stderr)
        return 1
    probe = subprocess.run([docker, "info"], check=False, capture_output=True, text=True)
    if probe.returncode != 0:
        print(
            "Docker daemon is unavailable for Temporal archive guard integration tests",
            file=sys.stderr,
        )
        return 1

    with tempfile.TemporaryDirectory(prefix="temporal-archive-guard-") as temporary:
        root = Path(temporary)
        valid_dir = root / "valid"
        valid_dir.mkdir()
        valid_archive = valid_dir / "archive.tar.gz"
        _write_archive(valid_archive, _valid_entries())
        _assert_case(docker, valid_archive, _guard(), expected_success=True)

        hostile: list[tuple[str, Path, str]] = []
        hostile.append(
            _case(
                root,
                "absolute-path",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry("/etc/passwd", "file", data=b"x"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "whitespace-path",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/bad name", "file", data=b"x"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "traversal-path",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/../escape", "file", data=b"x"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "wrong-root",
                [
                    _entry("other-root/", "dir"),
                    _entry("other-root/payload.txt", "file", data=PAYLOAD),
                    _entry("other-root/extra", "file", data=b"x"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "duplicate-member",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                ],
            )
            + (_guard(),)
        )
        hostile.append(_case(root, "empty-archive", []) + (_guard(),))
        hostile.append(
            _case(
                root,
                "unexpected-link",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/other-link.txt", "symlink", target="./payload.txt"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "escaping-link",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/link.txt", "symlink", target="../../etc/passwd"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "missing-link-target",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/link.txt", "symlink", target="./missing.txt"),
                ],
            )
            + (_guard(link_target="./missing.txt"),)
        )
        hostile.append(
            _case(
                root,
                "symlink-parent",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload-dir/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/parent", "symlink", target="./payload-dir"),
                    _entry(f"{ROOT}/parent/child.txt", "file", data=b"x"),
                ],
            )
            + (_guard(members=5, regular_bytes=REGULAR_BYTES + 1),)
        )
        hostile.append(
            _case(
                root,
                "hardlink",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/link.txt", "hardlink", target=f"{ROOT}/payload.txt"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "fifo",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/link.txt", "fifo"),
                ],
            )
            + (_guard(),)
        )
        hostile.append(
            _case(
                root,
                "device",
                [
                    _entry(f"{ROOT}/", "dir"),
                    _entry(f"{ROOT}/payload.txt", "file", data=PAYLOAD),
                    _entry(f"{ROOT}/link.txt", "device"),
                ],
            )
            + (_guard(),)
        )

        valid_bytes = valid_archive.read_bytes()
        hostile.append(_case(root, "truncated", [], archive_bytes=valid_bytes[:-8]) + (_guard(),))
        hostile.append(
            _case(
                root,
                "trailing-garbage",
                [],
                # A second incomplete gzip member is trailing garbage that BusyBox rejects.
                archive_bytes=valid_bytes + b"\x1f\x8b",
            )
            + (_guard(),)
        )

        for name, archive, script in hostile:
            _assert_case(docker, archive, script, expected_success=False)
            print(f"rejected {name}")

    print("Temporal archive guard integration checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

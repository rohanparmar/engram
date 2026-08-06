#!/usr/bin/env python3
"""Verify non-root runtime boundaries for each repository-built image."""

from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
SAFE_IMAGE = re.compile(r"^[A-Za-z0-9._:/@-]+$")


def docker_run(
    image: str, entrypoint: str, *arguments: str, root: bool = False
) -> subprocess.CompletedProcess[str]:
    command = ["docker", "run", "--rm"]
    if root:
        command.extend(("--user", "0:0"))
    command.extend(("--entrypoint", entrypoint, image, *arguments))
    return subprocess.run(
        command,
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--image", required=True)
    parser.add_argument(
        "--profile",
        choices=("database", "migrator", "otel"),
        default="database",
    )
    arguments = parser.parse_args()
    image = arguments.image
    if not SAFE_IMAGE.fullmatch(image) or image.startswith("-"):
        print("Container runtime proof rejected an unsafe image reference.", file=sys.stderr)
        return 1

    profile = arguments.profile
    expected_users = {
        "database": "postgres",
        "migrator": "postgres",
        "otel": "10001:10001",
    }
    configured_user = subprocess.run(
        ["docker", "image", "inspect", "--format", "{{.Config.User}}", image],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    expected_user = expected_users[profile]
    if configured_user.returncode != 0 or configured_user.stdout.strip() != expected_user:
        print(
            f"Final {profile} image does not default to USER {expected_user}.",
            file=sys.stderr,
        )
        return 1

    if profile in {"database", "migrator"}:
        expected = hashlib.sha256((ROOT / "db/container/gosu-wrapper.sh").read_bytes()).hexdigest()
        receipt = docker_run(image, "sha256sum", "/usr/local/bin/gosu")
        actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
        if actual != expected:
            diagnostic = receipt.stderr.strip() or receipt.stdout.strip()
            print(
                f"Final {profile} gosu wrapper digest mismatch: expected {expected}, got "
                f"{actual or diagnostic or 'missing'}.",
                file=sys.stderr,
            )
            return 1

    if profile == "database":
        expected_uid = docker_run(image, "id", "-u", "postgres", root=True)
        transitioned_uid = docker_run(
            image, "/usr/local/bin/gosu", "postgres", "id", "-u", root=True
        )
        if (
            expected_uid.returncode != 0
            or transitioned_uid.returncode != 0
            or transitioned_uid.stdout.strip() != expected_uid.stdout.strip()
        ):
            print("Final gosu wrapper did not transition to the postgres account.", file=sys.stderr)
            return 1

        rejected = docker_run(image, "/usr/local/bin/gosu", "root", "true", root=True)
        if rejected.returncode != 64 or "only permits" not in rejected.stderr:
            print("Final gosu wrapper accepted a non-postgres identity.", file=sys.stderr)
            return 1

        print(
            f"Final database USER, privilege-wrapper digest, and postgres-only "
            f"transition passed for UID {expected_uid.stdout.strip()}."
        )
        return 0

    if profile == "migrator":
        expected = hashlib.sha256(
            (ROOT / "deploy/compose/migrator/run.sh").read_bytes()
        ).hexdigest()
        receipt = docker_run(image, "sha256sum", "/engram/bin/run-migration")
        actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
        if actual != expected:
            print("Final migrator wrapper does not match tracked source.", file=sys.stderr)
            return 1
        for executable in ("/usr/bin/psql", "/usr/bin/pg_dump"):
            version = docker_run(image, executable, "--version")
            if version.returncode != 0 or "18." not in version.stdout:
                print(f"Final migrator image cannot execute {executable}.", file=sys.stderr)
                return 1
        uid = docker_run(image, "id", "-u")
    else:
        uid = docker_run(image, "/engram/bin/busybox", "id", "-u")

    if uid.returncode != 0 or uid.stdout.strip() in {"", "0"}:
        print(f"Final {profile} image did not execute as a non-root UID.", file=sys.stderr)
        return 1
    detail = " with tracked privilege-wrapper digest" if profile == "migrator" else ""
    print(f"Final {profile} image runtime boundary passed for UID {uid.stdout.strip()}{detail}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

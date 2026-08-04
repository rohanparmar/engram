#!/usr/bin/env python3
"""Reject mutable container references and verify locked multiarch images."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
DIGEST = re.compile(r"sha256:[0-9a-f]{64}$")


def scan_dockerfiles(root: Path = ROOT) -> list[str]:
    failures: list[str] = []
    for dockerfile in root.rglob("Dockerfile*"):
        if any(part in {".cache", ".git"} for part in dockerfile.parts):
            continue
        aliases: set[str] = set()
        for number, raw in enumerate(dockerfile.read_text().splitlines(), start=1):
            line = raw.strip()
            if not line.upper().startswith("FROM "):
                continue
            parts = shlex.split(line)
            image_index = 1
            while image_index < len(parts) and parts[image_index].startswith("--"):
                image_index += 1
            if image_index >= len(parts):
                failures.append(f"{dockerfile.relative_to(root)}:{number}: malformed FROM")
                continue
            image = parts[image_index]
            if image not in aliases and image != "scratch":
                if "@" not in image or not DIGEST.fullmatch(image.rsplit("@", 1)[1]):
                    failures.append(f"{dockerfile.relative_to(root)}:{number}: mutable FROM {image}")
            upper = [part.upper() for part in parts]
            if "AS" in upper:
                aliases.add(parts[upper.index("AS") + 1])
    return failures


def verify_remote(name: str, container: dict[str, object]) -> list[str]:
    reference = str(container["reference"])
    try:
        completed = subprocess.run(
            ["docker", "buildx", "imagetools", "inspect", "--raw", reference],
            check=False,
            capture_output=True,
        )
    except OSError as error:
        return [f"{name}: Docker invocation failed: {error}"]
    if completed.returncode != 0:
        stderr = completed.stderr.decode(errors="replace").strip()
        return [f"{name}: remote digest inspection failed: {stderr}"]

    failures: list[str] = []
    actual_index = hashlib.sha256(completed.stdout).hexdigest()
    if actual_index != container["index_digest"]:
        failures.append(
            f"{name} index: expected {container['index_digest']}, got {actual_index}"
        )
    try:
        manifest = json.loads(completed.stdout)
    except json.JSONDecodeError as error:
        return [f"{name}: remote digest inspection returned invalid JSON: {error}"]

    discovered: dict[str, str] = {}
    for item in manifest.get("manifests", []):
        platform = item.get("platform", {})
        os_name = platform.get("os")
        architecture = platform.get("architecture")
        if os_name == "linux" and architecture in {"amd64", "arm64"}:
            discovered[f"linux_{architecture}"] = item.get("digest", "").removeprefix("sha256:")

    expected = container["platform_digests"]
    for key in ("linux_amd64", "linux_arm64"):
        if discovered.get(key) != expected[key]:
            failures.append(f"{name} {key}: expected {expected[key]}, got {discovered.get(key, 'missing')}")
    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--remote", action="store_true")
    args = parser.parse_args()

    with (ROOT / "versions.lock").open("rb") as handle:
        versions = tomllib.load(handle)
    containers = versions["containers"]

    failures = scan_dockerfiles()
    for name, container in containers.items():
        reference = container["reference"]
        index_digest = container["index_digest"]
        if not reference.endswith(f"@sha256:{index_digest}"):
            failures.append(f"{name}: reference and recorded index digest differ")
        if not re.fullmatch(r"[0-9a-f]{64}", index_digest):
            failures.append(f"{name}: invalid index digest")
        for platform, digest in container["platform_digests"].items():
            if not re.fullmatch(r"[0-9a-f]{64}", digest):
                failures.append(f"{name}: invalid {platform} digest")
        if args.remote:
            failures.extend(verify_remote(name, container))

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        return 1

    mode = "static and remote" if args.remote else "static"
    print(f"Container digest {mode} checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

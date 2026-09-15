#!/usr/bin/env python3
"""Prepare the exact locked native protobuf wheel before offline qualification."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import sys
import tomllib
from urllib.parse import urlsplit
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]


def native_wheel(lock: bytes, system: str, machine: str) -> dict:
    suffixes = {
        ("Linux", "x86_64"): "manylinux2014_x86_64.whl",
        ("Linux", "aarch64"): "manylinux2014_aarch64.whl",
        ("Darwin", "arm64"): "macosx_10_9_universal2.whl",
        ("Darwin", "x86_64"): "macosx_10_9_universal2.whl",
    }
    suffix = suffixes.get((system, machine))
    if suffix is None:
        raise ValueError("unsupported native wheel platform")
    packages = [p for p in tomllib.loads(lock.decode())["package"] if p["name"] == "protobuf"]
    if len(packages) != 1:
        raise ValueError("expected one locked protobuf package")
    package = packages[0]
    name = f"protobuf-{package['version']}-cp310-abi3-{suffix}"
    wheels = [w for w in package["wheels"] if Path(urlsplit(w["url"]).path).name == name]
    if len(wheels) != 1:
        raise ValueError("locked native wheel missing or ambiguous")
    wheel = wheels[0]
    url = urlsplit(wheel["url"])
    if url.scheme != "https" or url.netloc != "files.pythonhosted.org":
        raise ValueError("expected official locked wheel URL")
    return wheel


def prepare(output: Path, offline: bool) -> dict:
    if sys.implementation.name != "cpython" or sys.version_info[:2] != (3, 12):
        raise ValueError("native import qualification requires CPython 3.12")
    if platform.system() == "Linux" and platform.libc_ver()[0] != "glibc":
        raise ValueError("native manylinux wheel requires glibc")
    lock = (ROOT / "uv.lock").read_bytes()
    wheel = native_wheel(lock, platform.system(), platform.machine())
    output.mkdir(parents=True, exist_ok=True)
    if output.is_symlink():
        raise ValueError("wheelhouse must not be a symlink")
    target = output / Path(urlsplit(wheel["url"]).path).name
    if target.is_symlink():
        raise ValueError("cached wheel must not be a symlink")
    cached = target.exists()
    if cached:
        if target.stat().st_size != wheel["size"]:
            raise ValueError("locked wheel checksum/size mismatch")
        wire = target.read_bytes()
    elif offline:
        raise ValueError("locked native wheel absent from offline wheelhouse")
    else:
        with urlopen(wheel["url"], timeout=30) as response:
            wire = response.read(wheel["size"] + 1)
    digest = hashlib.sha256(wire).hexdigest()
    if len(wire) != wheel["size"] or "sha256:" + digest != wheel["hash"]:
        raise ValueError("locked wheel checksum/size mismatch")
    if not cached:
        with target.open("xb") as destination:
            destination.write(wire)
    return {
        "wheel": str(target),
        "url": wheel["url"],
        "sha256": digest,
        "bytes": len(wire),
        "cached": cached,
        "uv_lock_sha256": hashlib.sha256(lock).hexdigest(),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    try:
        print(json.dumps(prepare(args.output, args.offline), sort_keys=True))
    except (OSError, ValueError) as error:
        print(str(error), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

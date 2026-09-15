"""Scope stable build metadata to an unchanged, initially clean PG test phase."""

import argparse
import hashlib
import importlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "python"))
collect_build_info = importlib.import_module("engram.version").collect_build_info

OVERRIDES = ("ENGRAM_BUILD_GIT_SHA", "ENGRAM_BUILD_GIT_DIRTY", "SOURCE_DATE_EPOCH")


def tracked_sources(root, environment):
    """Bind index paths, exact bytes, file kinds and modes; never follow links."""
    git_env = {
        key: value
        for key, value in environment.items()
        if not key.upper().startswith("GIT_") and key.upper() not in {"HOME", "XDG_CONFIG_HOME"}
    }
    git_env.update(
        LC_ALL="C",
        GIT_OPTIONAL_LOCKS="0",
        GIT_CONFIG_NOSYSTEM="1",
        GIT_CONFIG_GLOBAL=os.devnull,
        GIT_CONFIG_SYSTEM=os.devnull,
        GIT_CONFIG_COUNT="0",
    )
    output = subprocess.check_output(
        [
            "git",
            "-C",
            str(root),
            "--git-dir",
            str(root / ".git"),
            "--work-tree",
            str(root),
            "--no-optional-locks",
            "ls-files",
            "--stage",
            "-z",
        ],
        env=git_env,
    )
    result = {}
    for entry in output.split(b"\0"):
        if not entry:
            continue
        fields, raw_path = entry.split(b"\t", 1)
        mode, oid, stage = fields.decode("ascii").split()
        relative = Path(os.fsdecode(raw_path))
        if stage != "0" or relative.is_absolute() or ".." in relative.parts:
            raise RuntimeError("unsupported tracked source inventory")
        path = root / relative
        if any((root / parent).is_symlink() for parent in relative.parents):
            raise RuntimeError("tracked source traverses a directory symlink")
        status = path.lstat()
        if mode == "120000" and stat.S_ISLNK(status.st_mode):
            data = os.fsencode(os.readlink(path))
        elif mode in {"100644", "100755"} and stat.S_ISREG(status.st_mode):
            if bool(status.st_mode & stat.S_IXUSR) != (mode == "100755"):
                raise RuntimeError("tracked source executable mode changed")
            data = path.read_bytes()
        else:
            raise RuntimeError("unsupported or changed tracked source kind")
        algorithm = "sha1" if len(oid) == 40 else "sha256"
        actual = hashlib.new(
            algorithm, b"blob " + str(len(data)).encode() + b"\0" + data
        ).hexdigest()
        if actual != oid:
            raise RuntimeError("tracked source bytes differ from the clean index")
        result[os.fsdecode(raw_path)] = {
            "sha256": hashlib.sha256(data).hexdigest(),
            "mode": stat.S_IMODE(status.st_mode),
            "kind": mode,
        }
    return result


def prepare_phase(root, environment):
    root = root.resolve()
    if any(name in environment for name in OVERRIDES):
        return {"optimized": False}
    epoch = str(int(time.time()))
    identity = collect_build_info(root, environment={"SOURCE_DATE_EPOCH": epoch})
    if identity.git_dirty:
        return {"optimized": False}
    phase = {
        "optimized": True,
        "root": str(root),
        "sha": identity.git_sha,
        "epoch": epoch,
        "sources": tracked_sources(root, environment),
    }
    verify_phase(root, phase, environment)
    return phase


def verify_phase(root, phase, environment):
    root = root.resolve()
    if any(name in environment for name in OVERRIDES):
        raise RuntimeError("build overrides changed during the optimized phase")
    identity = collect_build_info(root, environment={"SOURCE_DATE_EPOCH": phase["epoch"]})
    if (
        str(root.resolve()) != phase["root"]
        or identity.git_sha != phase["sha"]
        or identity.git_dirty
    ):
        raise RuntimeError("source identity changed during the optimized phase")
    if tracked_sources(root, environment) != phase["sources"]:
        raise RuntimeError("tracked source inventory changed during the optimized phase")


def run_phase(root, phase, command, environment):
    child = dict(environment)
    if phase["optimized"]:
        verify_phase(root, phase, environment)
        child.update(
            ENGRAM_BUILD_GIT_SHA=phase["sha"],
            ENGRAM_BUILD_GIT_DIRTY="0",
            SOURCE_DATE_EPOCH=phase["epoch"],
        )
    result = subprocess.run(command, env=child, check=False)
    if phase["optimized"]:
        verify_phase(root, phase, environment)
    # Preserve the shell's status when a child terminates from a signal.
    return result.returncode if result.returncode >= 0 else 128 - result.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("prepare", "run"))
    parser.add_argument("root", type=Path)
    parser.add_argument("state", type=Path)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    try:
        if args.action == "prepare":
            args.state.write_text(
                json.dumps(prepare_phase(args.root, os.environ)), encoding="utf-8"
            )
            return 0
        command = args.command[1:] if args.command[:1] == ["--"] else args.command
        if not command:
            raise RuntimeError("missing selector command")
        return run_phase(
            args.root, json.loads(args.state.read_text(encoding="utf-8")), command, os.environ
        )
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f"PG build identity refused: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())

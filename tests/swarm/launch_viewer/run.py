"""Serve the actual cached UI/imported authored scene through the public Rust router."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]


def execute(directory, label, command, timeout, environment=None):
    """Bound only this owned process group; retain output even on timeout."""
    with (
        (directory / f"{label}.stdout").open("wb") as stdout,
        (directory / f"{label}.stderr").open("wb") as stderr,
    ):
        child = subprocess.Popen(
            command, cwd=ROOT, env=environment, stdout=stdout, stderr=stderr, start_new_session=True
        )
        try:
            code = child.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            code = 124
        finally:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait(timeout=5)
    out = (directory / f"{label}.stdout").read_bytes()
    err = (directory / f"{label}.stderr").read_bytes()
    sys.stdout.buffer.write(out)
    sys.stderr.buffer.write(err)
    (directory / f"{label}-receipt.json").write_text(
        json.dumps(
            {
                "argv": command,
                "exit_code": code,
                "stdout_sha256": hashlib.sha256(out).hexdigest(),
                "stderr_sha256": hashlib.sha256(err).hexdigest(),
            },
            indent=2,
        )
        + "\n"
    )
    return code, out


def main():
    parent = ROOT / ".cache/swarm-evidence/launch-viewer/runtime"
    parent.mkdir(parents=True, exist_ok=True)
    directory = Path(tempfile.mkdtemp(prefix="tcp-", dir=parent))
    config = directory / "import-config.json"
    config.write_text(
        json.dumps(
            {
                "allow_dependency_download": False,
                "scene_root": str(ROOT / "demo/swarm/assets/authored-worksite-v1"),
                "workspace": str(directory / "imported"),
                "max_asset_bytes": 128 * 1024 * 1024,
                "max_total_asset_bytes": 256 * 1024 * 1024,
                "max_scene_extent_m": 1000,
            }
        )
        + "\n"
    )
    command = [
        sys.executable,
        "-B",
        str(ROOT / "tools/swarm/import_assets.py"),
        str(ROOT / "demo/swarm/assets/authored-worksite-v1/scene-package.json"),
        str(config),
    ]
    code, out = execute(directory, "import", command, 30)
    if code:
        return code
    assets = json.loads(out)
    command = [
        str(ROOT / "scripts/mise.sh"),
        "exec",
        "--",
        "cargo",
        "test",
        "--locked",
        "-p",
        "engram-inspector-api",
        "--test",
        "swarm_launch_viewer",
        "--test",
        "swarm_presentation_api",
        "--",
        "--include-ignored",
        "--test-threads=1",
        "--nocapture",
    ]
    code, _ = execute(
        directory,
        "rust",
        command,
        120,
        {
            **os.environ,
            "ENGRAM_SWARM_LAUNCH_VIEWER_IMPORT": assets["asset_root"],
            "ENGRAM_SWARM_LAUNCH_VIEWER_DIST": str(ROOT / "ui/swarm/dist"),
            "ENGRAM_SWARM_LAUNCH_VIEWER_EVIDENCE": str(directory),
        },
    )
    return code


if __name__ == "__main__":
    raise SystemExit(main())

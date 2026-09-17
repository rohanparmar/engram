"""Qualify the real Rust client against an owned native MuJoCo gateway process."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from uuid import UUID

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python"), str(ROOT / "tests/swarm/gateway")]
from test_transport import NativeHost  # noqa: E402
from adversaries import ReplyAdversaries  # noqa: E402
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402


def main():
    parent = ROOT / ".cache/gw"
    parent.mkdir(parents=True, exist_ok=True)
    directory = Path(tempfile.mkdtemp(prefix="client-", dir=parent))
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
        "swarm_gateway_client",
    ]
    # Finish compilation before allocating process/socket fixtures. A cold
    # build must not consume the bounded socket exchange deadline.
    build = subprocess.run(
        [*command, "--no-run"], cwd=ROOT, capture_output=True, check=False, timeout=600
    )
    (directory / "build.stdout").write_bytes(build.stdout)
    (directory / "build.stderr").write_bytes(build.stderr)
    sys.stdout.buffer.write(build.stdout)
    sys.stderr.buffer.write(build.stderr)
    if build.returncode:
        return build.returncode
    host = NativeHost(str(directory))
    uninitialized = None
    adversaries = None
    try:
        configuration = host.configuration()
        with host.client() as operator:
            ready = operator.request("initialize", configuration)
            assert ready.WhichOneof("result") == "ready"
        uninitialized_dir = directory / "uninitialized"
        uninitialized_dir.mkdir(mode=0o700)
        uninitialized = NativeHost(str(uninitialized_dir))
        with host.client("driver") as observer:
            native_reply = observer.request(
                "observe", wire.GatewayObserve(robot_ids=[configuration.robots[0].robot_id])
            )
        adversaries = ReplyAdversaries(directory, host.keys["driver"], native_reply)
        path = directory / "client-fixture.json"
        descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(descriptor, "w") as stream:
            json.dump(
                {
                    "socket_path": str(directory / "gateway.sock"),
                    "secret_hex": host.keys["driver"].hex(),
                    "peer_uid": os.geteuid(),
                    "robot_id": str(UUID(bytes=configuration.robots[0].robot_id)),
                    "scope": {
                        name: str(UUID(bytes=getattr(configuration.scope, name)))
                        for name in ("tenant_id", "site_id", "mission_id", "run_id")
                    },
                    "purpose": configuration.scope.purpose,
                    "configuration_hex": ready.ready.configuration_sha256.hex(),
                    "uninitialized_socket": str(uninitialized_dir / "gateway.sock"),
                    "uninitialized_secret_hex": uninitialized.keys["driver"].hex(),
                    "adversaries": {
                        name: path
                        for name, path in adversaries.paths.items()
                        if name not in ("missing_status", "cancellation")
                    },
                    "missing_status_socket": adversaries.paths["missing_status"],
                    "cancellation_socket": adversaries.paths["cancellation"],
                },
                stream,
            )
        command += ["--", "--test-threads=1"]
        started = time.monotonic()
        result = subprocess.run(
            command,
            cwd=ROOT,
            env={**os.environ, "ENGRAM_SWARM_GATEWAY_CLIENT_FIXTURE": str(path)},
            capture_output=True,
            check=False,
            timeout=120,
        )
        # Never publish credentials or the fixture configuration file.
        for output in (result.stdout, result.stderr):
            assert host.keys["driver"].hex().encode() not in output
            assert uninitialized.keys["driver"].hex().encode() not in output
            assert b"NOT_RUN:" not in output
        for name, raw in (("rust.stdout", result.stdout), ("rust.stderr", result.stderr)):
            (directory / name).write_bytes(raw)
        receipt = {
            "argv": command,
            "exit_code": result.returncode,
            "duration_seconds": round(time.monotonic() - started, 3),
            "native_configuration_sha256": hashlib.sha256(
                configuration.SerializeToString(deterministic=True)
            ).hexdigest(),
            "stdout_sha256": hashlib.sha256(result.stdout).hexdigest(),
            "stderr_sha256": hashlib.sha256(result.stderr).hexdigest(),
        }
        (directory / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
        sys.stdout.buffer.write(result.stdout)
        sys.stderr.buffer.write(result.stderr)
        print("Private fixture retained:", directory)
        return result.returncode
    finally:
        try:
            host.stop()
        finally:
            try:
                if uninitialized is not None:
                    uninitialized.stop()
            finally:
                if adversaries is not None:
                    adversaries.close()


if __name__ == "__main__":
    raise SystemExit(main())

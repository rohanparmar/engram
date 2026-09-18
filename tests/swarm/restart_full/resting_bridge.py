"""Actual two-command native kill/reopen fixture; all authority comes from Rust owner."""

import hashlib
import json
import os
from pathlib import Path
import sys
import time
from uuid import UUID

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [
    str(ROOT),
    str(ROOT / "python"),
    str(ROOT / "gen/python"),
    str(ROOT / "tests/swarm/gateway"),
]
from tests.swarm.gateway.test_transport import NativeHost  # noqa: E402
from tests.swarm.gateway.qualify_authored import MODEL, RECIPE, SCENE, assets  # noqa: E402
from engram_swarm.sim.profiles import load_profile  # noqa: E402
from engram_swarm.sim.transport import uuid7  # noqa: E402
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from tests.swarm.g1.gateway_bridge import Capture  # noqa: E402


def metadata(host, directory):
    private = directory / "native-client.private.json"
    descriptor = os.open(private, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "w") as stream:
        json.dump(
            {"peer_uid": os.geteuid(), "keys": {k: v.hex() for k, v in host.keys.items()}},
            stream,
        )
    with host.client() as operator:
        return {
            "boot_id": operator.boot_id.hex(),
            "monotonic_ns": operator.hello.gateway_monotonic_ns,
        }


def main():
    directory = Path(sys.argv[1]).resolve()
    directory.chmod(0o700)
    scene, _ = assets(ROOT / "demo/swarm/assets/authored-worksite-v1", directory)
    (directory / "scene.xml").write_bytes(scene)
    setup = json.loads(sys.stdin.readline(65537))
    actors = {name: UUID(setup[name]) for name in ("operator", "driver")}
    actors["presentation"] = uuid7()
    environment = {
        k: os.environ[k] for k in ("PATH", "LANG", "LC_ALL", "TMPDIR") if k in os.environ
    }
    os.environ.clear()
    os.environ.update(environment)
    host = NativeHost(str(directory), actor_ids=actors)
    original_exit = None
    (directory / "observations").mkdir()
    try:
        hello = metadata(host, directory)
        hello["metadata"] = {
            "scene_sha256": SCENE,
            "model_sha256": MODEL,
            "static_scene_sha256": RECIPE,
            "physics_profile_sha256": load_profile().sha256,
        }
        print(json.dumps(hello), flush=True)
        for line in sys.stdin:
            request = json.loads(line)
            if request["operation"] == "stop":
                break
            if request["operation"] == "execute":
                command = wire.SkillCommand.FromString(Path(request["path"]).read_bytes())
                with host.client("driver") as driver:
                    observed = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=[command.robot_id])
                    )
                    initial = next(
                        o
                        for o in observed.observations.observations
                        if o.WhichOneof("reading") == "odometry"
                    )
                capture = Capture(directory, host.client, command, initial)
                try:
                    capture.wait_terminal()
                    value = capture.snapshot()
                finally:
                    capture.close()
                print(json.dumps(value), flush=True)
                continue
            if request["operation"] == "settle":
                time.sleep(0.5)
                print(json.dumps({"settled": True}), flush=True)
                continue
            if request["operation"] == "unchanged":
                assert original_exit == -9
                assert (directory / "gateway.sqlite3").read_bytes() == database
                print(
                    json.dumps({"database_sha256": hashlib.sha256(database).hexdigest()}),
                    flush=True,
                )
                continue
            assert request["operation"] == "reopen" and original_exit is None
            retained = json.loads(Path(request["path"]).read_text())
            config = directory / "trusted-config.pb"
            config.write_bytes(Path(retained["configuration"]).read_bytes())
            config.chmod(0o600)
            host.process.kill()
            host.stop()
            original_exit = host.process.returncode
            assert original_exit == -9
            (directory / "gateway.sock").unlink()
            database = (directory / "gateway.sqlite3").read_bytes()
            host = NativeHost(
                str(directory),
                actor_ids=actors,
                native_args=(
                    "--restore-cut-sha256",
                    retained["cut_sha256"],
                    "--restore-initialize",
                    str(config),
                    "--configuration-sha256",
                    retained["configuration_sha256"],
                ),
            )
            assert (directory / "gateway.sqlite3").read_bytes() == database
            response = metadata(host, directory)
            response["original_exit_code"] = original_exit
            response["retained_database_sha256"] = hashlib.sha256(database).hexdigest()
            print(json.dumps(response), flush=True)
    finally:
        host.stop()
        (directory / "gateway-process.json").write_text(
            json.dumps({"exit_code": host.process.returncode, "original_exit_code": original_exit})
        )
        assert host.process.returncode == 0


if __name__ == "__main__":
    main()

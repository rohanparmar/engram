"""Independent native gateway fixture; credentials remain in this process."""

from __future__ import annotations

import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT), str(ROOT / "python"), str(ROOT / "gen/python")]
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from engram_swarm.sim.transport import GatewayClient  # noqa: E402


def main():
    directory = Path(sys.argv[1]).resolve()
    directory.chmod(0o700)
    setup = json.loads(sys.stdin.readline())
    keys = {name: secrets.token_bytes(32) for name in ("operator", "driver")}
    bootstrap = {
        "schema_version": "engram.swarm-demo/gateway-bootstrap.v1",
        "private_dir": str(directory),
        "credentials": [
            {"name": name, "role": name.upper(), "actor_id": setup[name], "secret_hex": key.hex()}
            for name, key in keys.items()
        ],
    }
    read_fd, write_fd = os.pipe()
    environment = {**os.environ, "PYTHONPATH": f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}"}
    with (
        (directory / "gateway.stdout").open("wb") as stdout,
        (directory / "gateway.stderr").open("wb") as stderr,
    ):
        host = subprocess.Popen(
            [
                sys.executable,
                "-B",
                "-m",
                "engram_swarm.sim.transport",
                "--bootstrap-fd",
                str(read_fd),
            ],
            pass_fds=(read_fd,),
            env=environment,
            stdout=stdout,
            stderr=stderr,
        )
        os.close(read_fd)
        with os.fdopen(write_fd, "wb") as stream:
            stream.write(json.dumps(bootstrap).encode())
        try:
            deadline = time.monotonic() + 15
            while not (directory / "gateway.sock").exists():
                if host.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError("gateway startup failed")
                time.sleep(0.01)

            def client(name):
                return GatewayClient(directory / "gateway.sock", name, keys[name])

            with client("operator") as owner:
                hello = {
                    "boot_id": owner.boot_id.hex(),
                    "monotonic_ns": owner.hello.gateway_monotonic_ns,
                }
                if setup.get("mechanisms"):
                    from tests.swarm.execution_owner.native_capture import SCENE, SCENE_SHA
                    from engram_swarm.sim import World
                    from engram_swarm.sim.native_material import (
                        MECHANISM_PROFILE,
                        registered_mechanisms,
                    )

                    native = World(
                        "lift-metadata",
                        static_scene_mjcf=SCENE,
                        static_scene_sha256=SCENE_SHA,
                        mechanisms=registered_mechanisms(bytes.fromhex(MECHANISM_PROFILE)),
                    )
                    (directory / "scene.xml").write_text(SCENE)
                    hello["metadata"] = {
                        "scene_sha256": SCENE_SHA,
                        "profile_sha256": native.profile.sha256,
                        "model_sha256": native.model_sha256,
                        "mechanisms_sha256": MECHANISM_PROFILE,
                    }
                if setup.get("export_client_credentials"):
                    private = directory / "native-client.private.json"
                    private.write_text(
                        json.dumps(
                            {
                                "keys": {name: key.hex() for name, key in keys.items()},
                                "peer_uid": os.getuid(),
                            }
                        )
                    )
                    private.chmod(0o600)
                print(json.dumps(hello), flush=True)
            for line in sys.stdin:
                request = json.loads(line)
                if request["operation"] == "stop":
                    break
                if request["operation"] == "initialize":
                    config = wire.GatewayInitialize.FromString(Path(request["path"]).read_bytes())
                    with client("operator") as owner:
                        reply = owner.request("initialize", config)
                        assert reply.WhichOneof("result") == "ready", reply
                    print(json.dumps({"ready": True}), flush=True)
                elif request["operation"] == "clock":
                    with client("driver") as driver:
                        reply = driver.request(
                            "observe",
                            wire.GatewayObserve(robot_ids=[config.skills[0].binding.robot_id]),
                        )
                        assert reply.WhichOneof("result") == "observations", reply
                        print(
                            json.dumps(
                                {
                                    "monotonic_ns": reply.gateway_monotonic_ns,
                                    "tick": reply.observations.observations[0].sample_time.tick,
                                }
                            ),
                            flush=True,
                        )
                elif request["operation"] == "wait-terminal":
                    command = wire.SkillCommand.FromString(Path(request["path"]).read_bytes())
                    with client("driver") as driver:
                        deadline = time.monotonic() + 12
                        while True:
                            reply = driver.request(
                                "reconcile",
                                wire.GatewayReconcile(execution_ids=[command.execution_id]),
                            )
                            assert reply.WhichOneof("result") == "reports"
                            report = reply.reports.reports[-1]
                            if report.phase in (
                                wire.ADAPTER_PHASE_COMPLETED,
                                wire.ADAPTER_PHASE_FAILED,
                                wire.ADAPTER_PHASE_UNKNOWN,
                            ):
                                break
                            if time.monotonic() > deadline:
                                raise TimeoutError("terminal report deadline")
                            time.sleep(0.02)
                        print(
                            json.dumps({"phase": wire.AdapterPhase.Name(report.phase)}), flush=True
                        )
                elif request["operation"] == "lose-ack":
                    from engram_swarm.sim.gateway_wire import authenticated_bytes

                    command = wire.SkillCommand.FromString(Path(request["path"]).read_bytes())
                    with client("operator") as owner:
                        granted = owner.request("grant", wire.GatewayGrant(command=command))
                        assert granted.WhichOneof("result") == "grant"
                    driver = client("driver")
                    driver.socket.sendall(
                        authenticated_bytes(driver.frame("execute", command), keys["driver"])
                    )
                    driver.close()  # Intentionally discard the actual accepted response.
                    time.sleep(0.1)
                    print(json.dumps({"lost_ack": True}), flush=True)
                elif request["operation"] == "execute":
                    command = wire.SkillCommand.FromString(Path(request["path"]).read_bytes())
                    observations, reports = [], {}
                    with client("operator") as owner, client("driver") as driver:
                        grant = owner.request("grant", wire.GatewayGrant(command=command))
                        assert grant.WhichOneof("result") == "grant" and grant.grant == command, (
                            grant
                        )
                        accepted = driver.request("execute", command)
                        assert accepted.WhichOneof("result") == "reports", accepted
                        for report in accepted.reports.reports:
                            reports[report.report_cursor] = (report, time.time_ns())
                        for _ in range(30):
                            time.sleep(0.02)
                            reply = driver.request(
                                "observe", wire.GatewayObserve(robot_ids=[command.robot_id])
                            )
                            assert reply.WhichOneof("result") == "observations", reply
                            for sample in reply.observations.observations:
                                if sample.WhichOneof("reading") == "odometry":
                                    name = f"{sample.observation_id.hex()}.observation.pb"
                                    (directory / name).write_bytes(
                                        sample.SerializeToString(deterministic=True)
                                    )
                                    observations.append(name)
                            reconciled = driver.request(
                                "reconcile",
                                wire.GatewayReconcile(execution_ids=[command.execution_id]),
                            )
                            assert reconciled.WhichOneof("result") == "reports", reconciled
                            for report in reconciled.reports.reports:
                                reports.setdefault(report.report_cursor, (report, time.time_ns()))
                        captured = []
                        for cursor, (report, observed_at) in sorted(reports.items()):
                            name = f"report-{cursor}.pb"
                            (directory / name).write_bytes(
                                report.SerializeToString(deterministic=True)
                            )
                            captured.append({"path": name, "observed_unix_ns": observed_at})
                        capture = {
                            "phase": wire.AdapterPhase.Name(report.phase),
                            "tick": sample.sample_time.tick,
                            "monotonic_ns": reconciled.gateway_monotonic_ns,
                            "reports": captured,
                            "observations": observations,
                            "checkpoint_sha256": report.effect_checkpoint_sha256.hex(),
                        }
                        (directory / "capture.json").write_text(
                            json.dumps(capture, indent=2) + "\n"
                        )
                        print(json.dumps(capture), flush=True)
                else:
                    raise RuntimeError("unknown fixture operation")
        finally:
            if host.poll() is None:
                host.terminate()
            host.wait(timeout=10)
            assert host.returncode == 0


if __name__ == "__main__":
    main()

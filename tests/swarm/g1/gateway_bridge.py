"""Test-only native process bridge; no database, model, or authority implementation."""

from __future__ import annotations

import json
import hashlib
import math
import os
from pathlib import Path
import secrets
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [
    str(ROOT),
    str(ROOT / "python"),
    str(ROOT / "gen/python"),
    str(ROOT / "tests/swarm/gateway"),
]
from engram_swarm.sim.profiles import load_profile  # noqa: E402
from engram_swarm.sim.transport import GatewayClient  # noqa: E402
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from qualify_authored import MODEL, RECIPE, SCENE, SENSORS, assets  # noqa: E402


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True, allow_nan=False) + "\n")


class Capture:
    """Keep public polling independent of owner/DB work, with a finite capture bound."""

    def __init__(self, directory, client, command, initial):
        self.directory, self.client, self.command, self.initial = (
            directory,
            client,
            command,
            initial,
        )
        self.lock = threading.Lock()
        self.stopping = threading.Event()
        self.observations, self.reports, self.polls = [], {}, []
        self.error = None
        self.latest_clock = 0
        with self.client("operator") as owner, self.client("driver") as driver:
            granted = owner.request("grant", wire.GatewayGrant(command=self.command))
            assert granted.WhichOneof("result") == "grant" and granted.grant == self.command, (
                granted
            )
            accepted = driver.request("execute", self.command)
            assert accepted.WhichOneof("result") == "reports", accepted
            self.retain_reports(accepted.reports.reports)
        self.thread = threading.Thread(target=self.collect, name="public-native-observations")
        self.thread.start()

    def retain_reports(self, reports):
        for report in reports:
            raw = report.SerializeToString(deterministic=True)
            cursor = report.report_cursor
            if cursor in self.reports:
                assert raw == self.reports[cursor][2], "original report changed during reconcile"
                continue
            name = f"report-{cursor}.pb"
            (self.directory / name).write_bytes(raw)
            self.reports[cursor] = (report, {"path": name, "observed_unix_ns": time.time_ns()}, raw)

    def collect(self):
        try:
            with self.client("driver") as driver:
                deadline = time.monotonic() + 30
                next_poll = time.monotonic()
                while not self.stopping.is_set():
                    if time.monotonic() >= deadline:
                        raise TimeoutError("bounded qualification collection expired")
                    self.polls.append(time.monotonic_ns())
                    reply = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=[self.command.robot_id])
                    )
                    assert reply.WhichOneof("result") == "observations", reply
                    batch = reply.observations.observations
                    assert {o.sensor_name for o in batch} == SENSORS
                    assert len({o.sample_time.tick for o in batch}) == 1
                    odometry = None
                    for sample in batch:
                        assert sample.scope == self.command.scope
                        assert sample.execution_id == self.command.execution_id
                        assert sample.available and sample.valid_for_ticks == 50
                        preimage = (
                            self.directory / "evidence" / f"{sample.evidence_sha256.hex()}.pb"
                        ).read_bytes()
                        assert hashlib.sha256(preimage).digest() == sample.evidence_sha256
                        recovered = wire.RobotObservation.FromString(preimage)
                        recovered.evidence_sha256 = sample.evidence_sha256
                        assert recovered == sample
                        name = f"observations/{sample.observation_id.hex()}.pb"
                        (self.directory / name).write_bytes(
                            sample.SerializeToString(deterministic=True)
                        )
                        if sample.WhichOneof("reading") == "odometry":
                            odometry = (sample, name)
                    with self.lock:
                        self.observations.append(odometry)
                        self.latest_clock = reply.gateway_monotonic_ns
                    next_poll += 0.02
                    self.stopping.wait(max(0, next_poll - time.monotonic()))
        except BaseException as error:
            self.error = error

    def wait_terminal(self):
        deadline = time.monotonic() + 13
        with self.client("driver") as driver:
            while time.monotonic() < deadline:
                if self.error is not None:
                    raise self.error
                reply = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[self.command.execution_id])
                )
                assert reply.WhichOneof("result") == "reports", reply
                with self.lock:
                    self.retain_reports(reply.reports.reports)
                    terminal = self.reports[max(self.reports)][0]
                    if (
                        terminal.phase
                        in (
                            wire.ADAPTER_PHASE_COMPLETED,
                            wire.ADAPTER_PHASE_FAILED,
                            wire.ADAPTER_PHASE_STOPPED,
                            wire.ADAPTER_PHASE_UNKNOWN,
                        )
                        and self.observations
                        and self.observations[-1][0].sample_time.tick >= terminal.time.tick + 160
                    ):
                        return
                time.sleep(0.04)
        raise TimeoutError("native bounded action did not reach a terminal report")

    def snapshot(self):
        if self.error is not None:
            raise self.error
        with self.lock:
            terminal = self.reports[max(self.reports)][0]
            sample = self.observations[-1][0]
            initial, final = self.initial.odometry.pose, sample.odometry.pose
            # Observe may return two new IDs at the same native tick when a
            # delayed request catches up. Keep all bytes, select unique ticks.
            window = {}
            for value, name in reversed(self.observations):
                window.setdefault(value.sample_time.tick, name)
                if len(window) == 16:
                    break
            return {
                "phase": wire.AdapterPhase.Name(terminal.phase),
                "reports": [item[1] for _, item in sorted(self.reports.items())],
                "observations": [name for _, name in sorted(window.items())],
                "tick": sample.sample_time.tick,
                "monotonic_ns": self.latest_clock,
                "checkpoint_sha256": terminal.effect_checkpoint_sha256.hex(),
                "displacement_m": math.hypot(final.x_m - initial.x_m, final.y_m - initial.y_m),
                "max_poll_gap_ns": max(b - a for a, b in zip(self.polls, self.polls[1:])),
                "native_sample_max_gap_ticks": max(
                    b[0].sample_time.tick - a[0].sample_time.tick
                    for a, b in zip(self.observations, self.observations[1:])
                ),
                "scheduled_poll_interval_ns": 20_000_000,
                "remaining_lease_ns": self.command.lease.expires_monotonic_ns
                - terminal.produced_monotonic_ns,
                "public_batch_count": len(self.observations),
                "initial_xy_m": [initial.x_m, initial.y_m],
                "final_xy_m": [final.x_m, final.y_m],
            }

    def close(self):
        self.stopping.set()
        self.thread.join(timeout=10)
        if self.thread.is_alive():
            raise TimeoutError("native collector did not stop")
        write_json(self.directory / "polls.json", self.polls)
        if self.observations:
            write_json(self.directory / "capture-final.json", self.snapshot())


def main():
    directory = Path(sys.argv[1]).resolve()
    directory.chmod(0o700)
    scene, bodies = assets(ROOT / "demo/swarm/assets/authored-worksite-v1", directory)
    (directory / "scene.xml").write_bytes(scene)
    metadata = {
        "scene_sha256": SCENE,
        "model_sha256": MODEL,
        "static_scene_sha256": RECIPE,
        "physics_profile_sha256": load_profile().sha256,
        "target_xy_m": [1.0, -2.0],
        "body_names": sorted(bodies),
    }
    write_json(directory / "metadata.json", metadata)
    setup = json.loads(sys.stdin.readline(65537))
    keys = {name: secrets.token_bytes(32) for name in ("operator", "driver")}
    if setup.get("export_client_credentials") is True:
        # Private test-only handoff to the actual Rust transport client. This
        # file is never part of public evidence or stdout.
        descriptor = os.open(
            directory / "native-client.private.json", os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600
        )
        with os.fdopen(descriptor, "w") as stream:
            json.dump(
                {"peer_uid": os.geteuid(), "keys": {k: v.hex() for k, v in keys.items()}}, stream
            )
    bootstrap = {
        "schema_version": "engram.swarm-demo/gateway-bootstrap.v1",
        "private_dir": str(directory),
        "credentials": [
            {"name": name, "role": name.upper(), "actor_id": setup[name], "secret_hex": key.hex()}
            for name, key in keys.items()
        ],
    }
    read_fd, write_fd = os.pipe()
    # The native child receives neither the caller's database URLs nor provider credentials.
    environment = {
        name: os.environ[name]
        for name in ("PATH", "LANG", "LC_ALL", "TMPDIR")
        if name in os.environ
    }
    environment.update(
        PYTHONPATH=f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}", PYTHONDONTWRITEBYTECODE="1"
    )
    capture = None
    (directory / "observations").mkdir()
    with (
        (directory / "gateway.stdout").open("wb") as stdout,
        (directory / "gateway.stderr").open("wb") as stderr,
    ):
        command = [
            sys.executable,
            "-B",
            "-m",
            "engram_swarm.sim.transport",
            "--bootstrap-fd",
            str(read_fd),
        ]
        host = subprocess.Popen(
            command, pass_fds=(read_fd,), env=environment, stdout=stdout, stderr=stderr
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
                write_json(
                    directory / "hello.json",
                    {
                        "boot_id": owner.boot_id.hex(),
                        "monotonic_ns": owner.hello.gateway_monotonic_ns,
                    },
                )
                print(
                    json.dumps(
                        {
                            "boot_id": owner.boot_id.hex(),
                            "monotonic_ns": owner.hello.gateway_monotonic_ns,
                            "metadata": metadata,
                        }
                    ),
                    flush=True,
                )
            for line in sys.stdin:
                request = json.loads(line)
                if request["operation"] == "stop":
                    break
                if request["operation"] == "initialize":
                    config = wire.GatewayInitialize.FromString(Path(request["path"]).read_bytes())
                    with client("operator") as owner:
                        reply = owner.request("initialize", config)
                        assert reply.WhichOneof("result") == "ready", reply
                    # Passive initial settling happens before the owner's first
                    # lease clock observation; no active command is paused.
                    time.sleep(0.5)
                    with client("driver") as driver:
                        reply = driver.request(
                            "observe",
                            wire.GatewayObserve(robot_ids=[config.skills[0].binding.robot_id]),
                        )
                        assert reply.WhichOneof("result") == "observations", reply
                        initial = next(
                            o
                            for o in reply.observations.observations
                            if o.WhichOneof("reading") == "odometry"
                        )
                        (directory / "initial-odometry.pb").write_bytes(
                            initial.SerializeToString(deterministic=True)
                        )
                    print(json.dumps({"ready": True}), flush=True)
                elif request["operation"] == "clock":
                    with client("driver") as driver:
                        reply = driver.request(
                            "observe",
                            wire.GatewayObserve(robot_ids=[config.skills[0].binding.robot_id]),
                        )
                        assert reply.WhichOneof("result") == "observations", reply
                        value = {
                            "monotonic_ns": reply.gateway_monotonic_ns,
                            "tick": reply.observations.observations[0].sample_time.tick,
                        }
                        with (directory / "clock-observations.jsonl").open("a") as clocks:
                            clocks.write(json.dumps(value) + "\n")
                        print(json.dumps(value), flush=True)
                elif request["operation"] == "execute":
                    assert capture is None, "one original command per deterministic qualification"
                    command = wire.SkillCommand.FromString(Path(request["path"]).read_bytes())
                    capture = Capture(directory, client, command, initial)
                    capture.wait_terminal()
                    value = capture.snapshot()
                    write_json(directory / "capture.json", value)
                    print(json.dumps(value), flush=True)
                elif request["operation"] == "window":
                    value = capture.snapshot()
                    write_json(directory / "verification-window.json", value)
                    print(json.dumps(value), flush=True)
                else:
                    raise ValueError("unknown qualification operation")
        finally:
            try:
                if capture is not None:
                    capture.close()
            finally:
                if host.poll() is None:
                    host.terminate()
                try:
                    host.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    host.kill()
                    host.wait(timeout=5)
                    raise
                finally:
                    write_json(directory / "gateway-process.json", {"exit_code": host.returncode})
            assert host.returncode == 0


if __name__ == "__main__":
    main()

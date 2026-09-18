"""Authenticated standalone freeze/capture; no canonical or dispatch authority."""

from contextlib import contextmanager
import base64
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import struct
import tempfile
import threading
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical, uuid7
from engram_swarm.sim.gateway_state import NativeOwner
from engram_swarm.sim.world import World
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.gateway import test_checkpoint_storage as storage
from tests.swarm.manipulation import test_gateway as manipulation
from tests.swarm.composition import test_service_gateway as service


class GatewayFreezeTests(unittest.TestCase):
    def freeze(self, host, config):
        request = wire.GatewayFreeze(
            checkpoint_id=uuid7().bytes,
            configuration_sha256=hashlib.sha256(canonical(config)).digest(),
            expected_generation=config.coordinator_generation,
        )
        with host.client() as operator:
            reply = operator.request("freeze", request)
        self.assertEqual(reply.WhichOneof("result"), "frozen_cut", str(reply))
        return request, reply.frozen_cut

    @contextmanager
    def completed(
        self,
        configure=storage.NativeCheckpointStorageTests.configuration,
        make_command=storage.NativeCheckpointStorageTests.command,
        timeout=12,
    ):
        with tempfile.TemporaryDirectory(prefix="sw-freeze-") as temporary:
            directory = Path(temporary).resolve()
            host = NativeHost(str(directory))
            try:
                with host.client() as operator:
                    config = configure(host)
                    reply = operator.request("initialize", config)
                    self.assertEqual(reply.WhichOneof("result"), "ready", str(reply))
                    command = make_command(host, operator)
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                            "result"
                        ),
                        "grant",
                    )
                with host.client("driver") as driver:
                    self.assertEqual(
                        driver.request("execute", command).WhichOneof("result"), "reports"
                    )
                    deadline = time.monotonic() + timeout
                    while True:
                        reply = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                        )
                        self.assertEqual(reply.WhichOneof("result"), "reports", str(reply))
                        report = reply.reports.reports[-1]
                        if report.phase == wire.ADAPTER_PHASE_COMPLETED:
                            break
                        self.assertIn(
                            report.phase,
                            (wire.ADAPTER_PHASE_ACCEPTED, wire.ADAPTER_PHASE_STARTED),
                            str(report),
                        )
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.04)
                    original = canonical(reply.reports)
                yield host, config, command, report, original
            finally:
                host.stop()

    def test_freeze_keeps_original_effect_and_exact_identity_retry(self):
        with self.completed() as (host, config, command, terminal, original):
            # Standalone capture is later than the original effect checkpoint.
            time.sleep(0.15)
            request = wire.GatewayFreeze(
                checkpoint_id=uuid7().bytes,
                configuration_sha256=hashlib.sha256(canonical(config)).digest(),
                expected_generation=config.coordinator_generation,
            )
            with host.client() as operator:
                reply = operator.request("freeze", request)
                self.assertEqual(reply.WhichOneof("result"), "frozen_cut", str(reply))
                cut = reply.frozen_cut
                self.assertTrue(reply.status.dispatch_fault)
                self.assertGreater(cut.time.tick, terminal.time.tick)
                self.assertEqual(cut.checkpoint_id, request.checkpoint_id)
                self.assertEqual(cut.original_boot_id, operator.boot_id)
                self.assertEqual(cut.configuration_sha256, request.configuration_sha256)
                self.assertEqual(cut.report_cursor, terminal.report_cursor)
                self.assertEqual(len(cut.reports), 1)
                self.assertEqual(cut.reports[0].execution_id, command.execution_id)
                self.assertEqual(cut.reports[0].report_cursor, terminal.report_cursor)
                self.assertEqual(
                    cut.reports[0].report_sha256, hashlib.sha256(canonical(terminal)).digest()
                )
                time.sleep(0.15)
                retried = operator.request("freeze", request)
                self.assertEqual(canonical(retried.frozen_cut), canonical(cut))
                self.assertEqual(retried.status.time, cut.time)
            with host.client("driver") as driver:
                reply = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                )
                self.assertEqual(canonical(reply.reports), original)
                self.assertEqual(reply.status.time, cut.time)
                refused = driver.request("execute", command)
                self.assertEqual(refused.error.reason, "RESTORE_FROZEN")
            raw = (host.directory / "checkpoints" / (cut.cut_sha256.hex() + ".bin")).read_bytes()
            self.assertEqual(hashlib.sha256(raw).digest(), cut.cut_sha256)
            self.assertEqual(raw[:8], b"EGSWFR02")

    def assert_new_boot(self, host, config, command, original, frozen_wait=0.15):
        request, cut = self.freeze(host, config)
        time.sleep(frozen_wait)
        with host.client("presentation") as client:
            before = client.request("presentation", wire.GatewayPresentation()).presentation
        path = host.directory / "trusted-config.pb"
        path.write_bytes(canonical(config))
        path.chmod(0o600)
        host.process.kill()
        host.stop()
        (host.directory / "gateway.sock").unlink()
        database = (host.directory / "gateway.sqlite3").read_bytes()
        try:
            resumed = NativeHost(
                str(host.directory),
                actor_ids=host.actor_ids,
                native_args=(
                    "--restore-cut-sha256",
                    cut.cut_sha256.hex(),
                    "--restore-initialize",
                    str(path),
                    "--configuration-sha256",
                    request.configuration_sha256.hex(),
                ),
            )
        except Exception:
            retained = os.environ.get("ENGRAM_SWARM_PRIVATE_FAILURE_DIR")
            if retained:
                shutil.copytree(host.directory, retained)
            raise
        try:
            with resumed.client() as operator:
                self.assertNotEqual(operator.boot_id, cut.original_boot_id)
                reply = operator.request("freeze", request)
                self.assertEqual(reply.WhichOneof("result"), "frozen_cut", str(reply))
                self.assertEqual(canonical(reply.frozen_cut), canonical(cut))
                self.assertEqual(reply.status.time, cut.time)
                changed = wire.GatewayFreeze()
                changed.CopyFrom(request)
                changed.checkpoint_id = uuid7().bytes
                self.assertEqual(
                    operator.request("freeze", changed).error.reason, "FREEZE_IDENTITY_CONFLICT"
                )
            with resumed.client("driver") as driver:
                reply = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                )
                self.assertEqual(canonical(reply.reports), original)
                self.assertEqual(reply.status.time, cut.time)
                self.assertEqual(driver.request("execute", command).error.reason, "RESTORE_FROZEN")
                for operation, payload in (
                    ("cancel", wire.GatewayCancel(execution_id=command.execution_id)),
                    ("observe", wire.GatewayObserve(robot_ids=[command.robot_id])),
                ):
                    self.assertEqual(
                        driver.request(operation, payload).error.reason, "RESTORE_FROZEN"
                    )
            with resumed.client("presentation") as client:
                time.sleep(0.15)
                after = client.request("presentation", wire.GatewayPresentation())
                self.assertEqual(canonical(after.presentation), canonical(before))
                self.assertTrue(after.status.dispatch_fault)
        finally:
            resumed.stop()
        self.assertEqual((host.directory / "gateway.sqlite3").read_bytes(), database)

    def test_standalone_cut_reopens_readonly_under_new_transport_boot(self):
        with self.completed() as (host, config, command, _, original):
            self.assert_new_boot(host, config, command, original)

    def test_held_cargo_standalone_capture_preserves_original_pickup(self):
        def pickup(host, operator):
            command = host.command("A1", operator.boot_id, 60_000_000_000)
            command.schema_version = "engram.swarm-demo/command.v3"
            return command

        with self.completed(manipulation.configuration, pickup, 70) as state:
            host, config, command, _, original = state
            self.assert_new_boot(host, config, command, original)

    def test_active_motion_does_not_expire_or_advance_after_freeze(self):
        with tempfile.TemporaryDirectory(prefix="sw-freeze-active-") as directory:
            host = NativeHost(directory)
            try:
                config = host.configuration()
                with host.client() as operator:
                    self.assertEqual(
                        operator.request("initialize", config).WhichOneof("result"), "ready"
                    )
                    command = host.command("C1", operator.boot_id, 1_000_000_000)
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                            "result"
                        ),
                        "grant",
                    )
                with host.client("driver") as driver:
                    reply = driver.request("execute", command)
                    self.assertEqual(reply.WhichOneof("result"), "reports", str(reply))
                    deadline = time.monotonic() + 0.5
                    while reply.reports.reports[-1].phase == wire.ADAPTER_PHASE_ACCEPTED:
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.02)
                        reply = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                        )
                    self.assertEqual(reply.reports.reports[-1].phase, wire.ADAPTER_PHASE_STARTED)
                    original = canonical(reply.reports)
                self.assert_new_boot(host, config, command, original, frozen_wait=1.2)
            finally:
                host.stop()

    def test_active_service_standalone_capture_without_terminal_effect(self):
        with tempfile.TemporaryDirectory(prefix="sw-freeze-service-") as directory:
            host = NativeHost(directory)
            try:
                config = service.configuration(host)
                with host.client() as operator:
                    ready = operator.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    command = service.command(host, operator.boot_id)
                    granted = operator.request("grant", wire.GatewayGrant(command=command))
                    self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                with host.client("driver") as driver:
                    self.assertEqual(
                        driver.request("execute", command).WhichOneof("result"), "reports"
                    )
                    deadline = time.monotonic() + 180
                    while True:
                        reply = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                        )
                        self.assertEqual(reply.WhichOneof("result"), "reports", str(reply))
                        self.assertEqual(
                            reply.reports.reports[-1].phase, wire.ADAPTER_PHASE_STARTED
                        )
                        if reply.status.time.tick >= 20000:
                            break
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.05)
                    original = canonical(reply.reports)
                self.assert_new_boot(host, config, command, original)
                path = next((host.directory / "checkpoints").glob("*.bin"))
                raw = path.read_bytes()
                size, _ = struct.unpack("!QQ", raw[8:24])
                native = raw[24 + size :]
                self.assertEqual(native[:8], b"EGSWCON2")
                native_size = struct.unpack("!QQQ", native[8:32])[0]
                runtime = dict(json.loads(native[32 : 32 + native_size])["runtime"]["value"])
                phase = runtime["mobile_service"]["value"]["phase"]
                self.assertNotIn(phase, ("COMPLETED", "UNKNOWN"))
                print(
                    "standalone active service", phase, "tick", reply.status.time.tick, flush=True
                )
            finally:
                host.stop()

    def test_role_binding_and_pending_transition_refuse_before_capture(self):
        with self.completed() as (host, config, _, _, _):
            request = wire.GatewayFreeze(
                checkpoint_id=uuid7().bytes,
                configuration_sha256=hashlib.sha256(canonical(config)).digest(),
                expected_generation=config.coordinator_generation,
            )
            with host.client("driver") as driver:
                reply = driver.request("freeze", request)
                self.assertEqual(reply.error.reason, "ROLE_METHOD_DENIED")
                self.assertFalse(reply.status.dispatch_fault)
            with host.client() as operator:
                for field, value in (
                    ("configuration_sha256", b"x" * 32),
                    ("expected_generation", config.coordinator_generation + 1),
                    ("checkpoint_id", b"bad"),
                ):
                    with self.subTest(field=field):
                        changed = wire.GatewayFreeze()
                        changed.CopyFrom(request)
                        setattr(changed, field, value)
                        reply = operator.request("freeze", changed)
                        self.assertEqual(reply.WhichOneof("result"), "error")
                        self.assertFalse(reply.status.dispatch_fault)
                barrier = wire.GatewayGenerationTransition(
                    transition_id=uuid7().bytes,
                    configuration_sha256=request.configuration_sha256,
                    expected_generation=1,
                    next_generation=2,
                    phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                )
                reply = operator.request("generation_transition", barrier)
                self.assertEqual(reply.WhichOneof("result"), "generation", str(reply))
                refused = operator.request("freeze", request)
                self.assertEqual(refused.error.reason, "FREEZE_BINDING")
                # BEGIN stays its original authority barrier, not a physics freeze.
                time.sleep(0.15)
                repeated = operator.request("generation_transition", barrier)
                self.assertEqual(repeated.WhichOneof("result"), "generation", str(repeated))
                self.assertGreater(repeated.status.time.tick, refused.status.time.tick)

    def test_queued_shutdown_cannot_be_lost_to_freeze(self):
        entered, release = threading.Event(), threading.Event()
        advance = World.advance

        def pause_after_real_step(world, ticks):
            result = advance(world, ticks)
            entered.set()
            self.assertTrue(release.wait(5))
            return result

        with tempfile.TemporaryDirectory(prefix="sw-freeze-stop-") as directory:
            owner = NativeOwner(Path(directory).resolve(), uuid7().bytes, time.monotonic_ns)
            actor = uuid7().bytes
            config = NativeHost.configuration(SimpleNamespace())
            try:
                with patch.object(World, "advance", pause_after_real_step):
                    ready = owner.submit(
                        "OPERATOR", actor, wire.GatewayFrame(initialize=config)
                    ).result(5)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    self.assertTrue(entered.wait(5))
                    shutdown = owner.submit(
                        "OPERATOR", actor, wire.GatewayFrame(shutdown=wire.GatewayShutdown())
                    )
                    frozen = owner.submit(
                        "OPERATOR",
                        actor,
                        wire.GatewayFrame(
                            freeze=wire.GatewayFreeze(
                                checkpoint_id=uuid7().bytes,
                                configuration_sha256=hashlib.sha256(canonical(config)).digest(),
                                expected_generation=1,
                            )
                        ),
                    )
                    release.set()
                    self.assertEqual(shutdown.result(5).WhichOneof("result"), "ack")
                    self.assertEqual(frozen.result(5).error.reason, "HOST_SHUTTING_DOWN")
                owner.thread.join(5)
                self.assertFalse(owner.frozen)
                self.assertTrue(owner.shutdown_recorded)
                self.assertEqual(list((Path(directory) / "checkpoints").iterdir()), [])
            finally:
                release.set()
                owner.close()

    def test_capture_storage_failure_retains_frozen_failed_identity(self):
        with tempfile.TemporaryDirectory(prefix="sw-freeze-full-") as temporary:
            directory = Path(temporary).resolve()
            checkpoints = directory / "checkpoints"
            checkpoints.mkdir(mode=0o700)
            full = checkpoints / "retained-capacity.bin"
            with full.open("wb") as stream:
                stream.truncate(512 * 1024 * 1024)
            full.chmod(0o600)
            host = NativeHost(str(directory))
            try:
                with host.client() as operator:
                    config = storage.NativeCheckpointStorageTests.configuration(host)
                    ready = operator.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    request = wire.GatewayFreeze(
                        checkpoint_id=uuid7().bytes,
                        configuration_sha256=ready.ready.configuration_sha256,
                        expected_generation=config.coordinator_generation,
                    )
                    reply = operator.request("freeze", request)
                    self.assertEqual(reply.error.reason, "FREEZE_CAPTURE_UNAVAILABLE")
                    self.assertTrue(reply.status.dispatch_fault)
                    time.sleep(0.15)
                    repeated = operator.request("freeze", request)
                    self.assertEqual(repeated.error.reason, reply.error.reason)
                    self.assertEqual(repeated.status.time, reply.status.time)
                    command = storage.NativeCheckpointStorageTests.command(host, operator)
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=command)).error.reason,
                        "RESTORE_FROZEN",
                    )
                self.assertEqual(list(checkpoints.iterdir()), [full])
            finally:
                host.stop()

    def test_standalone_corrupt_source_boot_report_set_and_database_changes_refuse(self):
        with self.completed() as (host, config, command, terminal, _):
            request, cut = self.freeze(host, config)
            path = host.directory / "trusted-config.pb"
            path.write_bytes(canonical(config))
            path.chmod(0o600)
            host.process.kill()
            host.stop()
            (host.directory / "gateway.sock").unlink()
            for fault in ("corrupt", "source", "boot", "reports", "orphan", "database-ahead"):
                with (
                    self.subTest(fault=fault),
                    tempfile.TemporaryDirectory(prefix="sw-fr-bad-") as temporary,
                ):
                    directory = Path(temporary).resolve()
                    shutil.copytree(host.directory, directory, dirs_exist_ok=True)
                    digest = cut.cut_sha256
                    artifact = directory / "checkpoints" / (digest.hex() + ".bin")
                    raw = artifact.read_bytes()
                    if fault == "corrupt":
                        artifact.write_bytes(raw[:-1] + bytes([raw[-1] ^ 1]))
                    elif fault in {"source", "boot", "reports"}:
                        size, native_size = struct.unpack("!QQ", raw[8:24])
                        manifest = json.loads(raw[24 : 24 + size])
                        if fault == "source":
                            manifest["implementation"]["source_sha256"]["world.py"] = "0" * 64
                        else:
                            changed = wire.GatewayFrozenCut.FromString(
                                base64.b64decode(manifest["frozen_cut"])
                            )
                            if fault == "boot":
                                changed.original_boot_id = uuid7().bytes
                                manifest["boot_id"] = changed.original_boot_id.hex()
                            else:
                                changed.ClearField("reports")
                            manifest["frozen_cut"] = base64.b64encode(canonical(changed)).decode()
                        metadata = json.dumps(
                            manifest, sort_keys=True, separators=(",", ":")
                        ).encode()
                        replaced = (
                            raw[:8]
                            + struct.pack("!QQ", len(metadata), native_size)
                            + metadata
                            + raw[24 + size :]
                        )
                        digest = hashlib.sha256(replaced).digest()
                        artifact = artifact.with_name(digest.hex() + ".bin")
                        artifact.write_bytes(replaced)
                        artifact.chmod(0o600)
                    else:
                        with sqlite3.connect(directory / "gateway.sqlite3") as db:
                            if fault == "orphan":
                                db.execute(
                                    "DELETE FROM reports WHERE cursor=?", (terminal.report_cursor,)
                                )
                            else:
                                db.execute(
                                    "INSERT INTO reports(execution,bytes) VALUES(?,?)",
                                    (command.execution_id, canonical(terminal)),
                                )
                    before = (directory / "gateway.sqlite3").read_bytes()
                    started = None
                    try:
                        with self.assertRaisesRegex(AssertionError, "host exited 1"):
                            started = NativeHost(
                                str(directory),
                                actor_ids=host.actor_ids,
                                native_args=(
                                    "--restore-cut-sha256",
                                    digest.hex(),
                                    "--restore-initialize",
                                    str(directory / "trusted-config.pb"),
                                    "--configuration-sha256",
                                    request.configuration_sha256.hex(),
                                ),
                            )
                    finally:
                        if started is not None:
                            started.stop()
                    self.assertEqual((directory / "gateway.sqlite3").read_bytes(), before)

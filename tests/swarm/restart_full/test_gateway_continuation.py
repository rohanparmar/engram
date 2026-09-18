"""Actual private native export and frozen restart; no replacement effect authority."""

from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import struct
import tempfile
import time
import unittest
from unittest.mock import patch
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical
from engram_swarm.sim.gateway_wire import uuid7
from engram_swarm.sim.gateway_state import NativeOwner
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.gateway import test_checkpoint_storage as storage
from tests.swarm.manipulation import test_gateway as manipulation
from tests.swarm.composition import test_service_gateway as service


class GatewayContinuationTests(unittest.TestCase):
    def test_oversized_journal_refuses_before_loading_configuration_or_identifiers(self):
        with self.captured() as (original, config, _, terminal, _):
            for table, columns in (
                ("configuration", ("bytes",)),
                ("grants", ("actor",)),
                ("configuration", ("boot", "bytes")),
            ):
                with (
                    self.subTest(table=table, columns=columns),
                    tempfile.TemporaryDirectory(prefix="sw-size-") as directory,
                ):
                    directory = Path(directory).resolve()
                    shutil.copytree(original, directory, dirs_exist_ok=True)
                    database = directory / "gateway.sqlite3"
                    limit = 64 * 1024 * 1024 // len(columns)
                    connect = sqlite3.connect
                    with connect(database) as db:
                        for column in columns:
                            db.execute(f"UPDATE {table} SET {column}=zeroblob(?)", (limit + 1,))
                    loaded = []

                    def observe_rows(_, row):
                        loaded.extend(
                            len(cell)
                            for cell in row
                            if isinstance(cell, (str, bytes)) and len(cell) > limit
                        )
                        return row

                    def observed_connection(*args, **kwargs):
                        db = connect(*args, **kwargs)
                        db.row_factory = observe_rows
                        return db

                    with patch(
                        "engram_swarm.sim.gateway_state.sqlite3.connect", observed_connection
                    ):
                        with self.assertRaisesRegex(RuntimeError, "NATIVE_OWNER_START_FAILED"):
                            NativeOwner(
                                directory,
                                uuid7().bytes,
                                time.monotonic_ns,
                                restore=(config, terminal.effect_checkpoint_sha256),
                            )
                    self.assertEqual(loaded, [], "oversized retained bytes materialized")

    @contextmanager
    def captured(
        self,
        configure=storage.NativeCheckpointStorageTests.configuration,
        make_command=storage.NativeCheckpointStorageTests.command,
        timeout=12,
    ):
        with tempfile.TemporaryDirectory(prefix="sw-frozen-") as directory:
            directory = Path(directory).resolve()
            host = NativeHost(str(directory), native_args=("--continuation-cuts",))
            try:
                with host.client() as operator:
                    config = configure(host)
                    self.assertEqual(
                        operator.request("initialize", config).WhichOneof("result"), "ready"
                    )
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
                        terminal = reply.reports.reports[-1]
                        if terminal.phase == wire.ADAPTER_PHASE_COMPLETED:
                            break
                        self.assertNotIn(
                            terminal.phase,
                            (
                                wire.ADAPTER_PHASE_FAILED,
                                wire.ADAPTER_PHASE_UNKNOWN,
                                wire.ADAPTER_PHASE_STOPPED,
                            ),
                            str(terminal),
                        )
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.04)
                    original = canonical(reply.reports)
                config_path = directory / "trusted-config.pb"
                config_path.write_bytes(canonical(config))
                config_path.chmod(0o600)
                digest = terminal.effect_checkpoint_sha256.hex()
                self.assertTrue(digest)
                host.process.kill()
                host.stop()
                (directory / "gateway.sock").unlink()
                yield directory, config, command, terminal, original
            except Exception:
                retained = os.environ.get("ENGRAM_SWARM_PRIVATE_FAILURE_DIR")
                if retained:
                    shutil.copytree(directory, retained)
                raise
            finally:
                host.stop()

    @staticmethod
    def reopen(directory, config, digest):
        return NativeHost(
            str(directory),
            native_args=(
                "--restore-cut-sha256",
                digest,
                "--restore-initialize",
                str(directory / "trusted-config.pb"),
                "--configuration-sha256",
                hashlib.sha256(canonical(config)).hexdigest(),
            ),
        )

    def assert_frozen(self, directory, config, command, terminal, original, executions=None):
        executions = executions or [command.execution_id]
        database_before = (directory / "gateway.sqlite3").read_bytes()
        host = self.reopen(directory, config, terminal.effect_checkpoint_sha256.hex())
        try:
            with host.client("driver") as driver:
                self.assertNotEqual(driver.boot_id, command.lease.gateway_boot_id)
                reply = driver.request("reconcile", wire.GatewayReconcile(execution_ids=executions))
                self.assertEqual(canonical(reply.reports), original)
                self.assertTrue(reply.status.dispatch_fault)
                self.assertEqual(reply.status.time.tick, terminal.time.tick)
                time.sleep(0.15)
                repeated = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=executions)
                )
                self.assertEqual(repeated.status.time, reply.status.time)
                for operation, request in (
                    ("execute", command),
                    ("cancel", wire.GatewayCancel(execution_id=command.execution_id)),
                    ("observe", wire.GatewayObserve(robot_ids=[command.robot_id])),
                ):
                    self.assertEqual(
                        driver.request(operation, request).error.reason, "RESTORE_FROZEN"
                    )
            with host.client() as operator:
                for operation, request in (
                    ("grant", wire.GatewayGrant(command=command)),
                    (
                        "revoke",
                        wire.GatewayRevoke(lease_ids=[command.lease.lease_id], reason="TEST"),
                    ),
                    ("generation_transition", wire.GatewayGenerationTransition()),
                ):
                    self.assertEqual(
                        operator.request(operation, request).error.reason, "RESTORE_FROZEN"
                    )
            with host.client("presentation") as viewer:
                first = viewer.request("presentation", wire.GatewayPresentation())
                time.sleep(0.1)
                second = viewer.request("presentation", wire.GatewayPresentation())
                self.assertEqual(canonical(first.presentation), canonical(second.presentation))
                self.assertEqual(first.presentation.time.tick, terminal.time.tick)
            with sqlite3.connect(directory / "gateway.sqlite3", timeout=0) as other:
                with self.assertRaisesRegex(sqlite3.OperationalError, "locked"):
                    other.execute("UPDATE grants SET revoked='CONCURRENT_WRITE'")
                    other.commit()
                other.rollback()
        finally:
            host.stop()
        self.assertEqual((directory / "gateway.sqlite3").read_bytes(), database_before)

    def test_exact_terminal_cut_reopens_frozen_with_original_reports(self):
        with self.captured() as state:
            self.assert_frozen(*state)

    def test_held_cargo_reopens_frozen_at_original_completed_pickup(self):
        def pickup(host, operator):
            command = host.command("A1", operator.boot_id, 60_000_000_000)
            command.schema_version = "engram.swarm-demo/command.v3"
            return command

        with self.captured(manipulation.configuration, pickup, 70) as state:
            self.assert_frozen(*state)

    def test_completed_mobile_exchange_reopens_frozen_with_original_pack_state(self):
        with self.captured(
            service.configuration,
            lambda host, operator: service.command(host, operator.boot_id),
            590,
        ) as state:
            self.assert_frozen(*state)

    def test_mid_service_cut_preserves_original_started_effect_without_resubmission(self):
        with tempfile.TemporaryDirectory(prefix="sw-service-frozen-") as directory:
            directory = Path(directory).resolve()
            host = NativeHost(str(directory), native_args=("--continuation-cuts",))
            try:
                config = service.configuration(host)
                rule = config.skills.add()
                rule.binding.CopyFrom(config.skills[0].binding)
                binding = rule.binding
                binding.ClearField("service")
                binding.task_name = "park-c2"
                binding.robot_id = host.robots["C2"]
                binding.max_duration_ticks = 5000
                binding.max_speed_m_s = 0.15
                binding.request.CopyFrom(
                    wire.SkillRequest(navigate=wire.Navigate(destination_zone="park-c2"))
                )
                binding.target_pose.CopyFrom(wire.Pose(x_m=-3, qw=1))
                binding.ClearField("binding_sha256")
                binding.binding_sha256 = hashlib.sha256(canonical(binding)).digest()
                rule.resources[:] = sorted(
                    ["task.park-c2", "zone.park-c2", f"robot.{UUID(bytes=binding.robot_id)}"]
                )
                with host.client() as operator:
                    ready = operator.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    exchange = service.command(host, operator.boot_id)
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=exchange)).WhichOneof(
                            "result"
                        ),
                        "grant",
                    )
                with host.client("driver") as driver:
                    self.assertEqual(
                        driver.request("execute", exchange).WhichOneof("result"), "reports"
                    )
                    deadline = time.monotonic() + 180
                    while True:
                        reply = driver.request(
                            "reconcile",
                            wire.GatewayReconcile(execution_ids=[exchange.execution_id]),
                        )
                        self.assertEqual(reply.WhichOneof("result"), "reports", str(reply))
                        self.assertIn(
                            reply.reports.reports[-1].phase,
                            (wire.ADAPTER_PHASE_ACCEPTED, wire.ADAPTER_PHASE_STARTED),
                        )
                        if reply.status.time.tick >= 20000:
                            break
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.05)
                with host.client() as operator:
                    park = host.command("C2", operator.boot_id, 30_000_000_000)
                    park.schema_version = "engram.swarm-demo/command.v6"
                    park.participants.add(
                        robot_id=park.robot_id,
                        actor_id=uuid7().bytes,
                        robot_revision=2,
                        resource_fence=2,
                        manifest_activation_generation=1,
                        manifest_sha256=binding.manifest_sha256,
                    )
                    granted = operator.request("grant", wire.GatewayGrant(command=park))
                    self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                with host.client("driver") as driver:
                    self.assertEqual(
                        driver.request("execute", park).WhichOneof("result"), "reports"
                    )
                    deadline = time.monotonic() + 12
                    while True:
                        reply = driver.request(
                            "reconcile",
                            wire.GatewayReconcile(
                                execution_ids=[exchange.execution_id, park.execution_id]
                            ),
                        )
                        terminal = reply.reports.reports[-1]
                        if (
                            terminal.execution_id == park.execution_id
                            and terminal.phase == wire.ADAPTER_PHASE_COMPLETED
                        ):
                            break
                        self.assertNotIn(
                            terminal.phase, (wire.ADAPTER_PHASE_FAILED, wire.ADAPTER_PHASE_UNKNOWN)
                        )
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.04)
                    original = canonical(reply.reports)
                path = directory / "trusted-config.pb"
                path.write_bytes(canonical(config))
                path.chmod(0o600)
                host.process.kill()
                host.stop()
                (directory / "gateway.sock").unlink()
                cut = (
                    directory / "checkpoints" / (terminal.effect_checkpoint_sha256.hex() + ".bin")
                ).read_bytes()
                outer_size, _ = struct.unpack("!QQ", cut[8:24])
                native = cut[24 + outer_size :]
                self.assertEqual(native[:8], b"EGSWCON2")
                native_size = struct.unpack("!QQQ", native[8:32])[0]
                runtime = dict(json.loads(native[32 : 32 + native_size])["runtime"]["value"])
                phase = runtime["mobile_service"]["value"]["phase"]
                self.assertNotIn(phase, ("COMPLETED", "UNKNOWN"))
                print("actual frozen service phase", phase, "tick", terminal.time.tick, flush=True)
                self.assert_frozen(
                    directory,
                    config,
                    park,
                    terminal,
                    original,
                    [exchange.execution_id, park.execution_id],
                )
            finally:
                host.stop()

    def test_corrupt_source_orphan_and_database_ahead_refuse_without_mutation(self):
        with self.captured() as (original_dir, config, command, terminal, original):
            self.assert_frozen(original_dir, config, command, terminal, original)
            for fault in (
                "corrupt",
                "source",
                "descriptor",
                "orphan",
                "grant-ahead",
                "report-ahead",
                "sequence-ahead",
                "oversized",
            ):
                with (
                    self.subTest(fault=fault),
                    tempfile.TemporaryDirectory(prefix="sw-refuse-") as directory,
                ):
                    directory = Path(directory).resolve()
                    shutil.copytree(original_dir, directory, dirs_exist_ok=True)
                    socket = directory / "gateway.sock"
                    if socket.exists():
                        socket.unlink()
                    digest = terminal.effect_checkpoint_sha256.hex()
                    path = directory / "checkpoints" / (digest + ".bin")
                    if fault == "corrupt":
                        raw = bytearray(path.read_bytes())
                        raw[-1] ^= 1
                        path.write_bytes(raw)
                    elif fault in {"source", "descriptor"}:
                        raw = path.read_bytes()
                        size, native_size = struct.unpack("!QQ", raw[8:24])
                        manifest = json.loads(raw[24 : 24 + size])
                        if fault == "source":
                            manifest["implementation"]["source_sha256"]["world.py"] = "0" * 64
                        else:
                            manifest["wire_descriptor_sha256"] = "0" * 64
                        metadata = json.dumps(
                            manifest, sort_keys=True, separators=(",", ":")
                        ).encode()
                        changed = (
                            raw[:8]
                            + struct.pack("!QQ", len(metadata), native_size)
                            + metadata
                            + raw[24 + size :]
                        )
                        digest = hashlib.sha256(changed).hexdigest()
                        target = path.with_name(digest + ".bin")
                        target.write_bytes(changed)
                        target.chmod(0o600)
                        altered = wire.AdapterReport()
                        altered.CopyFrom(terminal)
                        altered.effect_checkpoint_sha256 = bytes.fromhex(digest)
                        with sqlite3.connect(directory / "gateway.sqlite3") as db:
                            db.execute(
                                "UPDATE reports SET bytes=? WHERE cursor=?",
                                (canonical(altered), terminal.report_cursor),
                            )
                    else:
                        with sqlite3.connect(directory / "gateway.sqlite3") as db:
                            if fault == "orphan":
                                db.execute(
                                    "DELETE FROM reports WHERE cursor=?", (terminal.report_cursor,)
                                )
                            elif fault == "grant-ahead":
                                db.execute("UPDATE grants SET revoked='AFTER_CUT'")
                            elif fault == "oversized":
                                db.execute(
                                    "UPDATE grants SET command=zeroblob(?)", (64 * 1024 * 1024 + 1,)
                                )
                            elif fault == "sequence-ahead":
                                db.execute(
                                    "UPDATE sqlite_sequence SET seq=seq+1 WHERE name='reports'"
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
                            started = self.reopen(directory, config, digest)
                    finally:
                        if started is not None:
                            started.stop()
                    self.assertFalse((directory / "gateway.sock").exists())
                    self.assertEqual((directory / "gateway.sqlite3").read_bytes(), before)

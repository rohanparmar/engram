"""Actual authenticated resting restore; synthetic operator commit, no LIVE claim."""

from contextlib import contextmanager
import hashlib
import sqlite3
import tempfile
import time
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical, uuid7
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.gateway import test_checkpoint_storage as storage
from tests.swarm.restart_full import test_gateway_freeze as freezing
from tests.swarm.manipulation import test_gateway as manipulation
from tests.swarm.composition import test_service_gateway as service


class GatewayRestoreTests(unittest.TestCase):
    @contextmanager
    def replacement(self, initial=None):
        helper = freezing.GatewayFreezeTests()
        with initial or helper.completed() as (host, config, command, terminal, original):
            request, cut = helper.freeze(host, config)
            path = host.directory / "trusted-config.pb"
            path.write_bytes(canonical(config))
            path.chmod(0o600)
            host.process.kill()
            host.stop()
            (host.directory / "gateway.sock").unlink()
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
            resumed.config, resumed.robots = config, host.robots
            try:
                with resumed.client() as operator:
                    binding = wire.SimulationRestoreBinding(
                        schema_version="engram.swarm-demo/resting-restore.v1",
                        transition_id=uuid7().bytes,
                        scope=config.scope,
                        frozen_cut=cut,
                        seal_sha256=b"S" * 32,
                        canonical_mission_sequence=12,
                        canonical_watermark_sha256=b"W" * 32,
                        expected_generation=1,
                        next_generation=2,
                        replacement_boot_id=operator.boot_id,
                        execution_profile_sha256=b"P" * 32,
                        expected_policy_epoch=1,
                        next_policy_epoch=2,
                        replacement_policy_sha256=b"B" * 32,
                        source_policy_sha256=b"A" * 32,
                        authority_epoch=config.policy_epoch,
                    )
                yield resumed, binding, command, original
            finally:
                resumed.stop()

    def test_prepare_stays_frozen_activate_allows_only_fresh_authority_and_reseals(self):
        with self.replacement() as (host, binding, old_command, original):
            prepare = wire.GatewayRestoreTransition(
                binding=binding,
                phase=wire.GATEWAY_RESTORE_PHASE_PREPARE,
            )
            with host.client() as operator, host.client("driver") as driver:
                prepared = operator.request("restore_transition", prepare)
                self.assertEqual(prepared.WhichOneof("result"), "restored", str(prepared))
                self.assertTrue(prepared.restored.dispatch_blocked)
                self.assertTrue(prepared.status.dispatch_fault)
                self.assertEqual(
                    prepared.restored.binding_sha256, hashlib.sha256(canonical(binding)).digest()
                )
                time.sleep(0.1)
                retry = operator.request("restore_transition", prepare)
                self.assertEqual(retry.restored, prepared.restored)
                self.assertEqual(retry.status.time, binding.frozen_cut.time)
                self.assertEqual(
                    driver.request("execute", old_command).error.reason, "RESTORE_FROZEN"
                )
                activate = wire.GatewayRestoreTransition(
                    binding=binding,
                    phase=wire.GATEWAY_RESTORE_PHASE_ACTIVATE,
                    canonical_commit_event_id=uuid7().bytes,
                    canonical_commit_event_sha256=b"C" * 32,
                )
                activated = operator.request("restore_transition", activate)
                self.assertEqual(activated.WhichOneof("result"), "restored", str(activated))
                self.assertFalse(activated.restored.dispatch_blocked)
                self.assertFalse(activated.status.dispatch_fault)
                self.assertEqual(activated.restored.phase, wire.GATEWAY_RESTORE_PHASE_ACTIVATE)
                self.assertEqual(
                    operator.request("restore_transition", prepare).restored, activated.restored
                )
                self.assertEqual(
                    operator.request("restore_transition", activate).restored, activated.restored
                )
                historical = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[old_command.execution_id])
                )
                self.assertEqual(canonical(historical.reports), original)
                fresh = storage.NativeCheckpointStorageTests.command(host, operator)
                self.assertEqual(
                    operator.request("grant", wire.GatewayGrant(command=fresh)).WhichOneof(
                        "result"
                    ),
                    "error",
                )
                fresh.lease.coordinator_generation = 2
                granted = operator.request("grant", wire.GatewayGrant(command=fresh))
                self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                self.assertEqual(driver.request("execute", fresh).WhichOneof("result"), "reports")
                deadline = time.monotonic() + 12
                while True:
                    result = driver.request(
                        "reconcile", wire.GatewayReconcile(execution_ids=[fresh.execution_id])
                    )
                    report = result.reports.reports[-1]
                    if report.phase == wire.ADAPTER_PHASE_COMPLETED:
                        break
                    self.assertIn(
                        report.phase,
                        (wire.ADAPTER_PHASE_ACCEPTED, wire.ADAPTER_PHASE_STARTED),
                        str(result),
                    )
                    self.assertLess(time.monotonic(), deadline)
                    time.sleep(0.04)
                self.assertEqual(report.gateway_boot_id, binding.replacement_boot_id)
                self.assertGreater(report.time.tick, binding.frozen_cut.time.tick)
                sealed = operator.request(
                    "freeze",
                    wire.GatewayFreeze(
                        checkpoint_id=uuid7().bytes,
                        configuration_sha256=binding.frozen_cut.configuration_sha256,
                        expected_generation=2,
                    ),
                )
                self.assertEqual(sealed.WhichOneof("result"), "frozen_cut", str(sealed))
                self.assertEqual(sealed.frozen_cut.original_boot_id, binding.replacement_boot_id)
                self.assertEqual(len(sealed.frozen_cut.reports), 2)
                historical = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[old_command.execution_id])
                )
                self.assertEqual(canonical(historical.reports), original)

            # The new standalone seal must reopen on a third real process with
            # both original-A and fresh-B reports, without retagging either.
            host.process.kill()
            host.stop()
            (host.directory / "gateway.sock").unlink()
            third = NativeHost(
                str(host.directory),
                actor_ids=host.actor_ids,
                native_args=(
                    "--restore-cut-sha256",
                    sealed.frozen_cut.cut_sha256.hex(),
                    "--restore-initialize",
                    str(host.directory / "trusted-config.pb"),
                    "--configuration-sha256",
                    binding.frozen_cut.configuration_sha256.hex(),
                ),
            )
            try:
                with third.client("driver") as driver:
                    history = driver.request(
                        "reconcile", wire.GatewayReconcile(execution_ids=[old_command.execution_id])
                    )
                    self.assertEqual(canonical(history.reports), original)
                    new_history = driver.request(
                        "reconcile", wire.GatewayReconcile(execution_ids=[fresh.execution_id])
                    )
                    self.assertEqual(canonical(new_history.reports), canonical(result.reports))
                    self.assertTrue(new_history.status.dispatch_fault)
                    self.assertEqual(new_history.status.time, sealed.frozen_cut.time)
            finally:
                third.stop()

    def test_wrong_role_cut_boot_generation_authority_and_changed_retry_refuse(self):
        with self.replacement() as (host, binding, _, _):
            prepare = wire.GatewayRestoreTransition(
                binding=binding, phase=wire.GATEWAY_RESTORE_PHASE_PREPARE
            )
            with host.client("driver") as driver, host.client("presentation") as viewer:
                for client in (driver, viewer):
                    self.assertEqual(
                        client.request("restore_transition", prepare).error.reason,
                        "ROLE_METHOD_DENIED",
                    )
            with host.client() as operator:
                for fault in (
                    "boot",
                    "scope",
                    "cut",
                    "clock",
                    "reports",
                    "generation",
                    "authority",
                ):
                    with self.subTest(fault=fault):
                        bad = wire.GatewayRestoreTransition.FromString(canonical(prepare))
                        if fault == "boot":
                            bad.binding.replacement_boot_id = binding.frozen_cut.original_boot_id
                        elif fault == "scope":
                            bad.binding.scope.mission_id = uuid7().bytes
                        elif fault == "cut":
                            bad.binding.frozen_cut.cut_sha256 = b"X" * 32
                        elif fault == "clock":
                            bad.binding.frozen_cut.time.tick += 1
                        elif fault == "reports":
                            bad.binding.frozen_cut.ClearField("reports")
                        elif fault == "generation":
                            bad.binding.expected_generation, bad.binding.next_generation = 2, 3
                        else:
                            bad.binding.authority_epoch += 1
                        rejected = operator.request("restore_transition", bad)
                        self.assertEqual(rejected.WhichOneof("result"), "error", str(rejected))
                        self.assertTrue(rejected.status.dispatch_fault)
                        self.assertEqual(rejected.status.time, binding.frozen_cut.time)
                activate = wire.GatewayRestoreTransition(
                    binding=binding,
                    phase=wire.GATEWAY_RESTORE_PHASE_ACTIVATE,
                    canonical_commit_event_id=uuid7().bytes,
                    canonical_commit_event_sha256=b"C" * 32,
                )
                self.assertEqual(
                    operator.request("restore_transition", activate).error.reason,
                    "RESTORE_PREPARE_REQUIRED",
                )
                self.assertEqual(
                    operator.request("restore_transition", prepare).WhichOneof("result"), "restored"
                )
                changed = wire.GatewayRestoreTransition.FromString(canonical(prepare))
                changed.binding.seal_sha256 = b"X" * 32
                self.assertEqual(
                    operator.request("restore_transition", changed).error.reason,
                    "RESTORE_TRANSITION_CONFLICT",
                )
                self.assertEqual(
                    operator.request("restore_transition", activate).WhichOneof("result"),
                    "restored",
                )
                activate.canonical_commit_event_id = uuid7().bytes
                self.assertEqual(
                    operator.request("restore_transition", activate).error.reason,
                    "RESTORE_TRANSITION_CONFLICT",
                )

    def test_native_crash_after_prepare_cannot_reuse_original_cut_or_pending_boot(self):
        with self.replacement() as (host, binding, _, _):
            with host.client() as operator:
                prepared = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding, phase=wire.GATEWAY_RESTORE_PHASE_PREPARE
                    ),
                )
                self.assertEqual(prepared.WhichOneof("result"), "restored", str(prepared))
            host.process.kill()
            host.stop()
            (host.directory / "gateway.sock").unlink()
            database = (host.directory / "gateway.sqlite3").read_bytes()
            with self.assertRaisesRegex(AssertionError, "host exited 1"):
                NativeHost(
                    str(host.directory),
                    actor_ids=host.actor_ids,
                    native_args=(
                        "--restore-cut-sha256",
                        binding.frozen_cut.cut_sha256.hex(),
                        "--restore-initialize",
                        str(host.directory / "trusted-config.pb"),
                        "--configuration-sha256",
                        binding.frozen_cut.configuration_sha256.hex(),
                    ),
                )
            self.assertEqual((host.directory / "gateway.sqlite3").read_bytes(), database)

    def test_missing_sealed_native_cut_refuses_prepare_and_stays_frozen(self):
        with self.replacement() as (host, binding, _, _):
            path = host.directory / "checkpoints" / (binding.frozen_cut.cut_sha256.hex() + ".bin")
            path.unlink()
            with host.client() as operator:
                reply = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding,
                        phase=wire.GATEWAY_RESTORE_PHASE_PREPARE,
                    ),
                )
                self.assertEqual(reply.WhichOneof("result"), "error", str(reply))
                self.assertTrue(reply.status.dispatch_fault)
                self.assertEqual(reply.status.time, binding.frozen_cut.time)

    def test_changed_database_between_prepare_and_activate_cannot_open_dispatch(self):
        with self.replacement() as (host, binding, _, _):
            with host.client() as operator:
                prepared = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding, phase=wire.GATEWAY_RESTORE_PHASE_PREPARE
                    ),
                )
                self.assertEqual(prepared.WhichOneof("result"), "restored", str(prepared))
                changed = False
                try:
                    with sqlite3.connect(
                        host.directory / "gateway.sqlite3", timeout=0.05
                    ) as external:
                        external.execute(
                            "UPDATE configuration SET boot=? WHERE singleton=1", (uuid7().bytes,)
                        )
                    changed = True
                except sqlite3.OperationalError:
                    pass
                reply = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding,
                        phase=wire.GATEWAY_RESTORE_PHASE_ACTIVATE,
                        canonical_commit_event_id=uuid7().bytes,
                        canonical_commit_event_sha256=b"C" * 32,
                    ),
                )
                if changed:
                    self.assertEqual(reply.WhichOneof("result"), "error", str(reply))
                    self.assertTrue(reply.status.dispatch_fault)
                    self.assertEqual(reply.status.time, binding.frozen_cut.time)
                else:
                    self.assertEqual(reply.WhichOneof("result"), "restored", str(reply))

    def test_added_database_trigger_cannot_rewrite_history_during_activation(self):
        with self.replacement() as (host, binding, _, _):
            with host.client() as operator:
                prepared = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding, phase=wire.GATEWAY_RESTORE_PHASE_PREPARE
                    ),
                )
                self.assertEqual(prepared.WhichOneof("result"), "restored", str(prepared))
                with sqlite3.connect(host.directory / "gateway.sqlite3") as external:
                    external.execute(
                        "CREATE TRIGGER changed_history AFTER UPDATE ON configuration "
                        "BEGIN UPDATE reports SET bytes=x'00'; END"
                    )
                reply = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding,
                        phase=wire.GATEWAY_RESTORE_PHASE_ACTIVATE,
                        canonical_commit_event_id=uuid7().bytes,
                        canonical_commit_event_sha256=b"C" * 32,
                    ),
                )
                self.assertEqual(reply.WhichOneof("result"), "error", str(reply))
                self.assertTrue(reply.status.dispatch_fault)

    @contextmanager
    def active(self, kind):
        with tempfile.TemporaryDirectory(prefix="sw-restore-active-") as directory:
            host = NativeHost(directory)
            try:
                config = service.configuration(host) if kind == "service" else host.configuration()
                with host.client() as operator:
                    self.assertEqual(
                        operator.request("initialize", config).WhichOneof("result"), "ready"
                    )
                    command = (
                        service.command(host, operator.boot_id)
                        if kind == "service"
                        else host.command("C1", operator.boot_id)
                    )
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                            "result"
                        ),
                        "grant",
                    )
                with host.client("driver") as driver:
                    result = driver.request("execute", command)
                    self.assertEqual(result.WhichOneof("result"), "reports", str(result))
                yield host, config, command, None, canonical(result.reports)
            finally:
                host.stop()

    def test_active_motion_and_service_cuts_remain_readonly(self):
        for kind in ("motion", "service"):
            with (
                self.subTest(kind=kind),
                self.replacement(self.active(kind)) as (host, binding, _, _),
            ):
                with host.client() as operator:
                    reply = operator.request(
                        "restore_transition",
                        wire.GatewayRestoreTransition(
                            binding=binding, phase=wire.GATEWAY_RESTORE_PHASE_PREPARE
                        ),
                    )
                    self.assertEqual(reply.error.reason, "RESTORE_RESTING_REQUIRED", str(reply))
                    self.assertTrue(reply.status.dispatch_fault)
                    self.assertEqual(reply.status.time, binding.frozen_cut.time)

    def test_completed_pickup_with_held_cargo_does_not_gain_dispatch(self):
        def pickup(host, operator):
            command = host.command("A1", operator.boot_id, 60_000_000_000)
            command.schema_version = "engram.swarm-demo/command.v3"
            return command

        initial = freezing.GatewayFreezeTests().completed(manipulation.configuration, pickup, 70)
        with self.replacement(initial) as (host, binding, _, _):
            with host.client() as operator:
                reply = operator.request(
                    "restore_transition",
                    wire.GatewayRestoreTransition(
                        binding=binding, phase=wire.GATEWAY_RESTORE_PHASE_PREPARE
                    ),
                )
                self.assertEqual(reply.error.reason, "RESTORE_RESTING_REQUIRED", str(reply))
                self.assertTrue(reply.status.dispatch_fault)

"""Operator generation barrier through actual authenticated native transport."""

from contextlib import ExitStack
import tempfile
import time
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import uuid7
from tests.swarm.gateway.test_transport import NativeHost


class GenerationTransitionTest(unittest.TestCase):
    def test_begin_blocks_unaccepted_old_grant_before_any_control(self):
        with tempfile.TemporaryDirectory(prefix="swarm-generation-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as operator, ExitStack() as clients:
                    ready = operator.request("initialize", host.configuration())
                    driver = clients.enter_context(host.client("driver"))
                    command = host.command("C1", operator.boot_id)
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                            "result"
                        ),
                        "grant",
                    )
                    transition = wire.GatewayGenerationTransition(
                        transition_id=uuid7().bytes,
                        configuration_sha256=ready.ready.configuration_sha256,
                        expected_generation=1,
                        next_generation=2,
                        phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                    )
                    denied = driver.request("generation_transition", transition)
                    self.assertEqual(denied.error.reason, "ROLE_METHOD_DENIED")
                    begun = operator.request("generation_transition", transition)
                    self.assertEqual(begun.WhichOneof("result"), "generation", begun)
                    self.assertEqual(begun.generation.current_generation, 1)
                    self.assertTrue(begun.generation.dispatch_blocked)
                    self.assertTrue(begun.status.dispatch_fault)
                    self.assertEqual(len(begun.generation.required_reconciliation), 0)
                    refused = driver.request("execute", command)
                    self.assertEqual(refused.error.reason, "GENERATION_TRANSITION_PENDING")
                    history = driver.request(
                        "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                    )
                    self.assertEqual(history.error.reason, "EXECUTION_NOT_ACCEPTED")
                    repeat = operator.request("generation_transition", transition)
                    self.assertEqual(repeat.generation, begun.generation)
            finally:
                host.stop()

    def test_invalid_binding_never_installs_a_barrier(self):
        with tempfile.TemporaryDirectory(prefix="swarm-generation-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as operator:
                    ready = operator.request("initialize", host.configuration())
                    valid = wire.GatewayGenerationTransition(
                        transition_id=uuid7().bytes,
                        configuration_sha256=ready.ready.configuration_sha256,
                        expected_generation=1,
                        next_generation=2,
                        phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                    )
                    for changes in (
                        {"configuration_sha256": bytes(32)},
                        {"expected_generation": 0},
                        {"expected_generation": (1 << 64) - 1, "next_generation": 0},
                        {"next_generation": 3},
                        {"phase": wire.GATEWAY_GENERATION_PHASE_UNSPECIFIED},
                        {"phase": wire.GATEWAY_GENERATION_PHASE_ACTIVATE},
                    ):
                        with self.subTest(changes=changes):
                            invalid = wire.GatewayGenerationTransition()
                            invalid.CopyFrom(valid)
                            for name, value in changes.items():
                                setattr(invalid, name, value)
                            refused = operator.request("generation_transition", invalid)
                            self.assertEqual(refused.WhichOneof("result"), "error", refused)
                            self.assertFalse(refused.status.dispatch_fault)
                    begun = operator.request("generation_transition", valid)
                    self.assertEqual(begun.WhichOneof("result"), "generation", begun)
                    changed = wire.GatewayGenerationTransition()
                    changed.CopyFrom(valid)
                    changed.expected_generation = 2
                    changed.next_generation = 3
                    refused = operator.request("generation_transition", changed)
                    self.assertEqual(refused.error.reason, "GENERATION_TRANSITION_CONFLICT")
                    self.assertTrue(refused.status.dispatch_fault)
            finally:
                host.stop()

    def test_changed_reports_and_missing_cut_keep_activation_closed(self):
        with tempfile.TemporaryDirectory(prefix="swarm-generation-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as operator, ExitStack() as clients:
                    ready = operator.request("initialize", host.configuration())
                    driver = clients.enter_context(host.client("driver"))
                    command = host.command("C1", operator.boot_id)
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                            "result"
                        ),
                        "grant",
                    )
                    self.assertEqual(
                        driver.request("execute", command).WhichOneof("result"), "reports"
                    )
                    transition = wire.GatewayGenerationTransition(
                        transition_id=uuid7().bytes,
                        configuration_sha256=ready.ready.configuration_sha256,
                        expected_generation=1,
                        next_generation=2,
                        phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                    )
                    begun = operator.request("generation_transition", transition)
                    self.assertEqual(begun.WhichOneof("result"), "generation", begun)
                    stale = wire.GatewayGenerationTransition()
                    stale.CopyFrom(transition)
                    stale.phase = wire.GATEWAY_GENERATION_PHASE_ACTIVATE
                    stale.reconciled.extend(begun.generation.required_reconciliation)
                    driver.request("cancel", wire.GatewayCancel(execution_id=command.execution_id))
                    deadline = time.monotonic() + 3
                    while True:
                        history = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                        )
                        self.assertEqual(history.WhichOneof("result"), "reports", history)
                        terminal = history.reports.reports[-1]
                        if terminal.phase == wire.ADAPTER_PHASE_STOPPED:
                            break
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.04)
                    refused = operator.request("generation_transition", stale)
                    self.assertEqual(refused.error.reason, "GENERATION_RECONCILIATION_CHANGED")
                    current = operator.request("generation_transition", transition)
                    stale.ClearField("reconciled")
                    stale.reconciled.extend(current.generation.required_reconciliation)
                    self.assertEqual(stale.reconciled[0].report_cursor, terminal.report_cursor)
                    checkpoint = (
                        host.directory
                        / "checkpoints"
                        / (terminal.effect_checkpoint_sha256.hex() + ".bin")
                    )
                    checkpoint.rename(checkpoint.with_suffix(".retained-negative"))
                    denied = operator.request("generation_transition", stale)
                    self.assertEqual(denied.error.reason, "CHECKPOINT_UNAVAILABLE")
                    pending = operator.request("generation_transition", transition)
                    self.assertEqual(pending.generation.current_generation, 1)
                    self.assertTrue(pending.generation.dispatch_blocked)
                    self.assertTrue(pending.status.dispatch_fault)
                    original = driver.request("execute", command)
                    self.assertEqual(original.reports.reports[-1].phase, wire.ADAPTER_PHASE_UNKNOWN)
                    self.assertEqual(
                        original.reports.reports[-1].error.reason, "CHECKPOINT_UNAVAILABLE"
                    )
            finally:
                host.stop()

    def test_activate_requires_complete_current_reports_and_never_revives_old_grant(self):
        with tempfile.TemporaryDirectory(prefix="swarm-generation-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as operator, ExitStack() as clients:
                    ready = operator.request("initialize", host.configuration())
                    driver = clients.enter_context(host.client("driver"))
                    accepted = host.command("C1", operator.boot_id)
                    unused = host.command("C2", operator.boot_id)
                    for command in (accepted, unused):
                        self.assertEqual(
                            operator.request(
                                "grant", wire.GatewayGrant(command=command)
                            ).WhichOneof("result"),
                            "grant",
                        )
                    self.assertEqual(
                        driver.request("execute", accepted).WhichOneof("result"), "reports"
                    )
                    transition = wire.GatewayGenerationTransition(
                        transition_id=uuid7().bytes,
                        configuration_sha256=ready.ready.configuration_sha256,
                        expected_generation=1,
                        next_generation=2,
                        phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                    )
                    begun = operator.request("generation_transition", transition)
                    self.assertEqual(begun.WhichOneof("result"), "generation", begun)
                    required = begun.generation.required_reconciliation
                    self.assertEqual([r.execution_id for r in required], [accepted.execution_id])
                    transition.phase = wire.GATEWAY_GENERATION_PHASE_ACTIVATE
                    incomplete = operator.request("generation_transition", transition)
                    self.assertEqual(incomplete.error.reason, "GENERATION_RECONCILIATION_CHANGED")
                    transition.reconciled.extend(required)
                    corrupted = wire.GatewayGenerationTransition()
                    corrupted.CopyFrom(transition)
                    corrupted.reconciled[0].report_sha256 = bytes(32)
                    refused = operator.request("generation_transition", corrupted)
                    self.assertEqual(refused.error.reason, "GENERATION_RECONCILIATION_CHANGED")
                    activated = operator.request("generation_transition", transition)
                    self.assertEqual(activated.WhichOneof("result"), "generation", activated)
                    self.assertEqual(activated.generation.current_generation, 2)
                    self.assertFalse(activated.generation.dispatch_blocked)
                    self.assertFalse(activated.status.dispatch_fault)
                    self.assertEqual(
                        activated.status.configuration_sha256, ready.ready.configuration_sha256
                    )
                    self.assertGreaterEqual(activated.status.time.tick, begun.status.time.tick)
                    self.assertEqual(
                        driver.request("execute", unused).error.reason, "STALE_AUTHORITY"
                    )
                    fresh = host.command("C2", operator.boot_id)
                    fresh.lease.coordinator_generation = 2
                    granted = operator.request("grant", wire.GatewayGrant(command=fresh))
                    self.assertEqual(granted.WhichOneof("result"), "grant", granted)
                    started = driver.request("execute", fresh)
                    self.assertEqual(started.WhichOneof("result"), "reports", started)
                    original = driver.request("execute", accepted)
                    self.assertEqual(original.WhichOneof("result"), "reports", original)
                    self.assertEqual(
                        sum(
                            r.phase == wire.ADAPTER_PHASE_ACCEPTED for r in original.reports.reports
                        ),
                        1,
                    )
                    retried = operator.request("generation_transition", transition)
                    self.assertEqual(retried.generation.current_generation, 2)
                    self.assertFalse(retried.generation.dispatch_blocked)
                    self.assertEqual(
                        operator.request("generation_transition", corrupted).error.reason,
                        "GENERATION_TRANSITION_CONFLICT",
                    )
                    deadline = time.monotonic() + 10
                    while True:
                        original = driver.request("execute", accepted)
                        self.assertEqual(original.WhichOneof("result"), "reports", original)
                        latest = original.reports.reports[-1]
                        if latest.phase == wire.ADAPTER_PHASE_STOPPED:
                            break
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.04)
                    self.assertEqual(latest.error.reason, "LEASE_EXPIRED")
                    self.assertGreaterEqual(
                        latest.produced_monotonic_ns, accepted.lease.expires_monotonic_ns
                    )
                    self.assertEqual(
                        sum(
                            r.phase == wire.ADAPTER_PHASE_ACCEPTED for r in original.reports.reports
                        ),
                        1,
                    )
            finally:
                host.stop()

    def test_pending_barrier_survives_native_crash_without_inventing_a_restored_world(self):
        with tempfile.TemporaryDirectory(prefix="swarm-generation-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as operator:
                    configuration = host.configuration()
                    ready = operator.request("initialize", configuration)
                    old_boot = operator.boot_id
                    transition = wire.GatewayGenerationTransition(
                        transition_id=uuid7().bytes,
                        configuration_sha256=ready.ready.configuration_sha256,
                        expected_generation=1,
                        next_generation=2,
                        phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                    )
                    begun = operator.request("generation_transition", transition)
                    self.assertEqual(begun.WhichOneof("result"), "generation", begun)
                    transition.phase = wire.GATEWAY_GENERATION_PHASE_ACTIVATE
                    completed = operator.request("generation_transition", transition)
                    self.assertEqual(completed.generation.current_generation, 2)
                    previous = wire.GatewayGenerationTransition()
                    previous.CopyFrom(transition)
                    transition.transition_id = uuid7().bytes
                    transition.expected_generation = 2
                    transition.next_generation = 3
                    transition.phase = wire.GATEWAY_GENERATION_PHASE_BEGIN
                    pending = operator.request("generation_transition", transition)
                    self.assertTrue(pending.generation.dispatch_blocked)
                    old_retry = operator.request("generation_transition", previous)
                    self.assertEqual(old_retry.generation.current_generation, 2)
                    self.assertTrue(old_retry.generation.dispatch_blocked)
                actor_ids = host.actor_ids
                host.process.kill()
                host.process.communicate(timeout=5)
                self.assertEqual(host.process.returncode, -9)
                (host.directory / "gateway.sock").unlink()  # Only the killed owned test socket.
                host = NativeHost(directory, actor_ids=actor_ids)
                with host.client() as operator:
                    self.assertNotEqual(operator.boot_id, old_boot)
                    retained = operator.request("generation_transition", transition)
                    self.assertEqual(retained.WhichOneof("result"), "generation", retained)
                    self.assertEqual(retained.generation.current_generation, 2)
                    self.assertTrue(retained.generation.dispatch_blocked)
                    self.assertFalse(retained.HasField("status"))
                    self.assertEqual(
                        operator.request("initialize", configuration).error.reason,
                        "RESTORE_REQUIRED",
                    )
                    transition.phase = wire.GATEWAY_GENERATION_PHASE_ACTIVATE
                    refused = operator.request("generation_transition", transition)
                    self.assertEqual(refused.error.reason, "INITIALIZE_REQUIRED")
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

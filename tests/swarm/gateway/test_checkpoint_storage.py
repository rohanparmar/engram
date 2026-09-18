"""Bounded private cut storage through the same CAS interface used by the gateway."""

import hashlib
from pathlib import Path
import tempfile
import unittest

from engram_swarm.sim import World
from engram_swarm.sim.gateway_checkpoint import (
    MAX_CUT_BYTES,
    atomic_cas,
    encode_cut,
    read_cut,
)


class CheckpointStorageTests(unittest.TestCase):
    def test_actual_native_cut_compresses_and_retains_exact_legacy_bytes(self):
        native = World("checkpoint-storage-fixture")
        native.advance(25)
        cut = native.checkpoint_state()
        raw = encode_cut(cut, {"fixture": "private synthetic cut"}, {})
        stored = encode_cut(cut, {"fixture": "private synthetic cut"}, {}, compressed=True)
        self.assertEqual(raw[:8], b"EGSWCUT1")
        self.assertEqual(stored[:8], b"EGSWGZ02")
        self.assertLess(len(stored), len(raw) // 2)
        with tempfile.TemporaryDirectory(prefix="sw-cut-storage-") as directory:
            path = Path(directory)
            original = atomic_cas(path, raw, ".bin", MAX_CUT_BYTES)
            compressed = atomic_cas(path, stored, ".bin", MAX_CUT_BYTES)
            self.assertNotEqual(original, compressed)
            self.assertEqual(compressed, hashlib.sha256(stored).digest())
            self.assertEqual(read_cut(path, original), raw)
            self.assertEqual(read_cut(path, compressed), raw)
            self.assertEqual(hashlib.sha256(read_cut(path, compressed)).digest(), original)
            self.assertEqual((path / (original.hex() + ".bin")).read_bytes(), raw)
            self.assertEqual(atomic_cas(path, stored, ".bin", MAX_CUT_BYTES), compressed)

    def test_bounded_decoder_rejects_incomplete_ambiguous_or_corrupt_envelopes(self):
        import gzip
        import struct

        cut = World("checkpoint-hostile-fixture").checkpoint_state()
        raw = encode_cut(cut, {}, {})
        stored = encode_cut(cut, {}, {}, compressed=True)
        prefix = stored[:8]
        digest = stored[16:48]
        malformed = {
            "truncated-envelope": stored[:47],
            "truncated-stream": stored[:-1],
            "trailing-junk": stored + b"junk",
            "multiple-members": stored + gzip.compress(b"second", mtime=0),
            "wrong-original-hash": stored[:16] + b"x" * 32 + stored[48:],
            "short-declared-length": prefix + struct.pack("!Q", len(raw) - 1) + stored[16:],
            "long-declared-length": prefix + struct.pack("!Q", len(raw) + 1) + stored[16:],
            "oversize-declaration": prefix + struct.pack("!Q", MAX_CUT_BYTES + 1) + stored[16:],
            "underdeclared-expansion": prefix
            + struct.pack("!Q", 32)
            + digest
            + gzip.compress(b"x" * 1_000_000, mtime=0),
            "bad-gzip-crc": stored[:-8] + bytes([stored[-8] ^ 1]) + stored[-7:],
            "unknown-version": b"EGSWGZ03" + stored[8:],
            "legacy-truncation": raw[:-1],
            "legacy-trailing-junk": raw + b"junk",
        }
        with tempfile.TemporaryDirectory(prefix="sw-cut-hostile-") as directory:
            for name, blob in malformed.items():
                with self.subTest(name=name):
                    # Rehashing the malformed storage envelope cannot turn its
                    # inner bytes into a valid retained native cut.
                    key = atomic_cas(Path(directory), blob, ".bin", MAX_CUT_BYTES)
                    with self.assertRaises(OSError):
                        read_cut(Path(directory), key)

    def test_stored_cas_tampering_is_not_hidden_by_valid_compressed_content(self):
        cut = World("checkpoint-cas-fixture").checkpoint_state()
        first = encode_cut(cut, {"original": True}, {}, compressed=True)
        changed = encode_cut(cut, {"original": False}, {}, compressed=True)
        with tempfile.TemporaryDirectory(prefix="sw-cut-tamper-") as directory:
            path = Path(directory)
            key = atomic_cas(path, first, ".bin", MAX_CUT_BYTES)
            (path / (key.hex() + ".bin")).write_bytes(changed)
            with self.assertRaisesRegex(OSError, "ARTIFACT_HASH_MISMATCH"):
                read_cut(path, key)


class NativeCheckpointStorageTests(unittest.TestCase):
    @staticmethod
    def configuration(host):
        from uuid import UUID

        from engram.demo.v1 import swarm_pb2 as wire
        from engram_swarm.sim.gateway_wire import canonical

        config = host.configuration()
        config.execution_profile_version = "engram.swarm-demo/execution-profile.v6"
        config.max_lease_duration_ns = 30_000_000_000
        for rule in config.skills:
            rule.binding.max_duration_ticks = 5000
        rule = config.skills[0]
        rule.binding.request.CopyFrom(
            wire.SkillRequest(navigate=wire.Navigate(destination_zone="park-c1"))
        )
        rule.binding.target_pose.x_m = -3
        rule.resources[:] = sorted(
            [
                f"task.{rule.binding.task_name}",
                f"robot.{UUID(bytes=rule.binding.robot_id)}",
                "zone.park-c1",
            ]
        )
        for rule in config.skills:
            rule.binding.ClearField("binding_sha256")
            rule.binding.binding_sha256 = hashlib.sha256(canonical(rule.binding)).digest()
        return config

    @staticmethod
    def command(host, owner):
        from engram_swarm.sim.gateway_wire import uuid7

        command = host.command("C1", owner.boot_id)
        command.schema_version = "engram.swarm-demo/command.v6"
        command.participants.add(
            robot_id=command.robot_id,
            actor_id=uuid7().bytes,
            robot_revision=2,
            resource_fence=2,
            manifest_activation_generation=1,
            manifest_sha256=host.config.skills[0].binding.manifest_sha256,
        )
        return command

    def terminal(self, host, owner, driver):
        import time

        from engram.demo.v1 import swarm_pb2 as wire

        command = self.command(host, owner)
        grant = owner.request("grant", wire.GatewayGrant(command=command))
        self.assertEqual(grant.WhichOneof("result"), "grant", str(grant))
        accepted = driver.request("execute", command)
        self.assertEqual(accepted.WhichOneof("result"), "reports", str(accepted))
        deadline = time.monotonic() + 3
        while True:
            reply = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
            )
            report = reply.reports.reports[-1]
            if report.phase in {wire.ADAPTER_PHASE_COMPLETED, wire.ADAPTER_PHASE_UNKNOWN}:
                return command, report
            self.assertLess(time.monotonic(), deadline)
            time.sleep(0.04)

    def test_full_profile_terminal_uses_compressed_cut_and_loss_blocks_fresh_authority(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from tests.swarm.gateway.test_transport import NativeHost

        with tempfile.TemporaryDirectory(prefix="sw-cut-native-") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    ready = owner.request("initialize", self.configuration(host))
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    with host.client("driver") as driver:
                        command, report = self.terminal(host, owner, driver)
                        self.assertEqual(report.phase, wire.ADAPTER_PHASE_COMPLETED, str(report))
                        cuts = Path(directory) / "checkpoints"
                        path = cuts / (report.effect_checkpoint_sha256.hex() + ".bin")
                        stored = path.read_bytes()
                        self.assertEqual(stored[:8], b"EGSWGZ02")
                        self.assertEqual(
                            hashlib.sha256(stored).digest(), report.effect_checkpoint_sha256
                        )
                        self.assertEqual(
                            read_cut(cuts, report.effect_checkpoint_sha256)[:8], b"EGSWCUT1"
                        )
                        from engram_swarm.sim.gateway_wire import uuid7

                        transition = wire.GatewayGenerationTransition(
                            transition_id=uuid7().bytes,
                            configuration_sha256=ready.ready.configuration_sha256,
                            expected_generation=1,
                            next_generation=2,
                            phase=wire.GATEWAY_GENERATION_PHASE_BEGIN,
                        )
                        begun = owner.request("generation_transition", transition)
                        self.assertEqual(begun.WhichOneof("result"), "generation", str(begun))
                        transition.phase = wire.GATEWAY_GENERATION_PHASE_ACTIVATE
                        transition.reconciled.extend(begun.generation.required_reconciliation)
                        activated = owner.request("generation_transition", transition)
                        self.assertEqual(
                            activated.WhichOneof("result"), "generation", str(activated)
                        )
                        self.assertEqual(activated.generation.current_generation, 2)
                        self.assertFalse(activated.generation.dispatch_blocked)
                        transition.ClearField("reconciled")
                        transition.transition_id = uuid7().bytes
                        transition.expected_generation = 2
                        transition.next_generation = 3
                        transition.phase = wire.GATEWAY_GENERATION_PHASE_BEGIN
                        begun = owner.request("generation_transition", transition)
                        self.assertEqual(begun.WhichOneof("result"), "generation", str(begun))
                        transition.phase = wire.GATEWAY_GENERATION_PHASE_ACTIVATE
                        transition.reconciled.extend(begun.generation.required_reconciliation)
                        path.rename(path.with_suffix(".retained-negative"))
                        refused = owner.request("generation_transition", transition)
                        self.assertEqual(refused.error.reason, "CHECKPOINT_UNAVAILABLE")
                        self.assertTrue(refused.status.dispatch_fault)
                        reply = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                        )
                        self.assertEqual(
                            reply.reports.reports[-1].phase, wire.ADAPTER_PHASE_UNKNOWN
                        )
                        fresh = self.command(host, owner)
                        self.assertEqual(
                            owner.request("grant", wire.GatewayGrant(command=fresh)).error.reason,
                            "CHECKPOINT_UNAVAILABLE",
                        )
                        self.assertEqual(
                            driver.request("execute", fresh).error.reason, "CHECKPOINT_UNAVAILABLE"
                        )
            finally:
                host.stop()

    def test_existing_stored_capacity_limit_still_refuses_terminal_cut(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from tests.swarm.gateway.test_transport import NativeHost

        with tempfile.TemporaryDirectory(prefix="sw-cut-capacity-") as directory:
            cuts = Path(directory) / "checkpoints"
            cuts.mkdir(mode=0o700)
            # Owned sparse storage-pressure fixture, no fabricated native cut.
            with (cuts / ".capacity-fixture").open("wb") as stream:
                stream.truncate(512 * 1024 * 1024)
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    ready = owner.request("initialize", self.configuration(host))
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    with host.client("driver") as driver:
                        _, report = self.terminal(host, owner, driver)
                        self.assertEqual(report.phase, wire.ADAPTER_PHASE_UNKNOWN)
                        self.assertFalse(report.effect_checkpoint_sha256)
                        self.assertEqual(report.error.reason, "CHECKPOINT_UNAVAILABLE")
            finally:
                host.stop()

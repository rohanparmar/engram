"""Actual owner capture fails closed after publishing CAS but before directory fsync."""

import hashlib
import os
from pathlib import Path
import stat
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_state import NativeOwner
from engram_swarm.sim.gateway_wire import canonical, uuid7
from tests.swarm.gateway.test_transport import NativeHost


class FreezeDurabilityTests(unittest.TestCase):
    def test_published_cut_with_failed_directory_fsync_never_returns_success_or_recaptures(self):
        with tempfile.TemporaryDirectory(prefix="sw-freeze-fsync-") as temporary:
            directory = Path(temporary).resolve()
            owner = NativeOwner(directory, uuid7().bytes, time.monotonic_ns)
            actor = uuid7().bytes

            def request(role, operation, payload):
                return owner.submit(role, actor, wire.GatewayFrame(**{operation: payload})).result(
                    5
                )

            try:
                config = NativeHost.configuration(SimpleNamespace())
                self.assertEqual(
                    request("OPERATOR", "initialize", config).WhichOneof("result"), "ready"
                )
                binding = config.skills[0].binding
                command = wire.SkillCommand(
                    schema_version="engram.swarm-demo/command.v1",
                    scope=config.scope,
                    execution_id=uuid7().bytes,
                    decision_id=uuid7().bytes,
                    robot_id=binding.robot_id,
                    run_epoch=1,
                    scene_sha256=config.scene_sha256,
                    binding_sha256=binding.binding_sha256,
                    intent_sha256=hashlib.sha256(b"declared-fsync-fixture").digest(),
                    lease=wire.Lease(
                        lease_id=uuid7().bytes,
                        gateway_boot_id=owner.boot_id,
                        coordinator_generation=1,
                        assignment_fence=1,
                        policy_epoch=1,
                        expires_monotonic_ns=time.monotonic_ns() + 8_000_000_000,
                        duration_ns=8_000_000_000,
                        resources=config.skills[0].resources,
                    ),
                    request=binding.request,
                    max_duration_ticks=binding.max_duration_ticks,
                    max_speed_m_s=binding.max_speed_m_s,
                    evidence_class="SIMULATED",
                )
                self.assertEqual(
                    request("OPERATOR", "grant", wire.GatewayGrant(command=command)).WhichOneof(
                        "result"
                    ),
                    "grant",
                )
                reply = request("DRIVER", "execute", command)
                self.assertEqual(reply.WhichOneof("result"), "reports", str(reply))
                reconcile = wire.GatewayReconcile(execution_ids=[command.execution_id])
                deadline = time.monotonic() + 1
                while reply.reports.reports[-1].phase == wire.ADAPTER_PHASE_ACCEPTED:
                    self.assertLess(time.monotonic(), deadline)
                    time.sleep(0.02)
                    reply = request("DRIVER", "reconcile", reconcile)
                self.assertEqual(reply.reports.reports[-1].phase, wire.ADAPTER_PHASE_STARTED)
                original = canonical(reply.reports)
                freeze = wire.GatewayFreeze(
                    checkpoint_id=uuid7().bytes,
                    configuration_sha256=hashlib.sha256(canonical(config)).digest(),
                    expected_generation=1,
                )
                fsync = os.fsync
                observed = []

                def fail_published_directory(fd):
                    if stat.S_ISDIR(os.fstat(fd).st_mode):
                        files = list((directory / "checkpoints").glob("*.bin"))
                        self.assertEqual(len(files), 1)
                        data = files[0].read_bytes()
                        self.assertEqual(files[0].stem, hashlib.sha256(data).hexdigest())
                        self.assertEqual(data[:8], b"EGSWFR02")
                        observed.append(files[0].name)
                        raise OSError("INJECTED_CHECKPOINT_DIRECTORY_FSYNC_FAILURE")
                    return fsync(fd)

                with patch(
                    "engram_swarm.sim.gateway_checkpoint.os.fsync", fail_published_directory
                ):
                    failed = request("OPERATOR", "freeze", freeze)
                self.assertEqual(observed, [next((directory / "checkpoints").glob("*.bin")).name])
                self.assertEqual(failed.error.reason, "FREEZE_CAPTURE_UNAVAILABLE")
                self.assertEqual(failed.error.code, wire.ERROR_CODE_UNKNOWN_EFFECT)
                self.assertTrue(failed.status.dispatch_fault)
                time.sleep(0.15)
                with patch(
                    "engram_swarm.sim.gateway_continuation.atomic_cas",
                    side_effect=AssertionError("unexpected recapture"),
                ):
                    retry = request("OPERATOR", "freeze", freeze)
                self.assertEqual(retry.error.reason, "FREEZE_CAPTURE_UNAVAILABLE")
                self.assertEqual(retry.status.time, failed.status.time)
                self.assertEqual(
                    canonical(request("DRIVER", "reconcile", reconcile).reports), original
                )
                self.assertEqual(
                    request("DRIVER", "execute", command).error.reason, "RESTORE_FROZEN"
                )
                self.assertEqual(
                    request(
                        "DRIVER", "observe", wire.GatewayObserve(robot_ids=[command.robot_id])
                    ).error.reason,
                    "RESTORE_FROZEN",
                )
                self.assertEqual(len(list((directory / "checkpoints").iterdir())), 1)
                self.assertIsNone(owner.frozen_cut)
            finally:
                owner.close()

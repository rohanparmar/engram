"""Real authenticated host to named lift, with public joint evidence and retry."""

import hashlib
import tempfile
import time
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import decode_observation_wire
from engram_swarm.sim import World
from tests.swarm.gateway.test_transport import NativeHost, latest_reports
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


class MechanismTransportTests(unittest.TestCase):
    def test_named_lift_is_actuated_once_and_observed_without_claiming_outcome(self):
        with tempfile.TemporaryDirectory(prefix="swarm-lift-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = host.configuration()
                mechanisms = mechanism_profile()
                config.mechanisms_profile_sha256 = bytes.fromhex(mechanisms.sha256)
                config.model_sha256 = bytes.fromhex(
                    World(
                        "model-only",
                        static_scene_mjcf=config.static_scene_mjcf.decode(),
                        static_scene_sha256=config.static_scene_sha256.hex(),
                        mechanisms=mechanisms,
                    ).model_sha256
                )
                rule = config.skills[0]
                rule.binding.request.CopyFrom(
                    wire.SkillRequest(lift=wire.Lift(target_name="travel"))
                )
                rule.binding.binding_sha256 = hashlib.sha256(b"declared-lift-test").digest()
                rule.binding.max_duration_ticks = 4000
                rule.resources[:] = sorted(
                    [name for name in rule.resources if not name.startswith("zone.")]
                    + ["mechanism.C1.lift"]
                )
                with host.client() as owner, host.client("driver") as driver:
                    original = rule.binding.request.lift.target_name
                    rule.binding.request.lift.target_name = "unregistered-height"
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.error.reason, "LIFT_TARGET_NOT_BOUND")
                    self.assertFalse(refused.HasField("status"))
                    rule.binding.request.lift.target_name = original
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready.error))
                    command = host.command("C1", owner.boot_id, duration_ns=30_000_000_000)
                    grant = owner.request("grant", wire.GatewayGrant(command=command))
                    self.assertEqual(grant.WhichOneof("result"), "grant")
                    changed = wire.SkillCommand()
                    changed.CopyFrom(command)
                    changed.request.lift.target_name = "load"
                    refused = driver.request("execute", changed)
                    self.assertEqual(refused.WhichOneof("result"), "error")
                    first = driver.request("execute", command)
                    self.assertEqual(first.WhichOneof("result"), "reports")
                    retry = driver.request("execute", command)
                    self.assertEqual(retry.reports.reports[0].execution_id, command.execution_id)
                    deadline = time.monotonic() + 20
                    while True:
                        reply = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                        )
                        report = latest_reports(reply.reports.reports)[0]
                        if report.phase in (
                            wire.ADAPTER_PHASE_COMPLETED,
                            wire.ADAPTER_PHASE_UNKNOWN,
                            wire.ADAPTER_PHASE_FAILED,
                        ):
                            break
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.1)
                    self.assertEqual(report.phase, wire.ADAPTER_PHASE_COMPLETED, str(report))
                    observed = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=[host.robots["C1"]])
                    )
                    joints = [
                        sample
                        for sample in observed.observations.observations
                        if sample.WhichOneof("reading") == "joints"
                    ]
                    self.assertEqual(len(joints), 1)
                    sample = decode_observation_wire(
                        joints[0].SerializeToString(deterministic=True)
                    )
                    self.assertEqual(sample.execution_id, command.execution_id)
                    self.assertEqual(list(sample.joints.joint_names), ["C1.lift.z"])
                    self.assertAlmostEqual(sample.joints.positions[0], 0.25, delta=0.003)
                    self.assertLess(abs(sample.joints.velocities[0]), 0.02)
                    self.assertEqual(sample.sample_time, observed.status.time)
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

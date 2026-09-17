"""One native world admits existing qualified effects only through opt-in v4."""

import hashlib
import tempfile
import unittest
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.manipulation.test_gateway import configuration


def mixed_configuration(host):
    config = configuration(host)
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v4"
    rule = config.skills.add()
    rule.binding.CopyFrom(config.skills[0].binding)
    binding = rule.binding
    binding.ClearField("manipulation")
    binding.task_name = "lift-c1"
    binding.robot_id = host.robots["C1"]
    binding.max_duration_ticks = 5000
    binding.request.CopyFrom(wire.SkillRequest(lift=wire.Lift(target_name="travel")))
    binding.lift.CopyFrom(
        wire.SimulationLiftQualification(
            joint_name="C1.lift.z",
            target_position_m=0.25,
            position_tolerance_m=0.003,
            stopped_velocity_m_s=0.02,
            max_effort_n=600,
            sensor_name="C1.lift.joints",
            sensor_profile_sha256=config.mechanisms_profile_sha256,
        )
    )
    binding.ClearField("binding_sha256")
    binding.binding_sha256 = hashlib.sha256(binding.SerializeToString(deterministic=True)).digest()
    rule.resources[:] = sorted(
        [
            "task.lift-c1",
            f"robot.{UUID(bytes=binding.robot_id)}",
            "mechanism.C1.lift",
        ]
    )
    return config


class MixedGatewayTests(unittest.TestCase):
    def test_explicit_composition_preserves_per_operation_lease_and_qualification(self):
        with tempfile.TemporaryDirectory(prefix="mixed-gateway-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = mixed_configuration(host)
                with host.client() as owner:
                    config.execution_profile_version = "engram.swarm-demo/execution-profile.v3"
                    self.assertEqual(
                        owner.request("initialize", config).WhichOneof("result"), "error"
                    )
                    config.execution_profile_version = "engram.swarm-demo/execution-profile.v4"
                    lift = config.skills[-1].binding
                    lift.max_duration_ticks = 5001
                    self.assertEqual(
                        owner.request("initialize", config).WhichOneof("result"), "error"
                    )
                    lift.max_duration_ticks = 5000
                    qualification = wire.SimulationLiftQualification()
                    qualification.CopyFrom(lift.lift)
                    lift.ClearField("lift")
                    self.assertEqual(
                        owner.request("initialize", config).WhichOneof("result"), "error"
                    )
                    lift.lift.CopyFrom(qualification)
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    command = host.command("C1", owner.boot_id, 11_000_000_000)
                    denied = owner.request("grant", wire.GatewayGrant(command=command))
                    self.assertEqual(denied.WhichOneof("result"), "error", str(denied))
            finally:
                host.stop()

    def test_pickup_and_lift_overlap_in_one_native_clock(self):
        from tests.swarm.gateway.test_transport import latest_reports

        with tempfile.TemporaryDirectory(prefix="mixed-concurrent-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = mixed_configuration(host)
                with host.client() as owner:
                    self.assertEqual(
                        owner.request("initialize", config).WhichOneof("result"), "ready"
                    )
                    commands = [
                        host.command("A1", owner.boot_id, 60_000_000_000),
                        host.command("C1", owner.boot_id, 10_000_000_000),
                    ]
                    commands[0].schema_version = "engram.swarm-demo/command.v3"
                    for command in commands:
                        self.assertEqual(
                            owner.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                                "result"
                            ),
                            "grant",
                        )
                with host.client("driver") as driver:
                    for command in commands:
                        accepted = driver.request("execute", command)
                        self.assertEqual(accepted.WhichOneof("result"), "reports", str(accepted))
                    reply = driver.request(
                        "reconcile",
                        wire.GatewayReconcile(execution_ids=[c.execution_id for c in commands]),
                    )
                    reports = latest_reports(reply.reports.reports)
                    self.assertEqual(
                        {r.execution_id for r in reports}, {c.execution_id for c in commands}
                    )
                    self.assertTrue(
                        all(
                            r.phase in {wire.ADAPTER_PHASE_ACCEPTED, wire.ADAPTER_PHASE_STARTED}
                            for r in reports
                        )
                    )
                    observed = driver.request(
                        "observe",
                        wire.GatewayObserve(robot_ids=[host.robots["A1"], host.robots["C1"]]),
                    )
                    samples = observed.observations.observations
                    self.assertEqual(
                        {s.robot_id for s in samples}, {host.robots["A1"], host.robots["C1"]}
                    )
                    self.assertEqual(len({s.sample_time.tick for s in samples}), 1)
                    self.assertEqual(
                        {s.execution_id for s in samples if s.execution_id},
                        {c.execution_id for c in commands},
                    )
            finally:
                host.stop()

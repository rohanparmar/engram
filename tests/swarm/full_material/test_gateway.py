"""Native initialization of the complete declared plan; no goal acceptance claim."""

import base64
import hashlib
import math
import tempfile
import time
import unittest
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical, uuid7
from tests.swarm.gateway.test_transport import NativeHost, latest_reports
from tools.swarm.launch import new_identity
from tools.swarm.prepare_construction import prepare_material, manifest_wire, common


def native_material(**options):
    identity = new_identity("full-native-configuration", valid_for_seconds=3600)
    material = prepare_material(identity, **options)
    config = wire.GatewayInitialize.FromString(base64.b64decode(material["native_initialize"]))
    manifests = {}
    for value in material["manifests"]:
        m = manifest_wire.RobotManifest.FromString(base64.b64decode(value["manifest"]))
        artifact = common.ArtifactVersion.FromString(base64.b64decode(value["artifact"]))
        manifests[m.robot_id] = (m.manifest_version, artifact.content_hash)
    tasks = {t["task_name"]: t["resources"] for t in material["tasks"]}
    for raw in material["skills"]:
        b = wire.SimulationSkillBinding.FromString(base64.b64decode(raw))
        b.procedure_sha256 = hashlib.sha256(canonical(b.procedure)).digest()
        b.manifest_version, b.manifest_sha256 = manifests[b.robot_id]
        b.manifest_activation_generation = 1
        resources = set(tasks[b.task_name]) | {
            f"task.{b.task_name}",
            f"robot.{UUID(bytes=b.robot_id)}",
        }
        if b.HasField("cooperative"):
            q = b.cooperative
            q.partner_manifest_version, q.partner_manifest_sha256 = manifests[q.partner_robot_id]
            q.partner_manifest_activation_generation = 1
            resources.add(f"robot.{UUID(bytes=q.partner_robot_id)}")
        if b.HasField("service"):
            q = b.service
            q.recipient_manifest_version, q.recipient_manifest_sha256 = manifests[
                q.recipient_robot_id
            ]
            q.recipient_manifest_activation_generation = 1
            resources.add(f"robot.{UUID(bytes=q.recipient_robot_id)}")
        b.binding_sha256 = hashlib.sha256(canonical(b)).digest()
        config.skills.add(binding=b, resources=sorted(resources))
    return config


def rehash(binding):
    binding.ClearField("binding_sha256")
    binding.binding_sha256 = hashlib.sha256(canonical(binding)).digest()


class FullGatewayTests(unittest.TestCase):
    def test_full_navigation_honors_frozen_heading_and_separate_wall_bound(self):
        config = native_material()
        with tempfile.TemporaryDirectory(prefix="full-nav-", dir="/tmp") as directory:
            host = NativeHost(directory)
            host.config = config
            host.robots = {r.robot_name: r.robot_id for r in config.robots}
            try:
                with host.client() as owner:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    effect = host.command("A1", owner.boot_id, 30_000_000_000)
                    binding = next(
                        r.binding
                        for r in config.skills
                        if r.binding.binding_sha256 == effect.binding_sha256
                    )
                    # The current original-start clearance stage faces north.
                    self.assertAlmostEqual(
                        2 * math.atan2(binding.target_pose.qz, binding.target_pose.qw),
                        math.pi / 2,
                    )
                    effect.schema_version = "engram.swarm-demo/command.v6"
                    effect.stage_name = binding.stage.stage_name
                    effect.participants.add(
                        robot_id=effect.robot_id,
                        actor_id=uuid7().bytes,
                        robot_revision=2,
                        resource_fence=2,
                        manifest_activation_generation=1,
                        manifest_sha256=binding.manifest_sha256,
                    )
                    granted = owner.request("grant", wire.GatewayGrant(command=effect))
                    self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                with host.client("driver") as driver:
                    accepted = driver.request("execute", effect)
                    self.assertEqual(accepted.WhichOneof("result"), "reports", str(accepted))
                    deadline = time.monotonic() + 35
                    while True:
                        reply = driver.request(
                            "reconcile", wire.GatewayReconcile(execution_ids=[effect.execution_id])
                        )
                        report = latest_reports(reply.reports.reports)[0]
                        if report.phase in {
                            wire.ADAPTER_PHASE_COMPLETED,
                            wire.ADAPTER_PHASE_UNKNOWN,
                            wire.ADAPTER_PHASE_FAILED,
                            wire.ADAPTER_PHASE_STOPPED,
                        }:
                            break
                        self.assertLess(time.monotonic(), deadline)
                        time.sleep(0.05)
                    self.assertEqual(report.phase, wire.ADAPTER_PHASE_COMPLETED, str(report))
                    observed = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=[effect.robot_id])
                    )
                    sample = next(
                        s for s in observed.observations.observations if s.HasField("odometry")
                    )
                    pose = sample.odometry.pose
                    self.assertAlmostEqual(pose.x_m, -1.0, delta=0.06)
                    self.assertAlmostEqual(pose.y_m, 5.4, delta=0.06)
                    self.assertAlmostEqual(
                        2 * math.atan2(pose.qz, pose.qw), math.pi / 2, delta=0.06
                    )
            finally:
                host.stop()

    def test_original_full_plan_initializes_only_with_exact_floor_and_inspection_bindings(self):
        config = native_material()
        self.assertEqual(len(config.skills), 739)
        with tempfile.TemporaryDirectory(prefix="full-native-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    floor_binding = next(
                        r.binding
                        for r in config.skills
                        if r.binding.manipulation.support_target_name
                    )
                    floor = floor_binding.manipulation
                    floor.support_target_pose.x_m += 0.1
                    rehash(floor_binding)
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.WhichOneof("result"), "error", str(refused))
                    self.assertEqual(refused.error.reason, "FLOOR_SUPPORT_TARGET_BINDING")
                    floor.support_target_pose.x_m -= 0.1
                    rehash(floor_binding)
                    inspection_binding = next(
                        r.binding for r in config.skills if r.binding.HasField("inspection")
                    )
                    inspection = inspection_binding.inspection
                    inspected_floor = next(
                        p for p in inspection.parts if p.minimum_floor_support_force_n > 0
                    )
                    minimum = inspected_floor.minimum_floor_support_force_n
                    inspected_floor.minimum_floor_support_force_n = 0.01
                    rehash(inspection_binding)
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.WhichOneof("result"), "error", str(refused))
                    self.assertEqual(refused.error.reason, "INSPECTION_FLOOR_SUPPORT")
                    inspected_floor.minimum_floor_support_force_n = minimum
                    rehash(inspection_binding)
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    self.assertFalse(ready.status.dispatch_fault)
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

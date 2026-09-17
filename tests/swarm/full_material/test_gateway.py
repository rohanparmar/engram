"""Native initialization of the complete declared plan; no goal acceptance claim."""

import base64
import hashlib
import tempfile
import unittest
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical
from tests.swarm.gateway.test_transport import NativeHost
from tools.swarm.launch import new_identity
from tools.swarm.prepare_construction import prepare_material, manifest_wire, common


def native_material():
    identity = new_identity("full-native-configuration", valid_for_seconds=3600)
    material = prepare_material(identity)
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


class FullGatewayTests(unittest.TestCase):
    def test_original_full_plan_initializes_only_with_exact_floor_and_inspection_bindings(self):
        config = native_material()
        self.assertEqual(len(config.skills), 560)
        with tempfile.TemporaryDirectory(prefix="full-native-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    floor = next(
                        r.binding.manipulation
                        for r in config.skills
                        if r.binding.manipulation.support_target_name
                    )
                    floor.support_target_pose.x_m += 0.1
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.WhichOneof("result"), "error", str(refused))
                    floor.support_target_pose.x_m -= 0.1
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    self.assertFalse(ready.status.dispatch_fault)
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

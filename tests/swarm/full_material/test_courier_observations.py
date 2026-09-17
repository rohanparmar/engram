"""Actual ambient courier joints remain typed without claiming a lift execution."""

import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import decode_observation_wire
from tests.swarm.full_material.test_gateway import native_material
from tests.swarm.gateway.test_transport import NativeHost


class CourierObservationTests(unittest.TestCase):
    def test_full_couriers_without_lift_bindings_emit_uncorrelated_v2_joints(self):
        config = native_material()
        couriers = {r.robot_name: r.robot_id for r in config.robots if r.robot_name.startswith("C")}
        self.assertEqual(set(couriers), {"C1", "C2", "C3"})
        self.assertFalse(any(r.binding.HasField("lift") for r in config.skills))
        with tempfile.TemporaryDirectory(prefix="full-courier-sensors-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                with host.client("driver") as driver:
                    reply = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=couriers.values())
                    )
                    self.assertEqual(reply.WhichOneof("result"), "observations", str(reply))
                    samples = reply.observations.observations
                    for name, robot in couriers.items():
                        joint = next(s for s in samples if s.sensor_name == f"{name}.lift.joints")
                        self.assertEqual(joint.schema_version, "engram.swarm-demo/observation.v2")
                        decoded = decode_observation_wire(
                            joint.SerializeToString(deterministic=True)
                        )
                        self.assertEqual(decoded.robot_id, robot)
                        self.assertEqual(decoded.execution_id, b"")
                        self.assertEqual(list(decoded.joints.joint_names), [f"{name}.lift.z"])
                        self.assertEqual(
                            decoded.source_profile_sha256, config.mechanisms_profile_sha256
                        )
                        self.assertTrue(decoded.available)
                        odometry = next(s for s in samples if s.sensor_name == f"{name}.odometry")
                        self.assertEqual(
                            odometry.schema_version, "engram.swarm-demo/observation.v1"
                        )
                        self.assertEqual(odometry.sample_time, decoded.sample_time)
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

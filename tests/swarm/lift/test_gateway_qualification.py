"""Real host rejects qualification that differs from its installed detent/profile."""

import hashlib
import tempfile
import unittest
from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim import World
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


class LiftQualificationTests(unittest.TestCase):
    def test_qualified_binding_must_match_native_axis_detent_sensor_and_profile(self):
        with tempfile.TemporaryDirectory(prefix="qualified-lift-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = host.configuration()
                mechanisms = mechanism_profile()
                config.mechanisms_profile_sha256 = bytes.fromhex(mechanisms.sha256)
                config.model_sha256 = bytes.fromhex(
                    World(
                        "qualification",
                        static_scene_mjcf=config.static_scene_mjcf.decode(),
                        static_scene_sha256=config.static_scene_sha256.hex(),
                        mechanisms=mechanisms,
                    ).model_sha256
                )
                binding = config.skills[0].binding
                binding.request.CopyFrom(wire.SkillRequest(lift=wire.Lift(target_name="travel")))
                binding.ClearField("target_pose")
                binding.max_speed_m_s = 0.1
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
                binding.binding_sha256 = hashlib.sha256(b"qualified-native-test").digest()
                config.skills[0].resources[:] = sorted(
                    [name for name in config.skills[0].resources if not name.startswith("zone.")]
                    + ["mechanism.C1.lift"]
                )
                with host.client() as owner:
                    for field, value in (
                        ("joint_name", "C2.lift.z"),
                        ("target_position_m", 0.5),
                        ("sensor_name", "C2.lift.joints"),
                        ("sensor_profile_sha256", bytes(32)),
                        ("max_effort_n", 601.0),
                        ("stopped_velocity_m_s", 0.03),
                    ):
                        original = getattr(binding.lift, field)
                        setattr(binding.lift, field, value)
                        reply = owner.request("initialize", config)
                        self.assertEqual(reply.WhichOneof("result"), "error", field)
                        self.assertFalse(reply.HasField("status"))
                        setattr(binding.lift, field, original)
                    reply = owner.request("initialize", config)
                    self.assertEqual(reply.WhichOneof("result"), "ready", str(reply))
                    with host.client("driver") as driver:
                        observed = driver.request(
                            "observe", wire.GatewayObserve(robot_ids=[host.robots["C1"]])
                        )
                    self.assertEqual(observed.WhichOneof("result"), "observations", str(observed))
                    sample = next(
                        s
                        for s in observed.observations.observations
                        if s.sensor_name == "C1.lift.joints"
                    )
                    self.assertEqual(sample.schema_version, "engram.swarm-demo/observation.v2")
            finally:
                host.stop()

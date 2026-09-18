"""Installed floor targets expose measured support, never an invented latch."""

import hashlib
from pathlib import Path
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import ContractError, decode_observation_wire
from engram_swarm.sim import PhysicsError, World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components
from tests.swarm.full_material.test_gateway import native_material
from tests.swarm.gateway.test_transport import NativeHost


class FloorObservationTests(unittest.TestCase):
    def test_authenticated_floor_observation_preserves_original_cas_and_no_execution(self):
        config = native_material()
        floor = next(
            s
            for s in config.skills
            if s.binding.manipulation.support_target_name == "rack-01.base.floor-goal"
        )
        selected = wire.GatewaySkillBinding()
        selected.CopyFrom(floor)
        del config.skills[:]
        config.skills.add().CopyFrom(selected)
        with tempfile.TemporaryDirectory(prefix="full-floor-observe-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                with host.client("driver") as driver:
                    reply = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=[selected.binding.robot_id])
                    )
                    self.assertEqual(reply.WhichOneof("result"), "observations", str(reply))
                    sample = next(
                        s for s in reply.observations.observations if s.HasField("manipulation")
                    )
                    self.assertEqual(sample.schema_version, "engram.swarm-demo/observation.v5")
                    self.assertEqual(sample.execution_id, b"")
                    self.assertEqual(
                        sample.manipulation.destination_name, "rack-01.base.floor-goal"
                    )
                    self.assertFalse(sample.manipulation.support_connector_active)
                    self.assertGreater(sample.manipulation.support_position_error_m, 1.0)
                    # The old public Python v1/v2 decoder stays closed; this
                    # explicit v5 observation uses the construction collector.
                    with self.assertRaises(ContractError):
                        decode_observation_wire(sample.SerializeToString(deterministic=True))
                    cas = Path(directory) / "evidence" / (sample.evidence_sha256.hex() + ".pb")
                    raw = cas.read_bytes()
                    self.assertEqual(hashlib.sha256(raw).digest(), sample.evidence_sha256)
                    original = wire.RobotObservation.FromString(raw)
                    original.evidence_sha256 = sample.evidence_sha256
                    self.assertEqual(original, sample)
            finally:
                host.stop()

    def test_original_floor_targets_report_actual_contact_and_unreached_pose(self):
        material = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        world = World("floor-observation", **material)
        targets = [t for t in material["support_targets"] if t.name.endswith(".floor-goal")]
        self.assertEqual(len(targets), 6)
        for target in targets:
            sample = world.manipulation_observation(
                "A1", target.part_name, target.part_name + ".grasp.0", target.name
            )
            self.assertEqual(sample.support_force_n, 0.0)
            self.assertFalse(sample.support_observed)
            self.assertGreater(sample.support_position_error_m, 1.0)
            self.assertFalse(sample.support_connector_active)
            self.assertFalse(sample.support_connector_binding_valid)
            self.assertFalse(sample.physical_effect_verified)
        world.step(500)
        for target in targets:
            sample = world.manipulation_observation(
                "A1", target.part_name, target.part_name + ".grasp.0", target.name
            )
            self.assertEqual(sample.destination_name, target.name)
            self.assertEqual(sample.support_name, "floor")
            self.assertGreater(sample.support_force_n, 0.05)
            self.assertEqual(sample.support_contact_force_n, sample.support_force_n)
            self.assertTrue(sample.support_observed)
            self.assertGreater(sample.support_position_error_m, 1.0)
            self.assertFalse(sample.grasp_connector_active)
            self.assertFalse(sample.support_connector_active)
            self.assertFalse(sample.support_connector_binding_valid)
            self.assertFalse(sample.physical_effect_verified)
        for destination in ("floor", "missing.floor-goal", "rack-02.base.floor-goal"):
            with self.subTest(destination=destination), self.assertRaises(PhysicsError):
                world.manipulation_observation(
                    "A1", "rack-01.base", "rack-01.base.grasp.0", destination
                )

"""Exact additional CAD mate qualification and independently measured bindings."""

import hashlib
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical
from engram_swarm.sim.manipulation_observations import observe_mate
from tests.swarm.assembly.test_multi_mate import rack_fixture
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.manipulation.test_construction_gateway import staged_configuration
from tests.swarm.physics.test_construction import load_stock


class MultiMateGatewayTests(unittest.TestCase):
    def test_public_extra_mate_reports_actual_constraint_binding_and_latch(self):
        model, _data, controller = rack_fixture()
        name = "rack-01.right-to-lower"
        sample = observe_mate(controller, name)
        encoded = wire.AssemblyMateReadings(**sample)
        self.assertTrue(encoded.connector_binding_valid)
        self.assertFalse(encoded.connector_active)
        eq = model.equality("assembly." + name)
        model.eq_obj2id[eq.id] = model.site("part.rack-01.tray-upper.right-mount").id
        self.assertFalse(observe_mate(controller, name)["connector_binding_valid"])

    def test_native_gateway_admits_only_explicit_same_part_additional_mates(self):
        construction = load_stock()
        part = next(p.part for p in construction.parts if p.part.part_name == "rack-01.tray-lower")
        with tempfile.TemporaryDirectory(prefix="extra-mate-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = staged_configuration(host)
                del config.skills[:1]
                binding = config.skills[0].binding
                binding.request.place.part_name = part.part_name
                binding.request.place.grasp_name = part.part_name + ".grasp.0"
                binding.request.place.destination_name = "rack-01.left-to-lower"
                q = binding.manipulation
                q.part_name = binding.request.place.part_name
                q.grasp_name = binding.request.place.grasp_name
                q.destination_name = binding.request.place.destination_name
                q.part_mass_kg = part.mass_kg
                q.additional_mate_names.append("rack-02.right-to-lower")
                config.skills[0].resources.extend(
                    [
                        "asset." + part.part_name,
                        "mate.rack-01.left-to-lower",
                        "mate.rack-01.right-to-lower",
                    ]
                )
                config.skills[0].resources[:] = sorted(set(config.skills[0].resources))
                with host.client() as owner:
                    for extra, accepted in (
                        ("rack-02.right-to-lower", False),
                        ("rack-01.right-to-lower", True),
                    ):
                        q.additional_mate_names[:] = [extra]
                        binding.ClearField("binding_sha256")
                        binding.binding_sha256 = hashlib.sha256(canonical(binding)).digest()
                        reply = owner.request("initialize", config)
                        self.assertEqual(
                            reply.WhichOneof("result"), "ready" if accepted else "error", str(reply)
                        )
                    with host.client("driver") as driver:
                        reply = driver.request(
                            "observe", wire.GatewayObserve(robot_ids=[binding.robot_id])
                        )
                    self.assertEqual(reply.WhichOneof("result"), "observations", str(reply))
                    sample = next(
                        s for s in reply.observations.observations if s.HasField("manipulation")
                    )
                    self.assertEqual(sample.schema_version, "engram.swarm-demo/observation.v4")
                    self.assertEqual(
                        [m.mate_name for m in sample.manipulation.additional_mates],
                        ["rack-01.right-to-lower"],
                    )
                    self.assertFalse(sample.manipulation.additional_mates[0].connector_active)
            finally:
                host.stop()

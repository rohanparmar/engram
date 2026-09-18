"""Original service, inspection and CAD mate bindings stay explicit under carrier v7."""

import tempfile
import unittest

from engram_swarm.sim import World
from engram_swarm.sim.composition import (
    CARRIER_PROFILE_SHA256,
    CARRIER_BASE_PROFILE_SHA256,
    construction_service_components,
)
from tests.swarm.full_material.test_gateway import native_material, rehash
from tests.swarm.gateway.test_transport import NativeHost


class CarrierCompatibilityTests(unittest.TestCase):
    def test_original_full_qualifications_admit_only_exact_v7_tuple(self):
        config = native_material(profile_sha256=CARRIER_BASE_PROFILE_SHA256)
        components = construction_service_components(bytes.fromhex(CARRIER_PROFILE_SHA256))
        world = World("carrier-original-qualifications", **components)
        config.execution_profile_version = "engram.swarm-demo/execution-profile.v7"
        config.source_profile_sha256 = bytes.fromhex(world.profile.sha256)
        config.model_sha256 = bytes.fromhex(world.model_sha256)
        for rule in config.skills:
            if rule.binding.HasField("inspection"):
                rule.binding.inspection.sensor_profile_sha256 = config.source_profile_sha256
                rehash(rule.binding)
        categories = {
            "service": next(r for r in config.skills if r.binding.HasField("service")),
            "inspection": next(r for r in config.skills if r.binding.HasField("inspection")),
            "multi-mate": next(
                r for r in config.skills if r.binding.manipulation.additional_mate_names
            ),
        }
        for name, selected in categories.items():
            with (
                self.subTest(name=name),
                tempfile.TemporaryDirectory(prefix="carrier-compat-", dir="/tmp") as directory,
            ):
                host = NativeHost(directory)
                try:
                    config.ClearField("skills")
                    config.skills.add().CopyFrom(selected)
                    with host.client() as operator:
                        config.execution_profile_version = "engram.swarm-demo/execution-profile.v6"
                        refused = operator.request("initialize", config)
                        self.assertEqual(refused.WhichOneof("result"), "error", str(refused))
                        config.execution_profile_version = "engram.swarm-demo/execution-profile.v7"
                        result = operator.request("initialize", config)
                        self.assertEqual(result.WhichOneof("result"), "ready", str(result))
                finally:
                    host.stop()

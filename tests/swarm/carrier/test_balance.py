"""Registered carrier-v3 installed-energy handoff through original physical APIs."""

import unittest

from engram_swarm.sim import World
from engram_swarm.sim.composition import construction_service_components
from tests.swarm.carrier import test_handoff
from engram_swarm.sim.composition import CARRIER_BALANCED_PROFILE_SHA256


class CarrierBalanceTests(unittest.TestCase):
    def test_original_base_with_finite_lateral_pickup(self):
        retained = {}

        def make_world():
            components = construction_service_components(
                bytes.fromhex(CARRIER_BALANCED_PROFILE_SHA256)
            )
            world = World("registered-carrier-v3-balance", **components)
            retained["world"] = world
            retained["soc"] = {n: world.energy_observation(n).soc_fraction for n in ("A1", "C2")}
            print("registered v3 components with finite lateral pickup", flush=True)
            return world

        scenario = test_handoff.CarrierHandoffTests()
        scenario.make_world = make_world
        scenario.navigation_max_ticks = 5000
        scenario.test_original_base_loads_on_forks_is_carried_and_retrieved_without_attachment()
        for name, before in retained["soc"].items():
            after = retained["world"].energy_observation(name).soc_fraction
            print("installed energy", name, before, after, flush=True)
            self.assertGreater(after, 0)
            self.assertLess(after, before)

    def test_cancelling_lateral_pickup_restores_support_and_exact_retry(self):
        from engram_swarm.controllers.manipulation import ManipulationCommand

        world = World(
            "carrier-v3-cancel",
            **construction_service_components(bytes.fromhex(CARRIER_BALANCED_PROFILE_SHA256)),
        )
        world.advance(500)
        command = ManipulationCommand(
            "cancel-balanced-pickup", "A1", "pickup", "solar-04.base", 0, None, 15000
        )
        world.submit_mechanism(command)
        for _ in range(150):
            world.advance(100)
            if world.mechanism_status(command.execution_id).phase == "PICKUP_BALANCE":
                break
        self.assertEqual(world.mechanism_status(command.execution_id).phase, "PICKUP_BALANCE")
        world.advance(500)
        world.cancel_mechanism(command.execution_id)
        for _ in range(60):
            world.advance(100)
            status = world.mechanism_status(command.execution_id)
            if status.phase in {"STOPPED", "UNKNOWN", "FAILED"}:
                break
        print("cancelled finite pickup", world.tick, status, flush=True)
        self.assertEqual(status.phase, "STOPPED", status)
        self.assertIsNone(world.mechanism_observation("A1").attached_part_name)
        self.assertEqual(world.submit_mechanism(command), status)


class CarrierBalanceBindingTests(unittest.TestCase):
    def test_v2_preserved_and_v3_lateral_target_rejects_invalid_values(self):
        from engram_swarm.sim.composition import CARRIER_PROFILE_SHA256

        old = construction_service_components(bytes.fromhex(CARRIER_PROFILE_SHA256))
        self.assertNotIn("pickup_lateral_targets", old)
        components = construction_service_components(bytes.fromhex(CARRIER_BALANCED_PROFILE_SHA256))
        self.assertEqual(components["pickup_lateral_targets"], (("solar-04.base", 0.35),))
        for value in (float("nan"), 0.66, True):
            with (
                self.subTest(value=value),
                self.assertRaisesRegex(ValueError, "PICKUP_LATERAL_TARGETS"),
            ):
                World(
                    "invalid-carrier-balance",
                    **(components | {"pickup_lateral_targets": (("solar-04.base", value),)}),
                )

    def test_registered_v3_admits_carrier_bindings(self):
        import tempfile
        from tests.swarm.gateway.test_transport import NativeHost
        from tests.swarm.carrier.fixture import configuration

        with tempfile.TemporaryDirectory(prefix="carrier-v3-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = configuration(host, profile_sha256=CARRIER_BALANCED_PROFILE_SHA256)
                with host.client() as operator:
                    reply = operator.request("initialize", config)
                    self.assertEqual(reply.WhichOneof("result"), "ready", str(reply))
            finally:
                host.stop()

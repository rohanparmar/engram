"""Authenticated native admission keeps old profiles closed to carrier fields."""

import tempfile
import unittest

from tests.swarm.gateway.test_transport import NativeHost


class CarrierGatewayTests(unittest.TestCase):
    def test_navigation_refuses_carrier_fields_before_ancillary_early_return(self):
        import hashlib
        import math
        from engram.demo.v1 import swarm_pb2 as wire
        from engram_swarm.sim.composition import (
            CARRIER_PROFILE_SHA256,
            construction_service_components,
        )
        from engram_swarm.sim.gateway_wire import canonical
        from tests.swarm.carrier.fixture import configuration

        with tempfile.TemporaryDirectory(prefix="carrier-navigation-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = configuration(host)
                rule = wire.GatewaySkillBinding()
                rule.CopyFrom(config.skills[1])
                zone = construction_service_components(bytes.fromhex(CARRIER_PROFILE_SHA256))[
                    "profile"
                ].zones[0]
                b = rule.binding
                b.max_duration_ticks = 5000
                b.ClearField("stage")
                b.ClearField("manipulation")
                b.request.Clear()
                b.request.navigate.destination_zone = zone.name
                b.target_pose.CopyFrom(
                    wire.Pose(
                        x_m=zone.x_m,
                        y_m=zone.y_m,
                        qz=math.sin(zone.yaw_rad / 2),
                        qw=math.cos(zone.yaw_rad / 2),
                    )
                )
                rule.resources.append("zone." + zone.name)
                config.ClearField("skills")

                def install():
                    b.ClearField("binding_sha256")
                    b.binding_sha256 = hashlib.sha256(canonical(b)).digest()
                    config.ClearField("skills")
                    config.skills.add().CopyFrom(rule)

                install()
                with host.client() as operator:
                    rejected = operator.request("initialize", config)
                    self.assertEqual(rejected.WhichOneof("result"), "error", str(rejected))
                    self.assertEqual(rejected.error.reason, "CARRIER_OPERATION_REQUIRED")
                    b.ClearField("carrier")
                    install()
                    self.assertEqual(
                        operator.request("initialize", config).WhichOneof("result"), "ready"
                    )
            finally:
                host.stop()

    def test_legacy_profile_refuses_carrier_qualification_before_initialization(self):
        with tempfile.TemporaryDirectory(prefix="carrier-legacy-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = host.configuration()
                config.skills[0].binding.carrier.carrier_name = "C2"
                with host.client() as operator:
                    rejected = operator.request("initialize", config)
                    self.assertEqual(rejected.WhichOneof("result"), "error", str(rejected))
                    self.assertEqual(rejected.error.reason, "CARRIER_PROFILE_REQUIRED")
                    config.skills[0].binding.ClearField("carrier")
                    self.assertEqual(
                        operator.request("initialize", config).WhichOneof("result"), "ready"
                    )
            finally:
                host.stop()

    def test_v7_installed_carrier_admission_observes_empty_forks_without_custody(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from tests.swarm.carrier.fixture import configuration

        with tempfile.TemporaryDirectory(prefix="carrier-v7-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = configuration(host)
                with host.client() as operator:
                    ready = operator.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                with host.client("driver") as driver:
                    reply = driver.request(
                        "observe", wire.GatewayObserve(robot_ids=[host.robots["C2"]])
                    )
                    sample = next(
                        s for s in reply.observations.observations if s.HasField("carrier")
                    )
                    self.assertEqual(sample.schema_version, "engram.swarm-demo/observation.v8")
                    self.assertEqual(sample.sensor_name, "C2.carrier")
                    self.assertFalse(sample.execution_id)
                    self.assertEqual(sample.carrier.part_name, "solar-04.base")
                    self.assertEqual(list(sample.carrier.fork_contact_force_n), [0, 0])
                    self.assertEqual(sample.valid_for_ticks, 50)
                    self.assertEqual(len(sample.evidence_sha256), 32)
            finally:
                host.stop()

    def test_v7_command_grant_keeps_exact_carrier_participant_and_refuses_old_version(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from engram_swarm.sim.gateway_wire import uuid7
        from tests.swarm.carrier.fixture import configuration

        with tempfile.TemporaryDirectory(prefix="carrier-grant-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                host.config = config = configuration(host)
                with host.client() as operator:
                    self.assertEqual(
                        operator.request("initialize", config).WhichOneof("result"), "ready"
                    )
                    effect = host.command("A1", operator.boot_id, 60_000_000_000)
                    effect.schema_version = "engram.swarm-demo/command.v7"
                    binding = config.skills[0].binding
                    effect.stage_name = binding.stage.stage_name
                    effect.participants.add(
                        robot_id=effect.robot_id,
                        actor_id=uuid7().bytes,
                        robot_revision=2,
                        resource_fence=2,
                        manifest_activation_generation=1,
                        manifest_sha256=binding.manifest_sha256,
                    )
                    granted = operator.request("grant", wire.GatewayGrant(command=effect))
                    self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                    self.assertEqual(
                        operator.request(
                            "revoke",
                            wire.GatewayRevoke(
                                lease_ids=[effect.lease.lease_id], reason="TEST_STAGE_COMPLETE"
                            ),
                        ).WhichOneof("result"),
                        "reports",
                    )
                    rule = config.skills[1]
                    effect.execution_id, effect.decision_id, effect.lease.lease_id = (
                        uuid7().bytes,
                        uuid7().bytes,
                        uuid7().bytes,
                    )
                    effect.binding_sha256 = rule.binding.binding_sha256
                    effect.request.CopyFrom(rule.binding.request)
                    effect.stage_name = rule.binding.stage.stage_name
                    effect.lease.resources[:] = rule.resources
                    missing = operator.request("grant", wire.GatewayGrant(command=effect))
                    self.assertEqual(missing.error.reason, "PARTICIPANT_AUTHORITY_REQUIRED")
                    q = rule.binding.carrier
                    peer = effect.participants.add(
                        robot_id=host.robots["C1"],
                        actor_id=uuid7().bytes,
                        robot_revision=2,
                        resource_fence=2,
                        manifest_activation_generation=1,
                        manifest_sha256=q.carrier_manifest_sha256,
                        consent_event_id=uuid7().bytes,
                    )
                    wrong = operator.request("grant", wire.GatewayGrant(command=effect))
                    self.assertEqual(wrong.error.reason, "PARTICIPANT_MANIFEST_SCOPE")
                    peer.robot_id = q.carrier_robot_id
                    effect.schema_version = "engram.swarm-demo/command.v6"
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=effect)).WhichOneof(
                            "result"
                        ),
                        "error",
                    )
                    effect.schema_version = "engram.swarm-demo/command.v7"
                    granted = operator.request("grant", wire.GatewayGrant(command=effect))
                    self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                    self.assertEqual(
                        operator.request("grant", wire.GatewayGrant(command=effect)).grant,
                        granted.grant,
                    )
            finally:
                host.stop()

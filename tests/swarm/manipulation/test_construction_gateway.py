"""Explicit construction stages over the authenticated native process."""

import hashlib
import tempfile
import time
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.gateway_wire import canonical, uuid7
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.manipulation.test_gateway import configuration


def staged_configuration(host):
    config = configuration(host)
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v5"
    for rule in config.skills:
        b = rule.binding
        kind = b.request.WhichOneof("operation")
        b.stage.CopyFrom(
            wire.SimulationTaskStage(
                stage_name=kind,
                expected_predicate="single-held" if kind == "pickup" else "single-placed",
                completes_task=kind == "place",
                required_predecessors=[] if kind == "pickup" else ["pickup"],
            )
        )
        b.ClearField("binding_sha256")
        b.binding_sha256 = hashlib.sha256(canonical(b)).digest()
    return config


class ConstructionGatewayTests(unittest.TestCase):
    def test_combined_world_requires_exact_installed_composition_and_explicit_profile(self):
        from tests.swarm.composition.test_world import make_world
        from engram_swarm.sim.composition import construction_service_components, PROFILE_SHA256

        components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
        native = make_world()
        with tempfile.TemporaryDirectory(prefix="combined-gateway-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = staged_configuration(host)
                config.source_profile_sha256 = bytes.fromhex(PROFILE_SHA256)
                config.model_sha256 = bytes.fromhex(native.model_sha256)
                config.static_scene_mjcf = components["static_scene_mjcf"].encode()
                config.static_scene_sha256 = bytes.fromhex(components["static_scene_sha256"])
                with host.client() as owner:
                    original = config.static_scene_mjcf
                    config.static_scene_mjcf += b"\n"
                    denied = owner.request("initialize", config)
                    self.assertEqual(denied.WhichOneof("result"), "error", str(denied))
                    config.static_scene_mjcf = original
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
            finally:
                host.stop()

    def test_original_staged_pickup_and_place_keep_public_execution_identity(self):
        from tests.swarm.gateway.test_transport import latest_reports

        with tempfile.TemporaryDirectory(prefix="construction-effects-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = staged_configuration(host)
                actor = uuid7().bytes
                with host.client() as owner:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                for revision, rule in enumerate(config.skills, 2):
                    with host.client() as owner, host.client("driver") as driver:
                        effect = host.command("A1", owner.boot_id, 60_000_000_000)
                        effect.schema_version = "engram.swarm-demo/command.v5"
                        effect.stage_name = rule.binding.stage.stage_name
                        effect.binding_sha256 = rule.binding.binding_sha256
                        effect.request.CopyFrom(rule.binding.request)
                        effect.lease.resources[:] = rule.resources
                        effect.participants.add(
                            robot_id=effect.robot_id,
                            actor_id=actor,
                            robot_revision=revision,
                            resource_fence=revision,
                            manifest_activation_generation=1,
                            manifest_sha256=rule.binding.manifest_sha256,
                        )
                        granted = owner.request("grant", wire.GatewayGrant(command=effect))
                        self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                        accepted = driver.request("execute", effect)
                        self.assertEqual(accepted.WhichOneof("result"), "reports", str(accepted))
                        deadline = time.monotonic() + 70
                        while True:
                            reply = driver.request(
                                "reconcile",
                                wire.GatewayReconcile(execution_ids=[effect.execution_id]),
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
                            s
                            for s in observed.observations.observations
                            if s.HasField("manipulation")
                        )
                        self.assertEqual(sample.execution_id, effect.execution_id)
                        self.assertTrue(sample.manipulation.grasp_connector_binding_valid)
                        repeated = driver.request("execute", effect)
                        self.assertEqual(latest_reports(repeated.reports.reports)[0], report)
            finally:
                host.stop()

    def test_old_profiles_reject_stage_fields_and_v5_rechecks_durable_fences(self):
        with tempfile.TemporaryDirectory(prefix="construction-gateway-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = staged_configuration(host)
                with host.client() as owner:
                    for version in ("v3", "v4"):
                        config.execution_profile_version = (
                            "engram.swarm-demo/execution-profile." + version
                        )
                        denied = owner.request("initialize", config)
                        self.assertEqual(denied.WhichOneof("result"), "error", str(denied))
                    config.execution_profile_version = "engram.swarm-demo/execution-profile.v5"
                    config.robots[0].assignment_fence = 9
                    refused = owner.request("initialize", config)
                    self.assertEqual(refused.WhichOneof("result"), "error", str(refused))
                    self.assertEqual(refused.error.reason, "FRESH_CONSTRUCTION_FENCE_REQUIRED")
                    config.robots[0].assignment_fence = 1
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    command = host.command("A1", owner.boot_id, 60_000_000_000)
                    command.schema_version = "engram.swarm-demo/command.v5"
                    command.stage_name = "pickup"
                    command.participants.add(
                        robot_id=command.robot_id,
                        actor_id=uuid7().bytes,
                        robot_revision=2,
                        resource_fence=2,
                        manifest_activation_generation=1,
                        manifest_sha256=config.skills[0].binding.manifest_sha256,
                    )
                    command.lease.assignment_fence = 2
                    admitted = owner.request("grant", wire.GatewayGrant(command=command))
                    self.assertEqual(admitted.WhichOneof("result"), "grant", str(admitted))
                    revoked = owner.request(
                        "revoke",
                        wire.GatewayRevoke(
                            lease_ids=[command.lease.lease_id], reason="TEST_DECLARED_REVOCATION"
                        ),
                    )
                    self.assertEqual(revoked.WhichOneof("result"), "reports", str(revoked))
                    old = host.command("A1", owner.boot_id, 60_000_000_000)
                    old.schema_version = "engram.swarm-demo/command.v5"
                    old.stage_name = "pickup"
                    old.participants.add().CopyFrom(command.participants[0])
                    denied = owner.request("grant", wire.GatewayGrant(command=old))
                    self.assertEqual(denied.WhichOneof("result"), "error", str(denied))
                    self.assertEqual(denied.error.reason, "STALE_ASSIGNMENT_AUTHORITY")
                    with host.client("driver") as driver:
                        self.assertEqual(
                            driver.request("execute", command).WhichOneof("result"), "error"
                        )
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

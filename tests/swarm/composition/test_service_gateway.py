"""Full-profile service through actual authenticated native process and evidence."""

import hashlib
import tempfile
import time
import unittest
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.composition import construction_service_components, PROFILE_SHA256
from engram_swarm.sim.gateway_wire import canonical, uuid7
from engram_swarm.sim.world import World
from tests.swarm.gateway.test_transport import NativeHost, latest_reports


def configuration(host):
    components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
    native = World("service-gateway-qualification", **components)
    config = host.configuration()
    template = wire.SimulationSkillBinding()
    template.CopyFrom(config.skills[0].binding)
    config.ClearField("skills")
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v6"
    config.source_profile_sha256 = bytes.fromhex(PROFILE_SHA256)
    config.static_scene_mjcf = components["static_scene_mjcf"].encode()
    config.static_scene_sha256 = bytes.fromhex(components["static_scene_sha256"])
    config.scene_sha256 = config.static_scene_sha256
    config.model_sha256 = bytes.fromhex(native.model_sha256)
    config.mechanisms_profile_sha256 = bytes.fromhex(components["mechanisms"].sha256)
    config.max_lease_duration_ns = 600_000_000_000
    template.task_name = "service-battery"
    template.robot_id = host.robots["S1"]
    template.ClearField("target_pose")
    template.max_duration_ticks = 100000
    template.max_speed_m_s = 0.15
    template.request.CopyFrom(
        wire.SkillRequest(
            battery_exchange=wire.BatteryExchange(
                recipient_robot_id=host.robots["C1"],
                replacement_pack_name="pack-spare-1",
                depleted_cradle_name="depleted-1",
            )
        )
    )
    template.service.CopyFrom(
        wire.SimulationBatteryServiceQualification(
            recipient_robot_id=host.robots["C1"],
            recipient_robot_name="C1",
            service_worker_name="S1",
            old_pack_name="pack-C1",
            replacement_pack_name="pack-spare-1",
            depleted_cradle_name="depleted-1",
            service_bay_name="service-bay-1",
            layout_sha256=bytes.fromhex(components["battery_layout"].sha256),
            sensor_name="S1.battery-service",
            sensor_profile_sha256=config.mechanisms_profile_sha256,
            position_tolerance_m=0.01,
            orientation_tolerance_rad=0.03,
            stopped_velocity_m_s=0.02,
            stopped_angular_velocity_rad_s=0.03,
            min_old_pack_support_force_n=0.05,
            min_connector_contact_force_n=0.05,
            postcheck_joint_name="C1.lift.z",
            postcheck_min_peak_position_m=0.04,
            postcheck_return_position_m=0,
            postcheck_position_tolerance_m=0.005,
            min_departure_distance_m=0.75,
            stable_duration_ticks=100,
            recipient_manifest_version="service-test.v1",
            recipient_manifest_activation_generation=1,
            recipient_manifest_sha256=b"c" * 32,
            max_wall_duration_ns=600_000_000_000,
        )
    )
    template.ClearField("binding_sha256")
    template.binding_sha256 = hashlib.sha256(canonical(template)).digest()
    resources = [
        "task.service-battery",
        "mechanism.S1.arm",
        "mechanism.C1.lift",
        "asset.pack-C1",
        "asset.pack-spare-1",
        "service.service-bay-1",
        "cradle.depleted-1",
    ]
    resources.extend(f"robot.{UUID(bytes=host.robots[name])}" for name in ("S1", "C1"))
    config.skills.add(binding=template, resources=sorted(resources))
    return config


def command(host, boot_id):
    value = host.command("S1", boot_id, 600_000_000_000)
    value.schema_version = "engram.swarm-demo/command.v6"
    binding = host.config.skills[0].binding
    for index, robot in enumerate((value.robot_id, binding.service.recipient_robot_id)):
        value.participants.add(
            robot_id=robot,
            actor_id=uuid7().bytes,
            robot_revision=2,
            resource_fence=2,
            manifest_activation_generation=1,
            manifest_sha256=binding.manifest_sha256
            if not index
            else binding.service.recipient_manifest_sha256,
            consent_event_id=uuid7().bytes if index else b"",
        )
    return value


class ServiceGatewayTests(unittest.TestCase):
    def test_actual_service_keeps_identity_and_emits_measured_public_accounting(self):
        with tempfile.TemporaryDirectory(prefix="service-gw-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = configuration(host)
                with host.client() as owner:
                    ready = owner.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    effect = command(host, owner.boot_id)
                    bad = wire.SkillCommand()
                    bad.CopyFrom(effect)
                    bad.participants[1].manifest_sha256 = b"x" * 32
                    denied = owner.request("grant", wire.GatewayGrant(command=bad))
                    self.assertEqual(denied.error.reason, "PARTICIPANT_MANIFEST_SCOPE")
                    granted = owner.request("grant", wire.GatewayGrant(command=effect))
                    self.assertEqual(granted.WhichOneof("result"), "grant", str(granted))
                    with host.client("driver") as driver:
                        accepted = driver.request("execute", effect)
                        self.assertEqual(accepted.WhichOneof("result"), "reports", str(accepted))
                        early = driver.request(
                            "observe", wire.GatewayObserve(robot_ids=[effect.robot_id])
                        )
                        sample = next(
                            s
                            for s in early.observations.observations
                            if s.sensor_name == "S1.battery-service"
                        )
                        self.assertFalse(sample.available)
                        self.assertIsNone(sample.WhichOneof("reading"))
                        deadline = time.monotonic() + 590
                        last_phase = None
                        while True:
                            reply = driver.request(
                                "reconcile",
                                wire.GatewayReconcile(execution_ids=[effect.execution_id]),
                            )
                            report = latest_reports(reply.reports.reports)[0]
                            if report.phase != last_phase:
                                print(
                                    "service gateway phase",
                                    report.phase,
                                    report.time.tick,
                                    flush=True,
                                )
                                last_phase = report.phase
                            if report.phase in {
                                wire.ADAPTER_PHASE_COMPLETED,
                                wire.ADAPTER_PHASE_UNKNOWN,
                                wire.ADAPTER_PHASE_FAILED,
                                wire.ADAPTER_PHASE_STOPPED,
                            }:
                                break
                            self.assertLess(time.monotonic(), deadline)
                            time.sleep(0.1)
                        self.assertEqual(report.phase, wire.ADAPTER_PHASE_COMPLETED, str(report))
                        observed = driver.request(
                            "observe", wire.GatewayObserve(robot_ids=[effect.robot_id])
                        )
                        sample = next(
                            s
                            for s in observed.observations.observations
                            if s.sensor_name == "S1.battery-service"
                        )
                        self.assertTrue(sample.available, str(sample))
                        self.assertEqual(sample.execution_id, effect.execution_id)
                        self.assertEqual(sample.sample_time, observed.status.time)
                        self.assertEqual(sample.battery_service.installed_pack_name, "pack-spare-1")
                        self.assertGreater(sample.battery_service.old_pack_support_force_n, 0.05)
                        self.assertEqual(
                            sample.battery_service.recipient_robot_id, host.robots["C1"]
                        )
                        repeated = driver.request("execute", effect)
                        self.assertEqual(latest_reports(repeated.reports.reports)[0], report)
            finally:
                host.stop()


if __name__ == "__main__":
    unittest.main()

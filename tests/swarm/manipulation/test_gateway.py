"""Production authenticated native host admits only the exact v3 named workcell tuple."""

import hashlib
import tempfile
import unittest
from unittest.mock import patch
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.native_material import MECHANISM_PROFILE
from tests.swarm.gateway.test_transport import NativeHost
from tests.swarm.manipulation.fixture import commissioned_world
from tests.swarm.physics.test_construction import SCENE


def configuration(host):
    native = commissioned_world()
    config = host.configuration()
    template = wire.SimulationSkillBinding()
    template.CopyFrom(config.skills[0].binding)
    config.ClearField("skills")
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v3"
    config.source_profile_sha256 = bytes.fromhex(native.profile.sha256)
    config.static_scene_mjcf = SCENE.read_bytes()
    config.static_scene_sha256 = hashlib.sha256(config.static_scene_mjcf).digest()
    config.scene_sha256 = config.static_scene_sha256
    config.model_sha256 = bytes.fromhex(native.model_sha256)
    config.mechanisms_profile_sha256 = bytes.fromhex(MECHANISM_PROFILE)
    config.max_lease_duration_ns = 60_000_000_000
    for kind in ("pickup", "place"):
        binding = wire.SimulationSkillBinding()
        binding.CopyFrom(template)
        binding.task_name = kind
        binding.robot_id = host.robots["A1"]
        binding.ClearField("target_pose")
        binding.max_duration_ticks = 30000
        binding.max_speed_m_s = 0.1
        if kind == "pickup":
            binding.request.CopyFrom(
                wire.SkillRequest(
                    pickup=wire.Pickup(
                        part_name="solar-01.mast", grasp_name="solar-01.mast.grasp.0"
                    )
                )
            )
        else:
            binding.request.CopyFrom(
                wire.SkillRequest(
                    place=wire.Place(
                        part_name="solar-01.mast",
                        grasp_name="solar-01.mast.grasp.0",
                        destination_name="solar-01.base-to-mast",
                    )
                )
            )
        binding.manipulation.CopyFrom(
            wire.SimulationManipulationQualification(
                robot_name="A1",
                part_name="solar-01.mast",
                grasp_name="solar-01.mast.grasp.0",
                grasp_index=0,
                destination_name="" if kind == "pickup" else "solar-01.base-to-mast",
                sensor_name="A1.arm.manipulation",
                sensor_profile_sha256=config.mechanisms_profile_sha256,
                part_mass_kg=3.0769632,
                position_tolerance_m=0.02,
                orientation_tolerance_rad=3.141592653589793 / 60,
                stopped_velocity_m_s=0.02,
                stopped_angular_velocity_rad_s=0.02,
                max_tool_force_n=200,
                min_support_force_n=0.05,
                stable_duration_ticks=1000,
            )
        )
        binding.ClearField("binding_sha256")
        binding.binding_sha256 = hashlib.sha256(
            binding.SerializeToString(deterministic=True)
        ).digest()
        resources = [
            f"task.{kind}",
            f"robot.{UUID(bytes=binding.robot_id)}",
            "asset.solar-01.mast",
            "mechanism.A1.arm",
        ]
        if kind == "place":
            resources.append("mate.solar-01.base-to-mast")
        config.skills.add(binding=binding, resources=sorted(resources))
    return config


class ManipulationGatewayTests(unittest.TestCase):
    def test_named_qualification_requires_exact_version_and_installed_tuple(self):
        with tempfile.TemporaryDirectory(prefix="native-manip-", dir="/tmp") as directory:
            with patch.dict("os.environ", {"PYTHONPATH": ""}):
                host = NativeHost(directory)
            try:
                config = configuration(host)
                with host.client() as owner:
                    config.execution_profile_version = ""
                    self.assertEqual(
                        owner.request("initialize", config).WhichOneof("result"), "error"
                    )
                    config.execution_profile_version = "engram.swarm-demo/execution-profile.v3"
                    reply = owner.request("initialize", config)
                    self.assertEqual(reply.WhichOneof("result"), "ready", str(reply))
            finally:
                host.stop()

    def test_actual_native_pickup_then_place_keep_original_command_identity(self):
        import time
        from tests.swarm.gateway.test_transport import latest_reports

        with tempfile.TemporaryDirectory(prefix="native-manip-command-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = configuration(host)
                with host.client() as owner:
                    self.assertEqual(
                        owner.request("initialize", config).WhichOneof("result"), "ready"
                    )
                for index, kind in enumerate(("pickup", "place")):
                    with host.client() as owner, host.client("driver") as driver:
                        command = host.command("A1", driver.boot_id, 60_000_000_000)
                        rule = config.skills[index]
                        command.schema_version = "engram.swarm-demo/command.v3"
                        command.binding_sha256 = rule.binding.binding_sha256
                        command.request.CopyFrom(rule.binding.request)
                        command.lease.resources[:] = rule.resources
                        self.assertEqual(
                            owner.request("grant", wire.GatewayGrant(command=command)).WhichOneof(
                                "result"
                            ),
                            "grant",
                        )
                        first = driver.request("execute", command)
                        self.assertEqual(first.WhichOneof("result"), "reports", str(first))
                        repeat = driver.request("execute", command)
                        self.assertEqual(
                            repeat.reports.reports[0].execution_id, command.execution_id
                        )
                        deadline = time.monotonic() + 70
                        while True:
                            reply = driver.request(
                                "reconcile",
                                wire.GatewayReconcile(execution_ids=[command.execution_id]),
                            )
                            report = latest_reports(reply.reports.reports)[0]
                            if report.phase in {
                                wire.ADAPTER_PHASE_COMPLETED,
                                wire.ADAPTER_PHASE_UNKNOWN,
                                wire.ADAPTER_PHASE_FAILED,
                            }:
                                break
                            self.assertLess(time.monotonic(), deadline)
                            time.sleep(0.05)
                        self.assertEqual(report.phase, wire.ADAPTER_PHASE_COMPLETED, str(report))
                        observed = driver.request(
                            "observe", wire.GatewayObserve(robot_ids=[host.robots["A1"]])
                        )
                        sample = next(
                            s
                            for s in observed.observations.observations
                            if s.sensor_name == "A1.arm.manipulation"
                        )
                        self.assertEqual(sample.execution_id, command.execution_id)
                        self.assertEqual(sample.schema_version, "engram.swarm-demo/observation.v3")
                        if kind == "pickup":
                            self.assertTrue(sample.manipulation.grasp_connector_active)
                        else:
                            self.assertFalse(sample.manipulation.grasp_connector_active)
                            self.assertTrue(sample.manipulation.support_connector_active)
                            self.assertTrue(sample.manipulation.support_observed)
                        print(
                            kind,
                            "native completed",
                            report.time.tick,
                            "public evidence",
                            sample.manipulation,
                        )
            finally:
                host.stop()

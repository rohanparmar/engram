"""New staged authority cannot enter an old command version implicitly."""

import hashlib
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import ContractError, decode_command_wire
from engram_swarm.sim.gateway_wire import canonical, uuid7


def command():
    robot = uuid7().bytes
    value = wire.SkillCommand(
        schema_version="engram.swarm-demo/command.v5",
        scope=wire.Scope(
            tenant_id=uuid7().bytes,
            site_id=uuid7().bytes,
            mission_id=uuid7().bytes,
            run_id=uuid7().bytes,
            purpose="test",
        ),
        execution_id=uuid7().bytes,
        decision_id=uuid7().bytes,
        robot_id=robot,
        run_epoch=1,
        scene_sha256=b"s" * 32,
        binding_sha256=b"b" * 32,
        intent_sha256=b"i" * 32,
        stage_name="pick",
        lease=wire.Lease(
            lease_id=uuid7().bytes,
            gateway_boot_id=uuid7().bytes,
            coordinator_generation=1,
            assignment_fence=1,
            policy_epoch=1,
            duration_ns=10,
            expires_monotonic_ns=20,
            resources=["task.test"],
        ),
        request=wire.SkillRequest(pickup=wire.Pickup(part_name="part", grasp_name="part.grasp.0")),
        max_duration_ticks=1000,
        max_speed_m_s=0.1,
        evidence_class="SIMULATED",
    )
    value.participants.add(
        robot_id=robot,
        actor_id=uuid7().bytes,
        robot_revision=2,
        resource_fence=1,
        manifest_activation_generation=1,
        manifest_sha256=hashlib.sha256(robot).digest(),
    )
    return value


def cooperative_command():
    value = command()
    partner = uuid7().bytes
    value.ClearField("participants")
    value.request.CopyFrom(
        wire.SkillRequest(
            cooperative_pickup=wire.CooperativePickup(
                part_name="panel",
                grasp_name="panel.grasp.0",
                partner_robot_id=partner,
                partner_grasp_name="panel.grasp.1",
            )
        )
    )
    for index, robot in enumerate((value.robot_id, partner)):
        value.participants.add(
            robot_id=robot,
            actor_id=uuid7().bytes,
            robot_revision=2,
            resource_fence=1,
            manifest_activation_generation=1,
            manifest_sha256=hashlib.sha256(robot).digest(),
            consent_event_id=uuid7().bytes if index else b"",
        )
    return value


class ConstructionCommandTests(unittest.TestCase):
    def test_v6_service_requires_exact_recipient_consent_and_no_stage(self):
        value = cooperative_command()
        recipient = value.participants[1].robot_id
        value.schema_version = "engram.swarm-demo/command.v6"
        value.stage_name = ""
        value.request.CopyFrom(
            wire.SkillRequest(
                battery_exchange=wire.BatteryExchange(
                    recipient_robot_id=recipient,
                    replacement_pack_name="pack-spare-1",
                    depleted_cradle_name="depleted-1",
                )
            )
        )
        self.assertEqual(decode_command_wire(canonical(value)), value)
        for field, invalid in (("consent_event_id", b""), ("robot_id", uuid7().bytes)):
            changed = wire.SkillCommand()
            changed.CopyFrom(value)
            setattr(changed.participants[1], field, invalid)
            with self.assertRaises(ContractError):
                decode_command_wire(canonical(changed))
        value.stage_name = "service"
        with self.assertRaises(ContractError):
            decode_command_wire(canonical(value))

    def test_v6_standalone_navigation_and_staged_construction_keep_authority(self):
        value = command()
        value.schema_version = "engram.swarm-demo/command.v6"
        self.assertEqual(decode_command_wire(canonical(value)), value)
        value.request.CopyFrom(
            wire.SkillRequest(navigate=wire.Navigate(destination_zone="approach"))
        )
        value.stage_name = ""
        self.assertEqual(decode_command_wire(canonical(value)), value)
        value.ClearField("participants")
        with self.assertRaises(ContractError):
            decode_command_wire(canonical(value))

    def test_v5_single_and_shared_commands_have_distinct_authority_shapes(self):
        for value in (command(), cooperative_command()):
            self.assertEqual(decode_command_wire(canonical(value)), value)
        shared = cooperative_command()
        for mutate in (
            lambda v: v.participants.pop(),
            lambda v: setattr(v.participants[1], "robot_id", v.robot_id),
            lambda v: setattr(v.participants[1], "consent_event_id", b""),
            lambda v: setattr(v.participants[0], "consent_event_id", uuid7().bytes),
            lambda v: setattr(v.participants[1], "resource_fence", 0),
            lambda v: setattr(v, "stage_name", ""),
        ):
            value = wire.SkillCommand()
            value.CopyFrom(shared)
            mutate(value)
            with self.assertRaises(ContractError):
                decode_command_wire(canonical(value))

    def test_legacy_versions_reject_all_new_authority_fields(self):
        value = command()
        value.schema_version = "engram.swarm-demo/command.v3"
        with self.assertRaises(ContractError):
            decode_command_wire(canonical(value))
        value.ClearField("stage_name")
        value.ClearField("participants")
        self.assertEqual(decode_command_wire(canonical(value)), value)
        value.participants.add().CopyFrom(cooperative_command().participants[0])
        with self.assertRaises(ContractError):
            decode_command_wire(canonical(value))

    def test_loaded_transport_keeps_both_grasp_identities_and_order(self):
        value = cooperative_command()
        pair = value.request.cooperative_pickup
        value.request.CopyFrom(
            wire.SkillRequest(
                loaded_transport=wire.LoadedTransport(
                    part_name=pair.part_name,
                    grasp_name=pair.grasp_name,
                    partner_robot_id=pair.partner_robot_id,
                    partner_grasp_name=pair.partner_grasp_name,
                    destination_zone="stock-retreat",
                    reverse=True,
                )
            )
        )
        self.assertEqual(decode_command_wire(canonical(value)), value)
        value.request.loaded_transport.partner_grasp_name = ""
        with self.assertRaises(ContractError):
            decode_command_wire(canonical(value))


if __name__ == "__main__":
    unittest.main()

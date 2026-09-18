"""Explicit v5 stage, shared grasp and carried-motion native boundary.

Canonical task dependencies and authenticated worker consent remain owner facts.
The private operator grant binds those facts to one indivisible native command.
"""

from uuid import UUID

from . import gateway_manipulation, gateway_carrier

PROFILE = "engram.swarm-demo/execution-profile.v5"
COMMAND = "engram.swarm-demo/command.v5"
FULL_PROFILE = "engram.swarm-demo/execution-profile.v6"
FULL_COMMAND = "engram.swarm-demo/command.v6"
FULL_PROFILES = {FULL_PROFILE, gateway_carrier.PROFILE}
PROFILES = {PROFILE, *FULL_PROFILES}
MANIPULATION = {"pickup", "place", "cooperative_pickup", "cooperative_place", "loaded_transport"}


def shared(binding):
    return binding.HasField("cooperative")


def qualification(binding, robot_id):
    if shared(binding):
        q = binding.cooperative
        if robot_id == binding.robot_id:
            return q.primary
        if robot_id == q.partner_robot_id:
            return q.partner
    elif robot_id == binding.robot_id and binding.HasField("manipulation"):
        return binding.manipulation
    return None


def qualify(config, construction, mechanisms, binding, robots, require):
    kind = binding.request.WhichOneof("operation")
    if (
        config.execution_profile_version in FULL_PROFILES
        and kind == "navigate"
        and not binding.HasField("stage")
    ):
        require(not shared(binding), "COOPERATIVE_QUALIFICATION_ON_LEGACY")
        return set()
    require(binding.HasField("stage") and bool(binding.stage.stage_name), "STAGE_REQUIRED")
    if kind not in MANIPULATION:
        require(not shared(binding), "COOPERATIVE_QUALIFICATION_ON_LEGACY")
        return set()
    carrier_target, carrier_resources = (
        gateway_carrier.qualify(config, construction, binding, robots, require)
        if binding.HasField("carrier")
        else (None, set())
    )
    request = getattr(binding.request, kind)
    joint = kind.startswith("cooperative_") or (
        kind == "loaded_transport" and bool(request.partner_robot_id)
    )
    require(shared(binding) == joint, "COOPERATIVE_QUALIFICATION_REQUIRED")
    require(not binding.HasField("lift"), "MANIPULATION_LIFT_FORBIDDEN")
    require(
        kind == "loaded_transport" or not binding.HasField("target_pose"),
        "MANIPULATION_POSE_FORBIDDEN",
    )
    destination = request.destination_name if kind in {"place", "cooperative_place"} else ""
    members = [(binding.robot_id, request.grasp_name)]
    if joint:
        q = binding.cooperative
        require(not binding.HasField("manipulation"), "AMBIGUOUS_MANIPULATION_QUALIFICATION")
        require(
            q.partner_robot_id == request.partner_robot_id
            and q.partner_robot_id in robots
            and q.partner_robot_id != binding.robot_id
            and q.partner_manifest_activation_generation > 0
            and len(q.partner_manifest_sha256) == 32
            and bool(q.partner_manifest_version),
            "PARTNER_QUALIFICATION_BINDING",
        )
        members.append((q.partner_robot_id, request.partner_grasp_name))
    else:
        require(binding.HasField("manipulation"), "MANIPULATION_QUALIFICATION_REQUIRED")
    required = {f"asset.{request.part_name}"} | carrier_resources
    for robot_id, grasp in members:
        robot = robots[robot_id].robot_name
        require(robot in {"A1", "L1", "S1"}, "ARM_REQUIRED")
        q = qualification(binding, robot_id)
        gateway_manipulation.qualify_reading(
            config,
            construction,
            mechanisms,
            q,
            robot,
            request.part_name,
            grasp,
            destination,
            require,
            collective=joint,
            carrier_target=carrier_target,
        )
        required.update({f"robot.{UUID(bytes=robot_id)}", f"mechanism.{robot}.arm"})
        required.update(f"mate.{name}" for name in q.additional_mate_names)
    if joint:
        require(
            {robots[r].robot_name for r, _ in members} == {"A1", "L1"}, "COOPERATIVE_PAIR_REQUIRED"
        )
        require(
            binding.cooperative.primary.grasp_index != binding.cooperative.partner.grasp_index,
            "DISTINCT_GRASPS_REQUIRED",
        )
        require(
            binding.cooperative.primary.additional_mate_names
            == binding.cooperative.partner.additional_mate_names,
            "COOPERATIVE_MATE_BINDING",
        )
        require(
            binding.cooperative.primary.max_wall_duration_ns
            == binding.cooperative.partner.max_wall_duration_ns,
            "COOPERATIVE_WALL_BOUND",
        )
    if destination:
        q = qualification(binding, binding.robot_id)
        required.add(
            f"support.{carrier_target.name}"
            if carrier_target
            else f"support.{q.support_target_name}"
            if q.support_target_name
            else f"mate.{destination}"
        )
    if kind == "loaded_transport":
        require(binding.max_speed_m_s <= 0.12, "LOADED_SPEED_BOUND")
        required.add(f"zone.{request.destination_zone}")
    return required


def check_authority(owner, command, rule, require, *, advancement):
    require(command.stage_name == rule.binding.stage.stage_name, "STAGE_BINDING_SCOPE")
    binding = rule.binding
    service = binding.HasField("service")
    carrier = binding.HasField("carrier")
    require(
        len(command.participants) == (2 if shared(binding) or service or carrier else 1),
        "PARTICIPANT_AUTHORITY_REQUIRED",
    )
    for index, participant in enumerate(command.participants):
        expected_id = (
            binding.robot_id
            if index == 0
            else (
                binding.carrier.carrier_robot_id
                if carrier
                else binding.service.recipient_robot_id
                if service
                else binding.cooperative.partner_robot_id
            )
        )
        expected_generation = (
            binding.manifest_activation_generation
            if index == 0
            else (
                binding.carrier.carrier_manifest_activation_generation
                if carrier
                else binding.service.recipient_manifest_activation_generation
                if service
                else binding.cooperative.partner_manifest_activation_generation
            )
        )
        expected_manifest = (
            binding.manifest_sha256
            if index == 0
            else (
                binding.carrier.carrier_manifest_sha256
                if carrier
                else binding.service.recipient_manifest_sha256
                if service
                else binding.cooperative.partner_manifest_sha256
            )
        )
        require(
            participant.robot_id == expected_id
            and participant.manifest_activation_generation == expected_generation
            and participant.manifest_sha256 == expected_manifest,
            "PARTICIPANT_MANIFEST_SCOPE",
        )
    # Grants are the durable monotonic fence journal. They are written only by
    # the authenticated operator; driver retries cannot advance this history.
    previous = [
        r.command
        for r in owner.grants.values()
        if r.command.schema_version in {COMMAND, FULL_COMMAND, gateway_carrier.COMMAND}
    ]
    latest = max(
        [1]
        + [
            c.lease.assignment_fence
            for c in previous
            if owner.skills[c.binding_sha256].binding.task_name == binding.task_name
        ]
    )
    require(
        command.lease.assignment_fence >= latest
        if advancement
        else command.lease.assignment_fence == latest,
        "STALE_ASSIGNMENT_AUTHORITY",
    )
    for participant in command.participants:
        old = [p for c in previous for p in c.participants if p.robot_id == participant.robot_id]
        for field in ("robot_revision", "resource_fence"):
            latest = max([getattr(p, field) for p in old] or [1])
            value = getattr(participant, field)
            require(
                value >= latest if advancement else value == latest, "STALE_PARTICIPANT_AUTHORITY"
            )


def submit(owner, command):
    from engram_swarm.controllers.manipulation import CooperativeManipulationCommand
    from engram_swarm.controllers.transport import LoadedTransportCommand

    binding = owner.skills[command.binding_sha256].binding
    kind = command.request.WhichOneof("operation")
    request = getattr(command.request, kind)
    names = [owner.robots[command.robot_id].robot_name]
    if shared(binding):
        names.append(owner.robots[binding.cooperative.partner_robot_id].robot_name)
    execution = str(UUID(bytes=command.execution_id))
    if kind == "loaded_transport":
        if binding.HasField("carrier"):
            names = [binding.carrier.carrier_name]
        return owner.world.submit_transport(
            LoadedTransportCommand(
                execution,
                tuple(names),
                request.part_name,
                request.destination_zone,
                command.max_duration_ticks,
                command.max_speed_m_s,
                request.reverse,
            )
        )
    return owner.world.submit_mechanism(
        CooperativeManipulationCommand(
            execution,
            tuple(names),
            "pickup" if kind == "cooperative_pickup" else "place",
            request.part_name,
            (binding.cooperative.primary.grasp_index, binding.cooperative.partner.grasp_index),
            request.destination_name if kind == "cooperative_place" else None,
            command.max_duration_ticks,
            tuple(binding.cooperative.primary.additional_mate_names),
        )
    )

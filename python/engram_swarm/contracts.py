"""Closed model-intent decoder; decoding grants no authority or physical success.

JSON follows canonical protobuf JSON (base64 UUID bytes, decimal uint64 strings).
The authenticated mission owner still checks current scope, policy, revision,
capability and reservations before creating a command.
"""

from __future__ import annotations

import base64
import json
import math
import re
from uuid import UUID

from google.protobuf import json_format
from google.protobuf.message import DecodeError

from engram.demo.v1 import swarm_pb2 as wire


MAX_FRAME_BYTES = 1_048_576
INTENT_VERSION = "engram.swarm-demo/intent.v1"
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._:-]{0,127}\Z")


class ContractError(ValueError):
    """Stable public error without echoing untrusted input or private details."""

    code = "INVALID_ARGUMENT"

    def __init__(self):
        super().__init__(self.code)


def _require(condition: bool) -> None:
    if not condition:
        raise ContractError()


def _uuid(value: bytes) -> str:
    _require(len(value) == 16)
    identifier = UUID(bytes=value)
    _require(identifier.version == 7)
    return str(identifier)


def _name(value: str) -> None:
    _require(NAME.fullmatch(value) is not None)


def _pairs(items):
    result = {}
    for key, value in items:
        _require(key not in result)
        result[key] = value
    return result


def _nonfinite(_value):
    raise ContractError()


def _json_names(document, descriptor) -> None:
    # Protobuf accepts snake_case aliases. At this security boundary, one exact
    # JSON spelling prevents two keys from silently overwriting the same field.
    _require(isinstance(document, dict))
    fields = {field.json_name: field for field in descriptor.fields}
    for name, value in document.items():
        _require(name in fields)
        field = fields[name]
        values = value if field.is_repeated else [value]
        _require(isinstance(values, list))
        for child in values:
            if field.message_type is not None:
                _json_names(child, field.message_type)
            elif field.type in {field.TYPE_UINT64, field.TYPE_FIXED64}:
                _require(
                    isinstance(child, str)
                    and re.fullmatch(r"0|[1-9][0-9]{0,19}", child) is not None
                )
            elif field.type == field.TYPE_BYTES:
                _require(isinstance(child, str))
                _require(base64.b64encode(base64.b64decode(child, validate=True)).decode() == child)
            elif field.type == field.TYPE_STRING:
                _require(isinstance(child, str))


def decode_intent_json(payload: bytes) -> wire.WorkerIntent:
    """Reject duplicate/unknown fields, invalid identity, missing intent and bounds."""
    _require(0 < len(payload) <= MAX_FRAME_BYTES)
    try:
        document = json.loads(payload, object_pairs_hook=_pairs, parse_constant=_nonfinite)
        _json_names(document, wire.WorkerIntent.DESCRIPTOR)
        intent = json_format.ParseDict(document, wire.WorkerIntent(), ignore_unknown_fields=False)
    except (ValueError, TypeError, RecursionError, json_format.ParseError):
        raise ContractError() from None
    return _validate_intent(intent)


def decode_intent_wire(payload: bytes) -> wire.WorkerIntent:
    """Decode canonical protobuf bytes without duplicate or unknown fields."""
    return _validate_intent(_decode_wire(payload, wire.WorkerIntent))


def _decode_wire(payload, cls):
    _require(0 < len(payload) <= MAX_FRAME_BYTES)
    try:
        message = cls.FromString(payload)
        known = cls()
        known.CopyFrom(message)
        known.DiscardUnknownFields()
        # This new unreleased boundary accepts one canonical encoding. Besides
        # unknowns this rejects duplicate fields/oneofs, overlong varints and
        # last-wins merges before any authority or observation is considered.
        _require(known.SerializeToString(deterministic=True) == payload)
    except (DecodeError, RecursionError):
        raise ContractError() from None
    return message


def _skill(request, *, construction=False, full=False) -> None:
    skill = request.WhichOneof("operation")
    legacy = {"navigate", "park", "lift", "pickup", "place"}
    shared = {"cooperative_pickup", "cooperative_place", "loaded_transport"}
    _require(
        skill in legacy
        or construction
        and skill in shared
        or full
        and skill in {"battery_exchange", "inspect"}
    )
    if skill == "battery_exchange":
        value = request.battery_exchange
        _uuid(value.recipient_robot_id)
        _name(value.replacement_pack_name)
        _name(value.depleted_cradle_name)
        return
    if skill == "inspect":
        _name(request.inspect.assembly_name)
        return
    if skill in shared:
        value = getattr(request, skill)
        _name(value.part_name)
        _name(value.grasp_name)
        if skill != "loaded_transport" or value.partner_robot_id:
            _uuid(value.partner_robot_id)
            _name(value.partner_grasp_name)
            _require(value.grasp_name != value.partner_grasp_name)
        else:
            _require(not value.partner_grasp_name)
        if skill == "cooperative_place":
            _name(value.destination_name)
        elif skill == "loaded_transport":
            _name(value.destination_zone)
        return
    if skill in {"pickup", "place"}:
        value = getattr(request, skill)
        _name(value.part_name)
        _name(value.grasp_name)
        if skill == "place":
            _name(value.destination_name)
        return
    zone = (
        request.lift.target_name
        if skill == "lift"
        else request.navigate.destination_zone
        if skill == "navigate"
        else request.park.parking_zone
    )
    _name(zone)


def _validate_intent(intent: wire.WorkerIntent) -> wire.WorkerIntent:
    construction = intent.schema_version == "engram.swarm-demo/intent.v2"
    _require(construction or intent.schema_version == INTENT_VERSION)
    _uuid(intent.mission_id)
    _name(intent.idempotency_key)
    _require(1 <= len(intent.expected_revisions) <= 32)
    aggregates = set()
    for entry in intent.expected_revisions:
        _name(entry.aggregate)
        _require(entry.aggregate not in aggregates)
        aggregates.add(entry.aggregate)
    operation = intent.WhichOneof("operation")
    if operation in {"assignment", "skill"}:
        request = getattr(intent, operation)
        _name(request.task_name)
        robot = _uuid(request.robot_id)
        _require(aggregates == {f"task.{request.task_name}", f"robot.{robot}"})
        if operation == "skill":
            if construction:
                _name(request.stage_name)
            else:
                _require(not request.stage_name)
            kind = request.request.WhichOneof("operation")
            _require(kind != "battery_exchange" or not construction)
            _require(kind != "inspect" or construction)
            _skill(
                request.request,
                construction=construction,
                full=kind in {"battery_exchange", "inspect"},
            )
        else:
            _require(not construction)
    elif operation == "cooperative_consent":
        _require(construction)
        consent = intent.cooperative_consent
        _name(consent.task_name)
        if consent.stage_name:
            _name(consent.stage_name)
        primary = _uuid(consent.primary_robot_id)
        partner = _uuid(consent.partner_robot_id)
        _require(primary != partner)
        _require(aggregates == {f"task.{consent.task_name}", f"robot.{partner}"})
    elif operation == "cancel":
        _require(not construction)
        execution = _uuid(intent.cancel.execution_id)
        _require(aggregates == {f"execution.{execution}"})
        reason = intent.cancel.reason
        _require(bool(reason) and reason == reason.strip() and len(reason.encode()) <= 1024)
    else:
        raise ContractError()
    return intent


def _scope(scope) -> None:
    for value in (scope.tenant_id, scope.site_id, scope.mission_id, scope.run_id):
        _uuid(value)
    _name(scope.purpose)


def decode_command_wire(payload: bytes) -> wire.SkillCommand:
    """Validate structure only; the gateway must authenticate/recheck every grant."""
    command = _decode_wire(payload, wire.SkillCommand)
    full = command.schema_version in {
        "engram.swarm-demo/command.v6",
        "engram.swarm-demo/command.v7",
    }
    construction = full or command.schema_version == "engram.swarm-demo/command.v5"
    if construction:
        kind = command.request.WhichOneof("operation")
        if full and kind == "battery_exchange":
            _require(not command.stage_name)
        elif not (full and kind == "navigate" and not command.stage_name):
            _name(command.stage_name)
        _participants(command)
    else:
        _require(not command.stage_name and not command.participants)
        _require(
            command.schema_version
            == (
                "engram.swarm-demo/command.v3"
                if command.request.WhichOneof("operation") in {"pickup", "place"}
                else "engram.swarm-demo/command.v1"
            )
        )
    _scope(command.scope)
    for value in (command.execution_id, command.decision_id, command.robot_id):
        _uuid(value)
    for digest in (command.scene_sha256, command.binding_sha256, command.intent_sha256):
        _require(len(digest) == 32)
    _require(command.run_epoch > 0 and command.max_duration_ticks > 0)
    _require(math.isfinite(command.max_speed_m_s) and command.max_speed_m_s > 0)
    _require(command.evidence_class == "SIMULATED")
    _skill(command.request, construction=construction, full=full)
    lease = command.lease
    _uuid(lease.lease_id)
    _uuid(lease.gateway_boot_id)
    _require(
        lease.coordinator_generation > 0 and lease.assignment_fence > 0 and lease.policy_epoch > 0
    )
    _require(0 < lease.duration_ns <= lease.expires_monotonic_ns)
    _require(0 < len(lease.resources) <= 64)
    _require(list(lease.resources) == sorted(set(lease.resources)))
    for resource in lease.resources:
        _name(resource)
    return command


def _participants(command):
    kind = command.request.WhichOneof("operation")
    shared = kind in {"cooperative_pickup", "cooperative_place"} or (
        kind == "loaded_transport" and bool(command.request.loaded_transport.partner_robot_id)
    )
    expected = [command.robot_id]
    if kind == "battery_exchange":
        _require(command.robot_id != command.request.battery_exchange.recipient_robot_id)
        expected.append(command.request.battery_exchange.recipient_robot_id)
    elif shared:
        request = getattr(command.request, kind)
        _require(command.robot_id != request.partner_robot_id)
        expected.append(request.partner_robot_id)
    elif (
        command.schema_version == "engram.swarm-demo/command.v7" and len(command.participants) == 2
    ):
        # Structural decoding only. The native grant owner must bind this exact
        # second participant to the frozen carrier qualifier and current fences.
        _require(kind in {"pickup", "place", "loaded_transport"})
        _require(command.participants[1].robot_id != command.robot_id)
        expected.append(command.participants[1].robot_id)
    _require([p.robot_id for p in command.participants] == expected)
    _require(len({p.actor_id for p in command.participants}) == len(expected))
    for index, participant in enumerate(command.participants):
        _uuid(participant.robot_id)
        _uuid(participant.actor_id)
        _require(
            participant.robot_revision > 0
            and participant.resource_fence > 0
            and participant.manifest_activation_generation > 0
            and len(participant.manifest_sha256) == 32
        )
        if index:
            _uuid(participant.consent_event_id)
        else:
            _require(not participant.consent_event_id)


def decode_observation_wire(payload: bytes) -> wire.RobotObservation:
    """Validate a public sensor report; neither the agent nor this decoder verifies effects."""
    observed = _decode_wire(payload, wire.RobotObservation)
    _require(
        observed.schema_version
        in {"engram.swarm-demo/observation.v1", "engram.swarm-demo/observation.v2"}
    )
    if observed.schema_version == "engram.swarm-demo/observation.v2":
        _require(
            observed.WhichOneof("reading") == "joints"
            or (not observed.available and observed.WhichOneof("reading") is None)
        )
    _scope(observed.scope)
    for value in (observed.observation_id, observed.robot_id):
        _uuid(value)
    if observed.execution_id:
        _uuid(observed.execution_id)
    _name(observed.sensor_name)
    clock = observed.sample_time
    _require(clock.run_id == observed.scope.run_id and clock.epoch > 0)
    _require(0 < clock.dt_numerator <= clock.dt_denominator)
    _require(observed.valid_for_ticks > 0)
    _require(len(observed.source_profile_sha256) == len(observed.evidence_sha256) == 32)
    _require(observed.evidence_class == "SIMULATED")
    reading = observed.WhichOneof("reading")
    if not observed.available:
        _require(reading is None)
        return observed
    _require(reading in {"odometry", "proximity", "joints"})
    if reading == "odometry":
        odometry = observed.odometry
        pose = odometry.pose
        values = (
            pose.x_m,
            pose.y_m,
            pose.z_m,
            pose.qx,
            pose.qy,
            pose.qz,
            pose.qw,
            odometry.speed_m_s,
            odometry.position_uncertainty_m,
            odometry.yaw_rate_rad_s,
        )
        _require(all(math.isfinite(value) for value in values))
        _require(abs(sum(value * value for value in values[3:7]) - 1) <= 1e-6)
        _require(odometry.speed_m_s >= 0 and odometry.position_uncertainty_m >= 0)
    elif reading == "joints":
        joints = observed.joints
        count = len(joints.joint_names)
        _require(1 <= count <= 6 and len(set(joints.joint_names)) == count)
        for name in joints.joint_names:
            _name(name)
        for values in (joints.positions, joints.velocities, joints.efforts):
            _require(len(values) == count and all(math.isfinite(v) for v in values))
    else:
        proximity = observed.proximity
        _name(proximity.frame_name)
        _require(math.isfinite(proximity.range_m) and math.isfinite(proximity.max_range_m))
        _require(0 <= proximity.range_m <= proximity.max_range_m and proximity.max_range_m > 0)
    return observed

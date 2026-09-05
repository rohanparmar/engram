"""Shape checks for additive operations; never admission, authority or verified effects."""

import hashlib
import math

from engram.v1.homewalk_operations_pb2 import HomewalkOperation
from engram.homewalk_demo import (
    ContractError,
    _decode_closed,
    _ids,
    _opaque_id,
    _require,
    _selections,
    _uuid_v7,
    _validate_failure,
)

OPERATION_VERSION = "engram.homewalk-operations/v2"


def decode_operation(wire: bytes) -> HomewalkOperation:
    """Decode the new critical-field profile without reconstructing signed Events."""
    operation = _decode_closed(wire, HomewalkOperation)
    _require(operation.contract_version == OPERATION_VERSION, "unsupported_contract")
    kind = operation.WhichOneof("body")
    if kind == "episode_query":
        _require(_uuid_v7(operation.episode_query.episode_id))
    elif kind == "episode_read":
        _episode_read(operation.episode_read)
    elif kind == "world_query":
        _world_query(operation.world_query)
    elif kind == "world_read":
        _world_read(operation.world_read)
    elif kind == "procedure_candidate":
        _procedure_candidate(operation.procedure_candidate)
    elif kind == "procedure_validation":
        _procedure_validation(operation.procedure_validation)
    elif kind == "procedure_activation":
        _procedure_activation(operation.procedure_activation)
    elif kind == "procedure_read":
        _procedure_read(operation.procedure_read)
    elif kind == "applicability_query":
        _applicability_query(operation.applicability_query)
    elif kind == "applicability_read":
        _applicability_read(operation.applicability_read)
    elif kind == "simulator_command":
        _simulator_command(operation.simulator_command)
    elif kind == "simulator_receipt":
        _simulator_receipt(operation.simulator_receipt)
    elif kind == "candidate_batch":
        _candidate_batch(operation.candidate_batch)
    elif kind == "failure":
        _validate_failure(operation.failure)
    else:
        raise ContractError("invalid_argument")
    return operation


def operation_sha256(wire: bytes) -> bytes:
    """Identity of exact operation bytes, never a canonical Event hash."""
    decode_operation(wire)
    return hashlib.sha256(b"ENGRAM\0HOMEWALK_OPERATION\0V1\0" + wire).digest()


def decode_reply(wire: bytes, request_wire: bytes, expected_scope) -> HomewalkOperation:
    """Correlate a successful reply, not authentication or verified side effects."""
    _scope(expected_scope)
    request = decode_operation(request_wire)
    reply = decode_operation(wire)
    kind, result = request.WhichOneof("body"), reply.WhichOneof("body")
    if kind == "world_query" and result == "world_read":
        query, read = request.world_query, reply.world_read
        _require(read.request_sha256 == operation_sha256(request_wire), "digest_conflict")
        _require(
            [view.format for view in read.compilation.views] == list(query.query.output_formats)
            if read.HasField("compilation")
            else list(query.query.output_formats) == [1]
        )
        _require(
            read.scope == expected_scope
            and all(key.scope == expected_scope for key in query.targets)
            and len(wire) <= query.max_bytes
            and len(read.items) <= query.max_items
            and [item.key for item in read.items] == list(query.targets)
            and (
                [item.key for item in read.before_items] == list(query.targets)
                if query.mode == 3
                else not read.before_items
            )
        )
        for items, cut_name in (
            (read.items, "recorded_as_of"),
            (read.before_items, "before_recorded_as_of"),
        ):
            for item in items:
                if item.HasField("belief"):
                    validity, at = item.belief.valid_time, _time_key(query.world_at)
                    _require(
                        _time_key(validity.start) <= at
                        and (not validity.HasField("end") or at < _time_key(validity.end))
                    )
                if item.HasField("recorded_at") and query.HasField(cut_name):
                    _require(_time_key(item.recorded_at) <= _time_key(getattr(query, cut_name)))
                _require(
                    all(
                        view.freshness_profile == query.freshness_profile
                        for view in item.observations
                    )
                )
    elif kind == "episode_query" and result == "episode_read":
        _require(
            request.episode_query.episode_id == reply.episode_read.episode_id
            and reply.episode_read.scope == expected_scope
        )
    elif (
        kind in ("procedure_candidate", "procedure_validation", "procedure_activation")
        and result == "procedure_read"
    ):
        source, read = getattr(request, kind), reply.procedure_read
        _require(read.request_sha256 == operation_sha256(request_wire), "digest_conflict")
        _require(
            source.candidate_id == read.candidate_id
            and source.source == read.source
            and read.scope == expected_scope
        )
        if kind == "procedure_activation":
            _require(source.simulation_scope == expected_scope)
    elif kind == "applicability_query" and result == "applicability_read":
        query, read = request.applicability_query, reply.applicability_read
        _require(read.request_sha256 == operation_sha256(request_wire), "digest_conflict")
        _require(
            all(
                p.candidate_id in query.candidate_ids and p.scope == expected_scope
                for p in read.procedures
            )
            and _time_key(read.expires_at) > _time_key(query.evaluated_at)
        )
    elif kind == "simulator_command" and result == "simulator_receipt":
        command, receipt = request.simulator_command, reply.simulator_receipt
        _require(command.command_sha256 == receipt.command_sha256, "digest_conflict")
        _require(
            command.execution_id == receipt.execution_id
            and (command.operation != 3 or receipt.cancellation_receipt_event_id)
            and (
                command.operation != 4
                or receipt.observation_cursor - command.observation_cursor
                == len(receipt.observations)
            )
        )
    else:
        raise ContractError("invalid_argument")
    return reply


def _optional_ids(values):
    return not values or _ids(values)


def _timestamp(value):
    _require(
        -62_135_596_800 <= value.seconds <= 253_402_300_799 and 0 <= value.nanos < 1_000_000_000
    )


def _time_key(value):
    return value.seconds, value.nanos


def _interval(value):
    _require(value.HasField("start"))
    _timestamp(value.start)
    if value.HasField("end"):
        _timestamp(value.end)
        _require(_time_key(value.start) < _time_key(value.end))


def _scope(value):
    _require(
        _uuid_v7(value.tenant_id)
        and _uuid_v7(value.site_id)
        and _opaque_id(value.purpose)
        and 1 <= value.privacy_class <= 6
        and all(
            not identity or _uuid_v7(identity)
            for identity in (
                value.organization_id,
                value.household_id,
                value.user_id,
                value.robot_id,
                value.task_id,
            )
        )
        and len(value.visibility_groups) <= 256
        and all(_opaque_id(group) for group in value.visibility_groups)
        and all(a < b for a, b in zip(value.visibility_groups, value.visibility_groups[1:]))
    )
    if value.HasField("valid_time"):
        _interval(value.valid_time)


def _artifact(value, kind):
    _require(
        value.HasField("artifact")
        and value.kind == kind
        and 1 <= kind <= 14
        and _opaque_id(value.artifact.name)
        and _opaque_id(value.artifact.version)
        and len(value.artifact.content_hash) == 32
        and value.hash_profile == {9: 2, 10: 3}.get(kind, 1)
    )


def _artifacts(values, kinds):
    _require(len(values) == len(kinds))
    for value, kind in zip(values, kinds):
        _artifact(value, kind)


def _episode_read(value):
    import unicodedata

    _require(
        _uuid_v7(value.episode_id)
        and _uuid_v7(value.task_id)
        and _uuid_v7(value.planner_session_id)
        and value.revision > 0
        and 1 <= len(value.goal.encode()) <= 2048
        and all(unicodedata.category(c) != "Cc" for c in value.goal)
        and _optional_ids(value.entity_ids)
        and _optional_ids(value.retrieved_item_ids)
        and _optional_ids(value.unfinished_commitment_ids)
        and len(value.memory_snapshot_sha256) <= 256
        and all(len(h) == 32 for h in value.memory_snapshot_sha256)
        and all(
            a < b for a, b in zip(value.memory_snapshot_sha256, value.memory_snapshot_sha256[1:])
        )
        and len(value.steps) <= 256
        and value.HasField("scope")
    )
    _scope(value.scope)
    _selections(value.initial_observations)
    _artifacts(value.planner_artifacts, [1, 2, 3, 4])
    executions = set()
    for step in value.steps:
        _require(
            step.execution_id not in executions
            and _uuid_v7(step.proposal_id)
            and _uuid_v7(step.decision_id)
            and _uuid_v7(step.execution_id)
            and 1 <= step.termination <= 5
            and 1 <= step.effect_verdict <= 3
            and (not step.outcome_id or _uuid_v7(step.outcome_id))
            and (step.termination not in (2, 3, 4) or step.outcome_id)
            and (step.termination != 1 or not step.outcome_id)
            and _optional_ids(step.recovery_candidate_ids)
            and (
                step.assessment_revision == 0
                if not step.assessment_event_id
                else _uuid_v7(step.assessment_event_id) and step.assessment_revision > 0
            )
        )
        executions.add(step.execution_id)
        if step.observations:
            _selections(step.observations)
        _require(step.effect_verdict != 2 or step.observations)
        if step.HasField("failure"):
            _validate_failure(step.failure)


PROFILES = {
    name: name.upper() + "_V1"
    for name in (
        "owned_by",
        "normal_location",
        "observed_at",
        "inside",
        "on",
        "in_room",
        "traversable",
    )
}


def _required(value, name):
    _require(value.HasField(name))
    return getattr(value, name)


def _wire(value):
    return value.SerializeToString(deterministic=True)


def _ordered(values):
    return all(a < b for a, b in zip(values, values[1:]))


def _world_key(value):
    _require(
        _uuid_v7(value.subject_entity_id)
        and value.predicate in PROFILES
        and value.projection_profile == PROFILES[value.predicate]
    )
    _scope(_required(value, "scope"))


def _canonical_artifact(value):
    _require(_opaque_id(value.name) and _opaque_id(value.version) and len(value.content_hash) == 32)


def _world_query(value):
    import unicodedata

    query = _required(value, "query")
    context = _required(query, "context")
    privacy = _required(query, "privacy_context")
    allowed = _required(privacy, "allowed_scope")
    _scope(allowed)
    _require(
        _uuid_v7(context.request_id)
        and _uuid_v7(context.principal_id)
        and context.tenant_id == allowed.tenant_id
        and context.site_id == allowed.site_id
        and context.purpose == allowed.purpose
        and context.robot_id == allowed.robot_id
        and (not context.on_behalf_of_id or _uuid_v7(context.on_behalf_of_id))
        and (not context.trace_id or len(context.trace_id) == 16)
        and (not context.span_id or len(context.span_id) == 8)
        and _uuid_v7(query.task_id)
        and (not allowed.task_id or allowed.task_id == query.task_id)
        and 1 <= len(query.task_description.encode()) <= 2048
        and all(unicodedata.category(c) != "Cc" for c in query.task_description)
        and _optional_ids(query.entity_hints)
        and not query.HasField("time_scope")
        and 1 <= query.latency_budget_ms <= 60_000
        and 1 <= query.max_evidence_count <= 256
        and 1 <= query.max_token_budget <= 65_536
        and query.output_formats
        and all(1 <= v <= 3 for v in query.output_formats)
        and _ordered(query.output_formats)
        and allowed.privacy_class in privacy.allowed_privacy_classes
        and all(1 <= v <= 6 for v in privacy.allowed_privacy_classes)
        and _ordered(privacy.allowed_privacy_classes)
        and privacy.allowed_visibility_groups == allowed.visibility_groups
        and _uuid_v7(privacy.policy_context_id)
        and 1 <= len(value.targets) <= 32
        and len(value.targets) <= value.max_items <= 256
        and 1 <= value.max_bytes <= 1_048_576
        and _ordered([_wire(target) for target in value.targets])
    )
    if query.HasField("risk_profile"):
        _canonical_artifact(query.risk_profile)
    if query.HasField("spatial_scope"):
        spatial = query.spatial_scope
        _require(_optional_ids(spatial.place_entity_ids))
        if spatial.HasField("region"):
            region = spatial.region
            _require(
                _opaque_id(region.coordinate_frame)
                and all(
                    math.isfinite(x)
                    for x in (
                        region.min_x_m,
                        region.min_y_m,
                        region.min_z_m,
                        region.max_x_m,
                        region.max_y_m,
                        region.max_z_m,
                    )
                )
                and region.min_x_m <= region.max_x_m
                and region.min_y_m <= region.max_y_m
                and region.min_z_m <= region.max_z_m
            )
    _timestamp(_required(value, "world_at"))
    _artifact(_required(value, "freshness_profile"), 7)
    for target in value.targets:
        _world_key(target)
        _require(target.scope == allowed)
    if value.mode == 1:
        _require(
            not value.HasField("recorded_as_of")
            and not value.HasField("before_recorded_as_of")
            and not query.include_historical_state
        )
    elif value.mode in (2, 3):
        after = _required(value, "recorded_as_of")
        _timestamp(after)
        _require(query.include_historical_state)
        if value.mode == 3:
            before = _required(value, "before_recorded_as_of")
            _timestamp(before)
            _require(_time_key(before) < _time_key(after))
        else:
            _require(not value.HasField("before_recorded_as_of"))
    else:
        raise ContractError("invalid_argument")


def _world_scalar(value, predicate):
    kind = value.WhichOneof("value")
    return (
        kind == "boolean_value"
        if predicate == "traversable"
        else (kind == "entity_id" and _uuid_v7(value.entity_id))
    )


def _duration_ns(value):
    _require(0 <= value.seconds <= 315_576_000_000 and 0 <= value.nanos < 1_000_000_000)
    return value.seconds * 1_000_000_000 + value.nanos


def _observation(value, spatial):
    _selections([_required(value, "source")])
    observed, evaluated = _required(value, "observed_at"), _required(value, "evaluated_at")
    _timestamp(observed)
    _timestamp(evaluated)
    age = (evaluated.seconds - observed.seconds) * 1_000_000_000 + evaluated.nanos - observed.nanos
    _require(
        _duration_ns(_required(value, "age")) == age
        and 1 <= value.freshness_decision <= 6
        and len(value.independent_root_sha256) == 32
    )
    _duration_ns(_required(value, "clock_uncertainty"))
    _artifact(_required(value, "freshness_profile"), 7)
    if value.HasField("clock_qualification"):
        _artifact(value.clock_qualification, 11)
    if value.HasField("frame_qualification"):
        _artifact(value.frame_qualification, 12)
    _require(
        value.freshness_decision != 1
        or (
            value.HasField("clock_qualification")
            and (not spatial or value.HasField("frame_qualification"))
        )
    )


def _world_items(values, expected_scope, read_at):
    _require(1 <= len(values) <= 32)
    previous = None
    for item in values:
        key = _required(item, "key")
        _world_key(key)
        key_wire = _wire(key)
        _require(key.scope == expected_scope and (previous is None or previous < key_wire))
        previous = key_wire
        if not item.HasField("belief"):
            _require(
                not item.history_id
                and not item.projection_revision
                and not item.HasField("recorded_at")
                and not item.observations
                and not item.identity_alternative_ids
            )
            continue
        belief = item.belief
        _require(
            _uuid_v7(item.history_id)
            and item.projection_revision > 0
            and _optional_ids(item.identity_alternative_ids)
            and _uuid_v7(belief.belief_id)
            and belief.subject_entity_id == key.subject_entity_id
            and belief.predicate == key.predicate
            and belief.site_id == expected_scope.site_id
            and belief.HasField("scope")
            and belief.scope == expected_scope
            and belief.privacy_class == expected_scope.privacy_class
            and 1 <= belief.status <= 7
            and math.isfinite(belief.probability)
            and 0 <= belief.probability <= 1
            and not belief.HasField("actionability_summary")
            and len(belief.alternative_values) <= 256
            and all(_world_scalar(v, key.predicate) for v in belief.alternative_values)
            and _ordered([_wire(v) for v in belief.alternative_values])
            and _optional_ids(belief.supporting_claim_ids)
            and _optional_ids(belief.contradicting_claim_ids)
            and belief.independent_evidence_count <= 256
            and len(belief.dominant_evidence_roots) <= 256
            and all(1 <= len(v) <= 64 for v in belief.dominant_evidence_roots)
            and _ordered(belief.dominant_evidence_roots)
            and 1 <= len(item.observations) <= 256
        )
        if belief.HasField("selected_value"):
            _require(
                _world_scalar(belief.selected_value, key.predicate)
                and belief.status not in (1, 4, 7)
                and belief.supporting_claim_ids
            )
        if belief.status == 4:
            _require(len(belief.alternative_values) >= 2)
        if belief.status == 7:
            _require(not belief.alternative_values)
        _interval(_required(belief, "valid_time"))
        if key.predicate == "traversable":
            _require(belief.valid_time.HasField("end"))
        _timestamp(_required(belief, "computed_at"))
        _timestamp(_required(item, "recorded_at"))
        _require(
            _time_key(item.recorded_at) <= _time_key(read_at)
            and _time_key(belief.computed_at) <= _time_key(read_at)
        )
        _canonical_artifact(_required(belief, "projection_version"))
        _canonical_artifact(_required(belief, "adjudicator_version"))
        source_keys = []
        for view in item.observations:
            _observation(view, key.predicate not in ("owned_by", "normal_location"))
            _require(view.evaluated_at == read_at)
            source_keys.append((view.source.event_id, view.source.evidence_ref_ordinal))
        _require(_ordered(source_keys))


def _world_read(value):
    _require(len(value.request_sha256) == 32 and len(value.snapshot_sha256) == 32)
    expected_scope = _required(value, "scope")
    _scope(expected_scope)
    _timestamp(_required(value, "read_at"))
    _artifact(_required(value, "projection"), 13)
    _world_items(value.items, expected_scope, value.read_at)
    if value.before_items:
        _world_items(value.before_items, expected_scope, value.read_at)
    if value.HasField("compilation"):
        _compiled(value.compilation, value.read_at)
    unsigned = type(value)()
    unsigned.CopyFrom(value)
    unsigned.ClearField("snapshot_sha256")
    _require(
        hashlib.sha256(b"ENGRAM\0HOMEWALK_WORLD_READ\0V1\0" + _wire(unsigned)).digest()
        == value.snapshot_sha256,
        "digest_conflict",
    )


def _compiled(value, read_at):
    _canonical_artifact(_required(value, "compiler"))
    _timestamp(_required(value, "expires_at"))
    _require(
        _time_key(value.expires_at) > _time_key(read_at)
        and 1 <= len(value.views) <= 3
        and _ordered([view.format for view in value.views])
    )
    for view in value.views:
        _require(
            view.format in (1, 2, 3)
            and view.mime_type
            == ("text/plain; charset=utf-8" if view.format == 2 else "application/json")
            and 1 <= len(view.content) <= 1_048_576
            and len(view.content_hash) == 32
        )
        try:
            view.content.decode("utf-8")
        except UnicodeDecodeError:
            valid_utf8 = False
        else:
            valid_utf8 = True
        _require(valid_utf8)
        _require(hashlib.sha256(view.content).digest() == view.content_hash, "digest_conflict")


def _simulation_target(value):
    _require(
        value.adapter_version == "engram.homewalk-simulator/v1"
        and value.provenance == "SIMULATED"
        and _uuid_v7(value.robot_id)
    )
    for name, kind in (
        ("procedure", 9),
        ("binding", 10),
        ("robot_manifest", 6),
        ("scene", 5),
        ("runtime", 2),
        ("recovery_profile", 8),
    ):
        _artifact(_required(value, name), kind)


def _procedure_candidate(value):
    _require(
        _uuid_v7(value.candidate_id)
        and _uuid_v7(value.source_episode_id)
        and _optional_ids(value.source_outcome_ids)
    )
    _artifact(_required(value, "source"), 9)
    _selections(value.source_evidence)


def _procedure_validation(value):
    _require(
        _uuid_v7(value.candidate_id)
        and _uuid_v7(value.execution_id)
        and _uuid_v7(value.outcome_id)
        and 1 <= value.effect_verdict <= 3
        and len(value.failures) <= 16
        and (value.effect_verdict != 2 or not value.failures)
    )
    target = _required(value, "target")
    _simulation_target(target)
    _artifact(_required(value, "source"), 9)
    _require(value.source == target.procedure)
    _selections(value.independent_observations)
    _timestamp(_required(value, "evaluated_at"))
    for failure in value.failures:
        _validate_failure(failure)


def _procedure_activation(value):
    _require(
        _uuid_v7(value.candidate_id)
        and _uuid_v7(value.validation_event_id)
        and _uuid_v7(value.approval_event_id)
        and value.validation_event_id != value.approval_event_id
    )
    _artifact(_required(value, "source"), 9)
    _artifact(_required(value, "recovery_profile"), 8)
    _scope(_required(value, "simulation_scope"))


def _procedure_read(value):
    _require(not value.request_sha256 or len(value.request_sha256) == 32)
    _require(
        _uuid_v7(value.candidate_id)
        and value.revision > 0
        and 1 <= value.lifecycle <= 6
        and _optional_ids(value.validation_event_ids)
        and _optional_ids(value.activation_event_ids)
        and _optional_ids(value.invalidation_event_ids)
        and (value.lifecycle not in (3, 4) or value.validation_event_ids)
        and (value.lifecycle != 4 or value.activation_event_ids)
        and (value.lifecycle != 6 or value.invalidation_event_ids)
    )
    _artifact(_required(value, "source"), 9)
    _scope(_required(value, "scope"))


def _applicability_query(value):
    _require(
        _uuid_v7(value.task_id)
        and len(value.memory_snapshot_sha256) == 32
        and _ids(value.candidate_ids)
    )
    _artifact(_required(value, "robot_manifest"), 6)
    _artifact(_required(value, "recovery_profile"), 8)
    _timestamp(_required(value, "evaluated_at"))


def _applicability_read(value):
    _require(
        len(value.request_sha256) == 32
        and 1 <= value.decision <= 6
        and len(value.procedures) <= 256
        and len(value.unmet_conditions) <= 16
        and _ordered([p.candidate_id for p in value.procedures])
    )
    _timestamp(_required(value, "expires_at"))
    for procedure in value.procedures:
        _require(not procedure.request_sha256)
        _procedure_read(procedure)
    for failure in value.unmet_conditions:
        _validate_failure(failure)
    _require(
        (
            value.procedures
            and not value.unmet_conditions
            and all(p.lifecycle == 4 for p in value.procedures)
        )
        if value.decision == 1
        else value.unmet_conditions
    )


def _bound_parameter(value):
    _require(
        1 <= len(value.name) <= 64
        and "a" <= value.name[0] <= "z"
        and all("a" <= c <= "z" or "0" <= c <= "9" or c == "_" for c in value.name)
    )
    scalar = _required(value, "value")
    kind = scalar.WhichOneof("value")
    _require(
        (kind == "entity_id" and _uuid_v7(scalar.entity_id))
        or kind == "boolean_value"
        or (kind == "integer_value" and -1_000_000_000 <= scalar.integer_value <= 1_000_000_000)
    )


def _simulator_command(value):
    _require(
        _uuid_v7(value.execution_id)
        and len(value.command_sha256) == 32
        and _opaque_id(value.idempotency_key)
        and 1 <= value.operation <= 4
    )
    if value.operation == 1:
        _require(
            _uuid_v7(value.proposal_id)
            and _uuid_v7(value.decision_id)
            and not value.cancellation_id
            and value.observation_cursor == 0
            and len(value.parameters) <= 32
            and _ordered([p.name for p in value.parameters])
        )
        _simulation_target(_required(value, "target"))
        _timestamp(_required(value, "deadline"))
        for parameter in value.parameters:
            _bound_parameter(parameter)
        unsigned = type(value)()
        unsigned.CopyFrom(value)
        unsigned.ClearField("command_sha256")
        _require(
            hashlib.sha256(b"ENGRAM\0HOMEWALK_SIMULATOR_COMMAND\0V1\0" + _wire(unsigned)).digest()
            == value.command_sha256,
            "digest_conflict",
        )
    else:
        _require(
            not value.proposal_id
            and not value.decision_id
            and not value.HasField("target")
            and not value.parameters
            and not value.HasField("deadline")
            and (value.operation == 4 or value.observation_cursor == 0)
            and (
                _uuid_v7(value.cancellation_id)
                if value.operation == 3
                else not value.cancellation_id
            )
        )


def _simulator_receipt(value):
    _require(value.termination not in (2, 3, 4) or value.outcome_id)
    _require(
        _uuid_v7(value.execution_id)
        and len(value.command_sha256) == 32
        and value.receipt_revision > 0
        and value.provenance == "SIMULATED"
        and 1 <= value.phase <= 4
        and 1 <= value.termination <= 5
        and 1 <= value.effect_verdict <= 3
        and (not value.outcome_id or _uuid_v7(value.outcome_id))
        and (
            not value.cancellation_receipt_event_id or _uuid_v7(value.cancellation_receipt_event_id)
        )
        and value.observation_cursor >= len(value.observations)
        and (value.effect_verdict != 2 or (value.observations and value.phase != 1))
        and (
            value.termination != 1
            if value.phase == 4
            else value.termination in (1, 5) and not value.outcome_id
        )
    )
    if value.observations:
        _selections(value.observations)
    if value.HasField("failure"):
        _validate_failure(value.failure)


def _candidate_batch(value):
    _require(
        _opaque_id(value.source_session_id)
        and len(value.source_package_sha256) == 32
        and value.imported_revision > 0
        and len(value.model_input_sha256) == 32
        and 1 <= len(value.candidates) <= 256
        and _ordered([c.external_candidate_id for c in value.candidates])
    )
    _artifacts(value.model_artifacts, [1, 2, 3, 4, 14])
    for candidate in value.candidates:
        _require(
            _opaque_id(candidate.external_candidate_id)
            and _opaque_id(candidate.subject_external_id)
            and candidate.predicate in PROFILES
            and candidate.HasField("uncertainty_ppm")
            and candidate.uncertainty_ppm <= 1_000_000
        )
        validity = _required(candidate, "world_valid_time")
        _interval(validity)
        kind = candidate.WhichOneof("proposed_value")
        _require(
            (
                kind == "external_entity_value"
                and candidate.predicate != "traversable"
                and _opaque_id(candidate.external_entity_value)
            )
            or (
                kind == "canonical_value"
                and _world_scalar(candidate.canonical_value, candidate.predicate)
            )
        )
        spatial = candidate.predicate not in ("owned_by", "normal_location")
        _require((not spatial and not candidate.source_frame) or _opaque_id(candidate.source_frame))
        if candidate.predicate == "traversable":
            _require(validity.HasField("end"))
        _selections(candidate.source_evidence)
        _artifact(_required(candidate, "quality_profile"), 7)
        if candidate.HasField("clock_qualification"):
            _artifact(candidate.clock_qualification, 11)
        if candidate.HasField("frame_qualification"):
            _artifact(candidate.frame_qualification, 12)

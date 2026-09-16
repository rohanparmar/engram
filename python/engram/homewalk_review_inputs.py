"""Closed review inputs. No decoder authenticates or qualifies these assertions."""

import math

from engram.v1.homewalk_review_inputs_pb2 import (
    HomewalkObservedIdentityDeclaration,
    HomewalkIdentityMappingEffect,
    HomewalkPredicateTeaching,
    HomewalkObservationMeasurement,
)
from engram.homewalk_demo import _decode_closed, _opaque_id, _require, _selections, _uuid_v7
from engram.homewalk_operations import _artifact, _interval, _scope, _timestamp

IDENTITY_DECLARATION_VERSION = "engram.homewalk-observed-identity/v1"
IDENTITY_EFFECT_VERSION = "engram.homewalk-identity-effect/v1"
TEACHING_VERSION = "engram.homewalk-predicate-teaching/v1"
MEASUREMENT_VERSION = "engram.homewalk-observation-measurement/v1"


def _candidate(value):
    _require(
        _opaque_id(value.source_session_id)
        and len(value.source_package_sha256) == 32
        and value.imported_revision > 0
        and _uuid_v7(value.candidate_batch_event_id)
        and len(value.candidate_batch_sha256) == 32
        and _opaque_id(value.external_candidate_id)
        and len(value.candidate_sha256) == 32
    )


def _decode(wire, cls, node, version):
    _preflight(wire, node)
    value = _decode_closed(wire, cls)
    _require(value.contract_version == version, "unsupported_contract")
    _require(value.HasField("candidate"))
    _candidate(value.candidate)
    return value


def decode_observed_identity_declaration(wire):
    """Native provenance and session-slot correlation remain receiving-owner checks."""
    value = _decode(
        wire, HomewalkObservedIdentityDeclaration, "declaration", IDENTITY_DECLARATION_VERSION
    )
    _require(
        value.slot in (1, 2)
        and value.identity_kind in (1, 2)
        and _opaque_id(value.external_identity_id)
    )
    _selections(value.observed_sources)
    return value


def decode_identity_mapping_effect(wire):
    """Check receipt shape, never manufacture its canonical owner effects."""
    value = _decode(wire, HomewalkIdentityMappingEffect, "effect", IDENTITY_EFFECT_VERSION)
    _require(
        value.slot == 1
        and value.identity_kind in (1, 2)
        and _opaque_id(value.producer_namespace)
        and _opaque_id(value.external_identity_id)
        and 1 <= value.decision <= 4
    )
    required_ids = [
        value.candidate.candidate_batch_event_id,
        value.declaration_event_id,
        value.assessment_event_id,
        value.review_event_id,
        value.observed_entity_id,
        value.identity_hypothesis_id,
    ]
    optional_ids = [
        value.identity_resolution_id,
        value.entity_merge_id,
        value.compensation_split_id,
        value.supersedes_mapping_receipt_event_id,
    ]
    _require(all(_uuid_v7(value) for value in required_ids))
    _require(all(not value or _uuid_v7(value) for value in optional_ids))
    ids = required_ids + [value for value in optional_ids if value]
    _require(len(set(ids)) == len(ids))
    _require(
        (not value.identity_resolution_id) == (value.decision == 3)
        and (not value.entity_merge_id) == (value.decision != 2)
        and (not value.compensation_split_id or value.supersedes_mapping_receipt_event_id)
    )
    return value


def decode_predicate_teaching(wire):
    """Explicit assertion shape, not HUMAN authentication or Review permission."""
    value = _decode(wire, HomewalkPredicateTeaching, "teaching", TEACHING_VERSION)
    _require(value.HasField("scope") and value.HasField("world_valid_time"))
    _scope(value.scope)
    _interval(value.world_valid_time)
    _selections(value.source_evidence)
    _require(
        _opaque_id(value.subject_external_id)
        and value.predicate in ("owned_by", "normal_location")
        and (not value.supersedes_teaching_event_id or _uuid_v7(value.supersedes_teaching_event_id))
    )
    arm = value.WhichOneof("taught_value")
    _require(
        (arm == "external_entity_value" and _opaque_id(value.external_entity_value))
        or (arm == "canonical_entity_id" and _uuid_v7(value.canonical_entity_id))
    )
    return value


def decode_observation_measurement(wire):
    """Missing optional uncertainty is absent, never a measured zero or pass."""
    value = _decode(wire, HomewalkObservationMeasurement, "measurement", MEASUREMENT_VERSION)
    _selections(value.source_evidence)
    for name, kind in (
        ("clock_qualification", 11),
        ("frame_qualification", 12),
        ("quality_profile", 7),
    ):
        _require(value.HasField(name))
        _artifact(getattr(value, name), kind)
    _require(
        _opaque_id(value.source_frame)
        and value.HasField("measured_at")
        and value.HasField("measurement_valid_time")
    )
    _timestamp(value.measured_at)
    valid = value.measurement_valid_time
    _interval(valid)

    def key(time):
        return time.seconds, time.nanos

    _require(
        key(valid.start) <= key(value.measured_at)
        and (not valid.HasField("end") or key(value.measured_at) < key(valid.end))
    )
    for bound, error in (
        ("subject_bounds", "subject_error_bound_m"),
        ("reference_bounds", "reference_error_bound_m"),
    ):
        _require(value.HasField(bound) == value.HasField(error))
        if value.HasField(bound):
            region, epsilon = getattr(value, bound), getattr(value, error)
            _require(
                math.isfinite(epsilon)
                and epsilon >= 0
                and region.coordinate_frame == value.source_frame
                and all(
                    math.isfinite(getattr(region, axis))
                    for axis in ("min_x_m", "min_y_m", "min_z_m", "max_x_m", "max_y_m", "max_z_m")
                )
                and region.min_x_m <= region.max_x_m
                and region.min_y_m <= region.max_y_m
                and region.min_z_m <= region.max_z_m
            )
    return value


# Closed paths, including canonical imported types, checked before decoding.
# An int is a scalar wire kind; a string names a nested message node.
_FIELDS = {
    "personal_verification": {
        **{tag: 2 for tag in (1, 2, 4, 6, *range(9, 17))},
        3: "artifact_version",
        5: 0,
        7: 0,
        8: "native_document",
        17: 0,
        18: "native_member",
        19: "packed_enum",
        20: "artifact_version",
    },
    "native_document": {1: 0, 2: "selection", 3: 2, 4: 0},
    "native_member": {1: "selection", 2: 2, 3: 2, 4: 0},
    # A separate public decoder owns this new root; all old roots stay closed.
    "image_correction": {
        1: 2,
        2: "scope",
        3: 2,
        4: 2,
        5: 2,
        6: 2,
        7: "normal_location_correction",
        8: "interval",
        9: 1,
        10: 2,
    },
    "normal_location_correction": {1: 2, 2: 2, 3: "entity_value"},
    "entity_value": {1: 2},
    "image_teaching": {
        1: 2,
        2: "scope",
        3: 2,
        4: 2,
        5: "teaching_image",
        6: "image_entity_intent",
        7: "image_entity_intent",
        8: "interval",
        9: 1,
        10: 2,
    },
    "image_identity": {
        1: 2,
        2: "scope",
        3: 2,
        4: 2,
        5: "teaching_image",
        6: 0,
        7: "image_entity_intent",
    },
    "teaching_image": {1: "selection", 2: 2, 3: 2, 4: 2, 5: 0, 6: 0},
    "image_entity_intent": {1: "named_image_entity", 2: 2, 3: "image_point"},
    "named_image_entity": {1: 2, 2: "interval"},
    "image_point": {1: 1, 2: 1},
    "human_teaching_assertion": {1: 2, 2: "teaching", 3: 1},
    "declaration": {1: 2, 2: "candidate", 3: 0, 4: 0, 5: 2, 6: "selection"},
    "effect": {
        **{tag: 2 for tag in (1, 3, 4, 5, 6, 9, 10, 11, 13, 14, 15, 16)},
        2: "candidate",
        7: 0,
        8: 0,
        12: 0,
    },
    "teaching": {
        1: 2,
        2: "candidate",
        3: "scope",
        4: 2,
        5: 2,
        6: 2,
        7: 2,
        8: "interval",
        9: "selection",
        10: 2,
    },
    "measurement": {
        1: 2,
        2: "candidate",
        3: "selection",
        4: "artifact",
        5: "artifact",
        6: "artifact",
        7: 2,
        8: "timestamp",
        9: "interval",
        10: 0,
        11: "region",
        12: "region",
        13: 1,
        14: 1,
    },
    "candidate": {1: 2, 2: 2, 3: 0, 4: 2, 5: 2, 6: 2, 7: 2},
    "selection": {1: 2, 2: 0},
    "scope": {**{tag: 2 for tag in (*range(1, 9), 10)}, 9: "interval", 11: 0},
    "interval": {1: "timestamp", 2: "timestamp"},
    "timestamp": {1: 0, 2: 0},
    "artifact": {1: 0, 2: "artifact_version", 3: 0},
    "artifact_version": {1: 2, 2: 2, 3: 2},
    "region": {1: 2, **{tag: 1 for tag in range(2, 8)}},
}


def _preflight(wire, node):
    _require(0 < len(wire) <= 1_048_576)
    count = 0

    def varint(data, position):
        value = 0
        for shift in range(0, 70, 7):
            _require(position < len(data))
            byte = data[position]
            position += 1
            _require(shift < 63 or byte <= 1)
            value |= (byte & 127) << shift
            if byte < 128:
                return value, position
        _require(False)

    def scan(data, node, depth):
        nonlocal count
        _require(depth <= 8)
        position = 0
        while position < len(data):
            count += 1
            _require(count <= 4096)
            if node == "packed_enum":
                _, position = varint(data, position)
                continue
            key, position = varint(data, position)
            definition = _FIELDS[node].get(key >> 3)
            _require(definition is not None)
            kind = 2 if isinstance(definition, str) else definition
            _require(key & 7 == kind)
            if kind == 1:
                position += 8
                _require(position <= len(data))
                continue
            value, position = varint(data, position)
            if kind == 0:
                continue
            end = position + value
            _require(end <= len(data))
            if isinstance(definition, str):
                scan(memoryview(data)[position:end], definition, depth + 1)
            else:
                _require(value <= 256)
            position = end

    scan(wire, node, 1)

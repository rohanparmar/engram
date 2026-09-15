"""Closed HUMAN correction intent; decoding confers no permission or effects."""

import math

from engram.homewalk_demo import _decode_closed, _opaque_id, _require, _uuid_v7
from engram.homewalk_operations import _interval, _scope
from engram.homewalk_review_inputs import _preflight
from engram.v1.homewalk_image_teaching_pb2 import HomewalkHumanImageCorrection

VERSION = "engram.homewalk-human-image-correction/v1"
SCHEMA = (
    "engram.homewalk.human.image.teaching.corrected",
    "type.googleapis.com/engram.v1.HomewalkHumanImageCorrection",
    "homewalk-human-image-correction-v1",
)


def decode_human_image_correction(wire):
    """Keep exact signed intent; the receiver resolves the original and current target."""
    _preflight(wire, "image_correction")
    value = _decode_closed(wire, HomewalkHumanImageCorrection)
    _require(value.contract_version == VERSION, "unsupported_contract")
    _require(
        all(
            value.HasField(name)
            for name in ("scope", "world_valid_time", "initial_confidence", "correction")
        )
    )
    _scope(value.scope)
    _interval(value.world_valid_time)
    correction = value.correction
    _require(
        all(
            _uuid_v7(identifier)
            for identifier in (
                value.source_import_id,
                value.image_assertion_event_id,
                value.target_claim_id,
                correction.subject_entity_id,
                correction.corrected_value.entity_id,
            )
        )
        and len(value.source_import_request_sha256) == 32
        and correction.predicate == "normal_location"
        and correction.HasField("corrected_value")
        and correction.corrected_value.WhichOneof("value") == "entity_id"
        and math.isfinite(value.initial_confidence)
        and 0 <= value.initial_confidence <= 1
        and _opaque_id(value.reason)
        and value.reason.strip() == value.reason
    )
    return value

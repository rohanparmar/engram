"""Closed HUMAN image intent; decoding never grants authority or creates identities."""

import math

from engram.homewalk_demo import _decode_closed, _opaque_id, _require, _selections, _uuid_v7
from engram.homewalk_operations import _interval, _scope
from engram.homewalk_review_inputs import _preflight
from engram.v1.homewalk_image_teaching_pb2 import HomewalkHumanImageTeaching

VERSION = "engram.homewalk-human-image-teaching/v1"
SCHEMA = (
    "engram.homewalk.human.image.teaching.asserted",
    "type.googleapis.com/engram.v1.HomewalkHumanImageTeaching",
    "homewalk-human-image-teaching-v1",
)


def decode_human_image_teaching(wire):
    """Validate exact closed bytes; the receiver owns source and canonical effects."""
    _preflight(wire, "image_teaching")
    value = _decode_closed(wire, HomewalkHumanImageTeaching)
    _require(value.contract_version == VERSION, "unsupported_contract")
    _require(
        all(
            value.HasField(name)
            for name in (
                "scope",
                "world_valid_time",
                "initial_confidence",
                "image",
                "object",
                "place",
            )
        )
    )
    _scope(value.scope)
    _interval(value.world_valid_time)
    _require(
        _uuid_v7(value.source_import_id)
        and len(value.source_import_request_sha256) == 32
        and value.predicate == "normal_location"
        and math.isfinite(value.initial_confidence)
        and 0 <= value.initial_confidence <= 1
    )
    image = value.image
    _require(image.HasField("source"))
    _selections([image.source])
    _require(
        all(
            len(getattr(image, name)) == 32
            for name in ("message_wire_sha256", "header_wire_sha256", "pixel_payload_sha256")
        )
        and 1 <= image.width <= 16_384
        and 1 <= image.height <= 16_384
        and image.width * image.height <= 16_777_216
    )
    for intent in (value.object, value.place):
        decision = intent.WhichOneof("decision")
        if decision == "create_distinct":
            named = intent.create_distinct
            _require(
                _opaque_id(named.name)
                and named.name.strip() == named.name
                and named.HasField("alias_valid_time")
            )
            _interval(named.alias_valid_time)
            _require(
                named.alias_valid_time.start.nanos % 1000 == 0
                and (
                    not named.alias_valid_time.HasField("end")
                    or named.alias_valid_time.end.nanos % 1000 == 0
                )
            )
        else:
            _require(
                decision == "select_existing_entity_id"
                and _uuid_v7(intent.select_existing_entity_id)
            )
        if intent.HasField("image_point"):
            point = intent.image_point
            _require(
                all(
                    point.HasField(name)
                    and math.isfinite(getattr(point, name))
                    and 0 <= getattr(point, name) <= 1
                    for name in ("x", "y")
                )
            )
    return value

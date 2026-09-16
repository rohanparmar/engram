"""Closed HUMAN image identity; decoding grants no authority or spatial claim."""

from engram.homewalk_demo import _decode_closed, _require, _uuid_v7
from engram.homewalk_image_teaching import _validate_image, _validate_intent
from engram.homewalk_operations import _scope
from engram.homewalk_review_inputs import _preflight
from engram.v1.homewalk_image_identity_pb2 import HomewalkHumanImageIdentity

VERSION = "engram.homewalk-human-image-identity/v1"
SCHEMA = (
    "engram.homewalk.human.image.identity.asserted",
    "type.googleapis.com/engram.v1.HomewalkHumanImageIdentity",
    "homewalk-human-image-identity-v1",
)


def decode_human_image_identity(wire):
    """Validate closed bytes; the receiver authenticates and retains canonical effects."""
    _preflight(wire, "image_identity")
    value = _decode_closed(wire, HomewalkHumanImageIdentity)
    _require(value.contract_version == VERSION, "unsupported_contract")
    _require(all(value.HasField(name) for name in ("scope", "image", "identity")))
    _scope(value.scope)
    _require(
        _uuid_v7(value.source_import_id)
        and len(value.source_import_request_sha256) == 32
        and value.entity_type in (3, 4)
    )
    _validate_image(value.image)
    _validate_intent(value.identity)
    return value

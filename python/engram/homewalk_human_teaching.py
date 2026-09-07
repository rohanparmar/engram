"""Separate HUMAN assertion shape; decoding neither authenticates nor qualifies."""

import math

from engram.v1.homewalk_human_teaching_pb2 import HomewalkHumanTeachingAssertion
from engram.homewalk_demo import _decode_closed, _require
from engram.homewalk_review_inputs import _preflight, decode_predicate_teaching

VERSION = "engram.homewalk-human-teaching-assertion/v1"


def decode_human_teaching_assertion(wire):
    """The HUMAN must sign a new complete Event, never a rewritten old teaching."""
    _preflight(wire, "human_teaching_assertion")
    value = _decode_closed(wire, HomewalkHumanTeachingAssertion)
    _require(value.contract_version == VERSION, "unsupported_contract")
    _require(value.HasField("teaching"))
    _require(
        value.HasField("initial_confidence")
        and math.isfinite(value.initial_confidence)
        and 0 <= value.initial_confidence <= 1
    )
    decode_predicate_teaching(value.teaching.SerializeToString(deterministic=True))
    return value

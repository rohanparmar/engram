"""One-shot consumption of a separately admitted native HUMAN identity review."""

from dataclasses import dataclass

from engram.homewalk_client import (
    ImportClientError,
    _response_wire,
    _send_request,
    _transport_arguments,
)
from engram.homewalk_demo import (
    IDENTITY_VERSION,
    MAX_COMMAND_BYTES,
    decode_entity_mapping,
    decode_review_receipt,
)
from engram.homewalk_source_evidence_client import _uuid
from engram.v1.homewalk_demo_pb2 import (
    HomewalkEntityMapping,
    HOMEWALK_REVIEW_DECISION_CONFIRM_SAME,
    HOMEWALK_REVIEW_DECISION_UNRESOLVED,
)


@dataclass(frozen=True, repr=False)
class NativeIdentityMapping:
    original_wire: bytes

    @property
    def mapping(self) -> HomewalkEntityMapping:
        return HomewalkEntityMapping.FromString(self.original_wire)

    def __repr__(self) -> str:
        return "NativeIdentityMapping(<redacted>)"


def consume_native_identity_review(
    api_base,
    import_capability,
    import_id,
    review_event_id,
    review_receipt_wire,
    *,
    previous_mapping_wire,
    timeout_seconds=35.0,
):
    """Correct an original SAME; retry the same IDs after unknown outcome.

    The review body and previous mapping are caller expectations, not signed
    Events or grants. The HUMAN Event must already be admitted through REVIEW.
    This operation rechecks current IMPORT, HUMAN REVIEW and evidence access.
    """
    host, port = _transport_arguments(api_base, import_capability, timeout_seconds)
    try:
        _uuid(import_id)
        review_id = _uuid(review_event_id)
        review = decode_review_receipt(review_receipt_wire)
        previous = decode_entity_mapping(previous_mapping_wire)
        if (
            review.decision
            not in (HOMEWALK_REVIEW_DECISION_UNRESOLVED, HOMEWALK_REVIEW_DECISION_CONFIRM_SAME)
            or previous.resolution != HOMEWALK_REVIEW_DECISION_CONFIRM_SAME
            or previous.supersedes_mapping_receipt_event_id
            or previous.review_event_ids != [review.supersedes_review_event_id]
            or review_id == review.supersedes_review_event_id
            or review.external_candidate_id != previous.external_candidate_id
            or any(
                selection.event_id not in previous.source_event_ids
                for selection in review.source_evidence
            )
        ):
            raise ValueError
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None

    def result(response):
        wire = _response_wire(
            response,
            "POST",
            (200, 400, 403, 408, 409, 503),
            "application/x-protobuf",
            MAX_COMMAND_BYTES,
            "X-Engram-Import-Capability",
        )
        if response.headers.get_all("X-Engram-Homewalk-Contract", []) != [IDENTITY_VERSION]:
            raise ValueError
        mapping = decode_entity_mapping(wire)
        if (
            mapping.producer_namespace != previous.producer_namespace
            or mapping.external_candidate_id != review.external_candidate_id
            or mapping.observed_entity_id != previous.observed_entity_id
            or mapping.identity_hypothesis_id == previous.identity_hypothesis_id
            or mapping.supersedes_mapping_receipt_event_id != previous.mapping_receipt_event_id
            or mapping.source_event_ids != previous.source_event_ids
            or mapping.review_event_ids != [review_id]
            or mapping.alternative_entity_ids != review.alternative_entity_ids
            or mapping.resolution != review.decision
        ):
            raise ValueError
        return NativeIdentityMapping(wire)

    return _send_request(
        host,
        port,
        timeout_seconds,
        "POST",
        f"/v2/homewalk/imports/{import_id}/identity-reviews/{review_event_id}",
        {
            "Accept": "application/x-protobuf",
            "X-Engram-Homewalk-Contract": IDENTITY_VERSION,
            "X-Engram-Import-Capability": import_capability,
        },
        b"",
        result,
    )

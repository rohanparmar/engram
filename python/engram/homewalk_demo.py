"""Closed Homewalk commands; shape validity confers no trust or Authority.

Existing signed Events never pass through this serializer. See the versioned
contract under specs/homewalk-demo/v1 for exact wire and digest semantics.
"""

from dataclasses import dataclass
import hashlib
import unicodedata

from google.protobuf.message import DecodeError, Message

from engram.v1.homewalk_demo_pb2 import (
    HomewalkImportRequest,
    HomewalkReviewReceipt,
    HOMEWALK_REVIEW_DECISION_CONFIRM_NEW,
    HOMEWALK_REVIEW_DECISION_CONFIRM_SAME,
    HOMEWALK_REVIEW_DECISION_REJECT,
    HOMEWALK_REVIEW_DECISION_UNRESOLVED,
)

IMPORT_VERSION = "engram.homewalk-import/v1"
IDENTITY_VERSION = "engram.homewalk-identity/v1"
REVIEW_VERSION = "engram.homewalk-review/v1"
MAX_COMMAND_BYTES = 1024 * 1024


class ContractError(ValueError):
    """Secret-free closed-contract error code."""

    def __init__(self, code: str) -> None:
        self.code = code
        super().__init__(code)


@dataclass(frozen=True, repr=False)
class ValidatedImportRequest:
    """Exact shape-checked bytes, NOT a source-admission or durable receipt."""

    original_wire: bytes
    request_sha256: bytes

    def __repr__(self) -> str:
        return f"ValidatedImportRequest(wire_len={len(self.original_wire)}, request=<redacted>, digest=<redacted>)"

    @property
    def request(self) -> HomewalkImportRequest:
        # A fresh typed view prevents caller mutation from changing the receipt.
        return HomewalkImportRequest.FromString(self.original_wire)

    def reconcile_digest(self, persisted: bytes) -> None:
        """Caller must atomically bind/check the SAME scoped logical journal key."""
        _require(self.request_sha256 == persisted, "digest_conflict")


def decode_import_request(wire: bytes) -> ValidatedImportRequest:
    """Validate the new closed profile without rewriting any signed Event."""
    message = _decode_closed(wire, HomewalkImportRequest)
    _require(
        message.contract_version == IMPORT_VERSION
        and message.external_identity_mapping_version == IDENTITY_VERSION,
        "unsupported_contract",
    )
    _require(
        _opaque_id(message.source_session_id)
        and message.imported_revision > 0
        and len(message.source_package_sha256) == 32
        and len(message.source_manifest_sha256) == 32
        and len(message.reviewed_candidate_batch_sha256) == 32
        and _ids(message.source_event_ids)
        and _ids(message.review_receipt_event_ids)
        and 1 <= len(message.source_evidence) <= 256
    )
    _selections(message.source_evidence)
    _require(
        all(selection.event_id in message.source_event_ids for selection in message.source_evidence)
    )
    digest = hashlib.sha256(b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V1\0" + wire).digest()
    return ValidatedImportRequest(bytes(wire), digest)


def decode_review_receipt(wire: bytes) -> HomewalkReviewReceipt:
    """Check bindings, NOT the HUMAN source or actual candidate/evidence bytes."""
    review = _decode_closed(wire, HomewalkReviewReceipt)
    _require(review.contract_version == REVIEW_VERSION, "unsupported_contract")
    _require(
        _opaque_id(review.source_session_id)
        and _opaque_id(review.external_candidate_id)
        and review.imported_revision > 0
        and len(review.source_package_sha256) == 32
        and len(review.reviewed_candidate_batch_sha256) == 32
        and len(review.candidate_sha256) == 32
        and (not review.alternative_entity_ids or _ids(review.alternative_entity_ids))
        and review.target_entity_id not in review.alternative_entity_ids
        and (not review.supersedes_review_event_id or _uuid_v7(review.supersedes_review_event_id))
    )
    _selections(review.source_evidence)
    if review.decision == HOMEWALK_REVIEW_DECISION_CONFIRM_SAME:
        _require(_uuid_v7(review.target_entity_id))
    elif review.decision in (HOMEWALK_REVIEW_DECISION_CONFIRM_NEW, HOMEWALK_REVIEW_DECISION_REJECT):
        _require(not review.target_entity_id and not review.alternative_entity_ids)
    elif review.decision == HOMEWALK_REVIEW_DECISION_UNRESOLVED:
        _require(not review.target_entity_id)
    else:
        raise ContractError("invalid_argument")
    return review


def _selections(values) -> None:
    _require(1 <= len(values) <= 256)
    previous = None
    for selection in values:
        key = (selection.event_id, selection.evidence_ref_ordinal)
        _require(
            _uuid_v7(selection.event_id)
            and selection.HasField("evidence_ref_ordinal")
            and selection.evidence_ref_ordinal <= 255
            and (previous is None or previous < key)
        )
        previous = key


def _decode_closed(wire: bytes, kind: type[Message]) -> Message:
    _require(isinstance(wire, bytes) and 1 <= len(wire) <= MAX_COMMAND_BYTES)
    try:
        message = kind.FromString(wire)
    except DecodeError:
        raise ContractError("invalid_argument") from None
    # Python retains unknown fields by default; Rust Prost does not. Remove
    # them only from this NEW command's temporary typed view, then compare.
    # Reject any mismatch. Never serialize/normalize an accepted Event here.
    message.DiscardUnknownFields()
    _require(message.SerializeToString(deterministic=True) == wire)
    return message


def _require(condition: bool, code: str = "invalid_argument") -> None:
    if not condition:
        raise ContractError(code)


def _opaque_id(value: str) -> bool:
    # Rust char::is_control has the Unicode Cc semantics, not Python's broader
    # str.isprintable or ASCII-only checks. Preserve all other opaque bytes.
    return 1 <= len(value.encode("utf-8")) <= 256 and all(
        unicodedata.category(char) != "Cc" for char in value
    )


def _uuid_v7(value: bytes) -> bool:
    return len(value) == 16 and value[6] >> 4 == 7 and value[8] & 0xC0 == 0x80


def _ids(values) -> bool:
    return (
        1 <= len(values) <= 256
        and all(_uuid_v7(value) for value in values)
        and all(left < right for left, right in zip(values, values[1:]))
    )

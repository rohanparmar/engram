"""Closed source-only command/receipt shapes; never source trust or permission."""

from dataclasses import dataclass
from enum import Enum
import hashlib

from engram.homewalk_demo import (
    _decode_closed,
    _ids,
    _opaque_id,
    _require,
    _selections,
    _uuid_v7,
    _validate_failure,
)
from engram.homewalk_ingest import (
    decode_aa9_source_verification,
    decode_app_source_verification,
    decode_app_2271d48_source_verification,
    decode_personal_b830c82_source_verification,
    decode_personal_bounded_source_verification,
    decode_personal_source_verification,
)
from engram.homewalk_operations import _scope
from engram.v1.homewalk_demo_pb2 import (
    HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT as INVALID_ARGUMENT,
    HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT as UNSUPPORTED_CONTRACT,
    HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE as UNTRUSTED_SOURCE,
    HOMEWALK_FAILURE_REASON_REVOKED_CONSENT as REVOKED_CONSENT,
    HOMEWALK_FAILURE_REASON_SCOPE_MISMATCH as SCOPE_MISMATCH,
    HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT as DIGEST_CONFLICT,
    HOMEWALK_FAILURE_REASON_MISSING_EVIDENCE as MISSING_EVIDENCE,
    HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE as RUNTIME_UNAVAILABLE,
)
from engram.v1.homewalk_source_import_pb2 import (
    HomewalkSourceImportRequest,
    HomewalkSourceImportReceipt,
    HOMEWALK_SOURCE_IMPORT_PHASE_STARTED as STARTED,
    HOMEWALK_SOURCE_IMPORT_PHASE_EVIDENCE_PENDING as EVIDENCE_PENDING,
    HOMEWALK_SOURCE_IMPORT_PHASE_SOURCE_VERIFIED as SOURCE_VERIFIED,
    HOMEWALK_SOURCE_IMPORT_PHASE_QUARANTINED as QUARANTINED,
    HOMEWALK_SOURCE_IMPORT_PHASE_FAILED as FAILED,
)

SOURCE_IMPORT_VERSION = "engram.homewalk-source-import/v1"
SOURCE_IMPORT_REQUEST_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_REQUEST\0V1\0"
SOURCE_IMPORT_RECEIPT_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V1\0"
PERSONAL_SOURCE_IMPORT_VERSION = "engram.homewalk-source-import/v2"
PERSONAL_SOURCE_IMPORT_REQUEST_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_REQUEST\0V2\0"
PERSONAL_SOURCE_IMPORT_RECEIPT_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V2\0"


class SourceImportContract(Enum):
    """Caller-selected protocol expectation; only an installed receiver can authorize use."""

    PARTICIPANT = SOURCE_IMPORT_VERSION
    PERSONAL = PERSONAL_SOURCE_IMPORT_VERSION

    @property
    def api_version(self):
        return "v2" if self is SourceImportContract.PERSONAL else "v1"


@dataclass(frozen=True, repr=False)
class ValidatedSourceImportRequest:
    """Exact caller intent; not a reservation, evidence verdict or source grant."""

    original_wire: bytes
    request_sha256: bytes

    def __repr__(self):
        return f"ValidatedSourceImportRequest(wire_len={len(self.original_wire)}, request=<redacted>, digest=<redacted>)"

    @property
    def request(self):
        return HomewalkSourceImportRequest.FromString(self.original_wire)


def decode_source_import_request(wire: bytes) -> ValidatedSourceImportRequest:
    return _decode_request(wire, SOURCE_IMPORT_VERSION, SOURCE_IMPORT_REQUEST_DOMAIN)


def decode_personal_source_import_request(wire: bytes) -> ValidatedSourceImportRequest:
    """Explicit personal command shape; does not install a policy or grant access."""
    return _decode_request(
        wire, PERSONAL_SOURCE_IMPORT_VERSION, PERSONAL_SOURCE_IMPORT_REQUEST_DOMAIN
    )


def _decode_request(wire, version, domain):
    value = _decode_closed(wire, HomewalkSourceImportRequest)
    _require(value.contract_version == version, "unsupported_contract")
    _require(
        _opaque_id(value.source_session_id)
        and value.imported_revision > 0
        and len(value.source_package_sha256) == 32
        and len(value.source_manifest_sha256) == 32
        and _ids(value.source_event_ids)
        and _uuid_v7(value.source_verification_event_id)
        and value.source_verification_event_id in value.source_event_ids
    )
    _selections(value.source_evidence)
    _require(all(item.event_id in value.source_event_ids for item in value.source_evidence))
    return ValidatedSourceImportRequest(bytes(wire), hashlib.sha256(domain + wire).digest())


def decode_source_import_verification(wire: bytes, expected):
    """Correlate only the explicit aa9 pair; current admitted provenance is separate."""
    value = decode_aa9_source_verification(wire)
    return _correlate_source_import(value, expected)


def decode_app_source_import_verification(wire: bytes, expected):
    """Correlate the unsigned app pair; source trust and material checks are separate."""
    value = decode_app_source_verification(wire)
    return _correlate_source_import(value, expected)


def decode_app_2271d48_source_import_verification(wire: bytes, expected):
    """Correlate only 2271d48; current source, material and consent checks are separate."""
    return _correlate_source_import(decode_app_2271d48_source_verification(wire), expected)


def decode_personal_source_import_verification(wire: bytes, expected):
    """Correlate the personal pair only; original material and current policy remain required."""
    return _correlate_source_import(
        decode_personal_source_verification(wire), expected, PERSONAL_SOURCE_IMPORT_VERSION
    )


def decode_personal_b830c82_source_import_verification(wire: bytes, expected):
    """Correlate only the exact b830 assertion and personal v2 source command."""
    return _correlate_source_import(
        decode_personal_b830c82_source_verification(wire), expected, PERSONAL_SOURCE_IMPORT_VERSION
    )


def decode_personal_bounded_source_import_verification(wire: bytes, expected):
    """Correlate only the bounded assertion and unchanged personal v2 source command."""
    return _correlate_source_import(
        decode_personal_bounded_source_verification(wire), expected, PERSONAL_SOURCE_IMPORT_VERSION
    )


def _correlate_source_import(value, expected, version=SOURCE_IMPORT_VERSION):
    request = expected.request
    _require(request.contract_version == version, "unsupported_contract")
    source_ids = {item.source.event_id for item in [*value.documents, *value.members]}
    _require(request.source_verification_event_id not in source_ids, "digest_conflict")
    source_ids.add(request.source_verification_event_id)
    _require(
        value.source_session_id == request.source_session_id
        and value.imported_revision == request.imported_revision
        and value.archive_sha256 == request.source_package_sha256
        and value.documents[1].exact_sha256 == request.source_manifest_sha256
        and [item.source for item in value.members] == list(request.source_evidence)
        and sorted(source_ids) == list(request.source_event_ids),
        "digest_conflict",
    )
    return value


def decode_source_import_receipt(wire: bytes, expected, scope):
    """Check exact receipt correlation; the receiver must prove its source verdict."""
    return _decode_receipt(
        wire, expected, scope, SOURCE_IMPORT_VERSION, SOURCE_IMPORT_RECEIPT_DOMAIN
    )


def decode_personal_source_import_receipt(wire: bytes, expected, scope):
    """Check a personal receipt with its distinct command and receipt digest domains."""
    return _decode_receipt(
        wire, expected, scope, PERSONAL_SOURCE_IMPORT_VERSION, PERSONAL_SOURCE_IMPORT_RECEIPT_DOMAIN
    )


def _decode_receipt(wire, expected, scope, version, domain):
    _require(expected.request.contract_version == version, "unsupported_contract")
    value = _decode_closed(wire, HomewalkSourceImportReceipt)
    _require(value.contract_version == version, "unsupported_contract")
    _scope(scope)
    _require(
        _uuid_v7(value.import_id)
        and value.receipt_revision > 0
        and value.phase in (STARTED, EVIDENCE_PENDING, SOURCE_VERIFIED, QUARANTINED, FAILED)
        and len(value.receipt_sha256) == 32
        and value.HasField("scope")
        and value.scope == scope
    )
    request = expected.request
    _require(
        value.request_sha256 == expected.request_sha256
        and value.source_package_sha256 == request.source_package_sha256,
        "digest_conflict",
    )
    unsigned = HomewalkSourceImportReceipt()
    unsigned.CopyFrom(value)
    unsigned.ClearField("receipt_sha256")
    digest = hashlib.sha256(domain + unsigned.SerializeToString(deterministic=True)).digest()
    _require(digest == value.receipt_sha256, "digest_conflict")
    for ids in (value.accepted_event_ids, value.verified_evidence_ids):
        _require(not ids or _ids(ids))
    _require(all(identity in request.source_event_ids for identity in value.accepted_event_ids))
    has_failure = value.HasField("failure")
    if has_failure:
        _validate_failure(value.failure)
        _require(
            value.failure.reason
            in (
                INVALID_ARGUMENT,
                UNSUPPORTED_CONTRACT,
                UNTRUSTED_SOURCE,
                REVOKED_CONSENT,
                SCOPE_MISMATCH,
                DIGEST_CONFLICT,
                MISSING_EVIDENCE,
                RUNTIME_UNAVAILABLE,
            )
        )
    if value.phase == STARTED:
        _require(
            not has_failure and not value.accepted_event_ids and not value.verified_evidence_ids
        )
    elif value.phase == EVIDENCE_PENDING:
        _require(
            has_failure
            and value.failure.reason in (MISSING_EVIDENCE, RUNTIME_UNAVAILABLE)
            and value.failure.retryable
        )
    elif value.phase == SOURCE_VERIFIED:
        _require(
            not has_failure
            and value.accepted_event_ids == request.source_event_ids
            and bool(value.verified_evidence_ids)
        )
    elif value.phase == QUARANTINED:
        _require(
            has_failure
            and value.failure.reason in (INVALID_ARGUMENT, DIGEST_CONFLICT)
            and not value.failure.retryable
        )
    else:
        _require(has_failure and not value.failure.retryable)
    return value

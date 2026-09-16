"""Fresh authorized source-only reads; metadata is correlation, never cached permission."""

from dataclasses import dataclass
from enum import Enum
import hashlib
import json
import re
import time
from uuid import UUID

from engram.homewalk_client import (
    ImportClientError,
    _remaining,
    _response_wire,
    _send_request,
    _source_api_version,
    _transport_arguments,
)
from engram.homewalk_demo import _decode_closed
from engram.homewalk_operations import _scope
from engram.homewalk_source_import import SourceImportContract
from engram.v1.common_pb2 import Scope

CONTRACT = "engram.homewalk-source-evidence/v1"
VARY = "X-Engram-Memory-Capability, X-Engram-Evidence-Capability"
MAX_MCAP_BYTES = 67_108_864


class SourceEvidenceContract(Enum):
    """Explicit representation selection, independent of the source-import URI."""

    PARTICIPANT = "engram.homewalk-source-evidence/v1"
    PERSONAL = "engram.homewalk-source-evidence/v2"
    PERSONAL_BOUNDED = "engram.homewalk-source-evidence/v3"


def _evidence_contract(source_contract, evidence_contract):
    _source_api_version(source_contract)
    if evidence_contract is None:
        return (
            SourceEvidenceContract.PERSONAL
            if source_contract is SourceImportContract.PERSONAL
            else SourceEvidenceContract.PARTICIPANT
        )
    if not isinstance(evidence_contract, SourceEvidenceContract) or (
        (evidence_contract is SourceEvidenceContract.PARTICIPANT)
        != (source_contract is SourceImportContract.PARTICIPANT)
    ):
        raise ImportClientError("INVALID_ARGUMENT")
    return evidence_contract


@dataclass(frozen=True, repr=False)
class SourceEvidenceReference:
    """Caller-selected immutable correlation, not an evidence-access grant."""

    import_id: str
    event_id: str
    reference_ordinal: int
    request_sha256: str

    def __repr__(self):
        return "SourceEvidenceReference(<redacted>)"


@dataclass(frozen=True, repr=False)
class SourceEvidenceMetadata:
    original_json: bytes

    @property
    def report(self):
        return json.loads(self.original_json)

    def __repr__(self):
        return "SourceEvidenceMetadata(<redacted>)"


@dataclass(frozen=True, repr=False)
class SourceEvidence:
    metadata: SourceEvidenceMetadata
    mcap_bytes: bytes

    def __repr__(self):
        return "SourceEvidence(<redacted>)"


def _uuid(value):
    if not isinstance(value, str):
        raise ValueError
    identity = UUID(value)
    if str(identity) != value or identity.version != 7:
        raise ValueError
    return identity.bytes


def _sha(value):
    if not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{64}", value):
        raise ValueError
    return value


def _number(value, maximum, minimum=0):
    if not isinstance(value, str) or not re.fullmatch(r"0|[1-9][0-9]{0,19}", value):
        raise ValueError
    number = int(value)
    if not minimum <= number <= maximum:
        raise ValueError
    return number


def _object(value, fields):
    if not isinstance(value, dict) or set(value) != set(fields.split()):
        raise ValueError


def _unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError
        result[key] = value
    return result


def _arguments(base, memory, evidence, reference, expected_scope, timeout, source_contract):
    api_version = _source_api_version(source_contract)
    host, port = _transport_arguments(base, memory, timeout)
    _transport_arguments(base, evidence, timeout)
    try:
        if not isinstance(reference, SourceEvidenceReference) or memory == evidence:
            raise ValueError
        _uuid(reference.import_id)
        _uuid(reference.event_id)
        _sha(reference.request_sha256)
        if (
            type(reference.reference_ordinal) is not int
            or not 0 <= reference.reference_ordinal <= 255
        ):
            raise ValueError
        scope = _decode_closed(expected_scope.SerializeToString(deterministic=True), Scope)
        _scope(scope)
        if scope != Scope(
            tenant_id=scope.tenant_id,
            site_id=scope.site_id,
            purpose=scope.purpose,
            privacy_class=scope.privacy_class,
        ):
            raise ValueError
        path = f"/{api_version}/homewalk/source-imports/{reference.import_id}/evidence/{reference.event_id}/{reference.reference_ordinal}"
        return host, port, path, scope
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None


def _report(wire, reference, expected_scope, contract):
    report = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
    _object(
        report,
        "contract_version representation import_id checked_at request_sha256 receipt_revision receipt_sha256 scope source_policy_sha256 event_id event_wire_sha256 reference_ordinal evidence_id selector_profile content_sha256 file_bytes privacy_class topic selection messages projection_sha256 projection_bytes",
    )
    if (
        report["contract_version"] != contract
        or report["representation"] != "SELECTED_ORIGINAL_MESSAGES_IN_DERIVED_MCAP"
        or report["selector_profile"] != "mcap-log-time-channel-order-half-open-v0"
        or report["import_id"] != reference.import_id
        or report["event_id"] != reference.event_id
        or report["request_sha256"] != reference.request_sha256
        or report["reference_ordinal"] != str(reference.reference_ordinal)
    ):
        raise ValueError
    _uuid(report["evidence_id"])
    for name in (
        "request_sha256",
        "receipt_sha256",
        "source_policy_sha256",
        "event_wire_sha256",
        "content_sha256",
        "projection_sha256",
    ):
        _sha(report[name])
    _number(report["receipt_revision"], 2**64 - 1, 1)
    _number(report["projection_bytes"], MAX_MCAP_BYTES, 1)
    _number(
        report["file_bytes"],
        536_870_912
        if contract == SourceEvidenceContract.PERSONAL_BOUNDED.value
        else MAX_MCAP_BYTES,
        1,
    )
    scoped = report["scope"]
    _object(scoped, "tenant_id site_id purpose privacy_class")
    if type(scoped["privacy_class"]) is not int:
        raise ValueError
    scope = Scope(
        tenant_id=_uuid(scoped["tenant_id"]),
        site_id=_uuid(scoped["site_id"]),
        purpose=scoped["purpose"],
        privacy_class=scoped["privacy_class"],
    )
    if scope != expected_scope:
        raise ValueError
    checked = report["checked_at"]
    _object(checked, "seconds nanos")
    if not isinstance(checked["seconds"], str) or not re.fullmatch(
        r"0|-?[1-9][0-9]{0,11}", checked["seconds"]
    ):
        raise ValueError
    if not -62_135_596_800 <= int(checked["seconds"]) <= 253_402_300_799:
        raise ValueError
    _number(checked["nanos"], 999_999_999)
    if report["privacy_class"] not in (
        "PUBLIC",
        "SITE_INTERNAL",
        "PERSONAL",
        "SENSITIVE_PERSONAL",
        "RESTRICTED_OPERATIONAL",
        "SAFETY_CRITICAL",
    ):
        raise ValueError
    topic = report["topic"]
    if (
        not isinstance(topic, str)
        or not 1 <= len(topic.encode("utf-8")) <= 4096
        or any(ord(c) < 32 or 127 <= ord(c) < 160 for c in topic)
    ):
        raise ValueError
    bounds = report["selection"]
    _object(bounds, "start_time_ns end_time_exclusive_ns frame_start frame_end_exclusive")
    for key, value in bounds.items():
        if value is not None:
            _number(value, 2**64 - 1)
    for start, end in (
        ("start_time_ns", "end_time_exclusive_ns"),
        ("frame_start", "frame_end_exclusive"),
    ):
        if bounds[start] is None and bounds[end] is not None:
            raise ValueError
        if (
            bounds[start] is not None
            and bounds[end] is not None
            and int(bounds[start]) >= int(bounds[end])
        ):
            raise ValueError
    if bounds["frame_start"] == str(2**64 - 1) and bounds["frame_end_exclusive"] is None:
        raise ValueError
    messages = report["messages"]
    if not isinstance(messages, list) or not 1 <= len(messages) <= 256:
        raise ValueError
    previous = -1
    for message in messages:
        _object(
            message,
            "record_ordinal message_ordinal channel_message_ordinal channel_id sequence log_time_ns publish_time_ns data_bytes data_sha256",
        )
        for name in (
            "record_ordinal",
            "message_ordinal",
            "channel_message_ordinal",
            "log_time_ns",
            "publish_time_ns",
        ):
            _number(message[name], 2**64 - 1)
        order = int(message["message_ordinal"])
        if order <= previous:
            raise ValueError
        previous = order
        _number(message["channel_id"], 65535)
        _number(message["sequence"], 2**32 - 1)
        _number(message["data_bytes"], MAX_MCAP_BYTES)
        _sha(message["data_sha256"])
        for field, start, end in (
            ("log_time_ns", "start_time_ns", "end_time_exclusive_ns"),
            ("channel_message_ordinal", "frame_start", "frame_end_exclusive"),
        ):
            value = int(message[field])
            # A present start with an absent end is the canonical exact point,
            # not an open-ended range. Preserve the original null bound.
            if bounds[start] is not None and bounds[end] is None and value != int(bounds[start]):
                raise ValueError
            if (bounds[start] is not None and value < int(bounds[start])) or (
                bounds[end] is not None and value >= int(bounds[end])
            ):
                raise ValueError
    return report


def _correlation(response, request_sha256, contract):
    def one(name):
        values = response.headers.get_all(name, [])
        if len(values) != 1:
            raise ValueError
        return values[0]

    if (
        one("X-Engram-Homewalk-Contract") != contract
        or one("X-Engram-Source-Import-Request-Sha256") != request_sha256
    ):
        raise ValueError
    return _sha(one("X-Engram-Source-Import-Receipt-Sha256")), _sha(
        one("X-Engram-Projection-Sha256")
    )


def _read(host, port, path, memory, evidence, reference, scope, remaining, contract, metadata=None):
    raw = metadata is not None
    kind = "application/mcap" if raw else "application/json"

    def consume(response):
        correlation = (
            _correlation(response, reference.request_sha256, contract)
            if response.status == 200
            else None
        )
        wire = _response_wire(
            response,
            "GET",
            (200, 400, 403, 408, 409, 413, 415, 503),
            kind,
            MAX_MCAP_BYTES if raw else 1_048_576,
            VARY,
        )
        report = metadata.report if raw else _report(wire, reference, scope, contract)
        if correlation != (report["receipt_sha256"], report["projection_sha256"]):
            raise ValueError
        if raw:
            if (
                len(wire) != int(report["projection_bytes"])
                or hashlib.sha256(wire).hexdigest() != report["projection_sha256"]
            ):
                raise ValueError
            return SourceEvidence(metadata, wire)
        return SourceEvidenceMetadata(wire)

    return _send_request(
        host,
        port,
        remaining,
        "GET",
        path + ("/mcap" if raw else ""),
        {
            "Accept": kind,
            "X-Engram-Homewalk-Contract": contract,
            "X-Engram-Memory-Capability": memory,
            "X-Engram-Evidence-Capability": evidence,
        },
        None,
        consume,
    )


def get_source_evidence_metadata(
    api_base,
    memory_capability,
    evidence_capability,
    reference,
    expected_scope,
    *,
    timeout_seconds=35.0,
    source_contract=SourceImportContract.PARTICIPANT,
    evidence_contract=None,
):
    """One fresh metadata read. The result cannot authorize any later evidence use."""
    contract = _evidence_contract(source_contract, evidence_contract)
    host, port, path, scope = _arguments(
        api_base,
        memory_capability,
        evidence_capability,
        reference,
        expected_scope,
        timeout_seconds,
        source_contract,
    )
    return _read(
        host,
        port,
        path,
        memory_capability,
        evidence_capability,
        reference,
        scope,
        timeout_seconds,
        contract.value,
    )


def read_source_evidence(
    api_base,
    memory_capability,
    evidence_capability,
    reference,
    expected_scope,
    *,
    timeout_seconds=35.0,
    source_contract=SourceImportContract.PARTICIPANT,
    evidence_contract=None,
):
    """Fresh metadata plus a separately authorized, hash-correlated MCAP read.

    No cached metadata parameter, automatic retry, alternate URL or unselected
    original-file fallback is supported. The SDK verifies the transport bytes;
    the receiver owns MCAP selection and the consumer owns media decoding.
    """
    contract = _evidence_contract(source_contract, evidence_contract).value
    host, port, path, scope = _arguments(
        api_base,
        memory_capability,
        evidence_capability,
        reference,
        expected_scope,
        timeout_seconds,
        source_contract,
    )
    deadline = time.monotonic() + timeout_seconds
    try:
        metadata = _read(
            host,
            port,
            path,
            memory_capability,
            evidence_capability,
            reference,
            scope,
            _remaining(deadline),
            contract,
        )
        result = _read(
            host,
            port,
            path,
            memory_capability,
            evidence_capability,
            reference,
            scope,
            _remaining(deadline),
            contract,
            metadata,
        )
        _remaining(deadline)
        return result
    except TimeoutError:
        raise ImportClientError("TIMEOUT") from None

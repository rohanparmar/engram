"""Fresh scoped HUMAN teachings through the configured public receiver."""

from dataclasses import dataclass
import json
import math
import re
import struct
import time
from urllib.parse import quote
from uuid import UUID

from engram.homewalk_client import (
    ImportClientError,
    _remaining,
    _response_wire,
    _send_request,
    _source_api_version,
    _transport_arguments,
)
from engram.homewalk_demo import _decode_closed, _opaque_id
from engram.homewalk_image_teaching import SCHEMA, decode_human_image_teaching
from engram.homewalk_operations import _scope
from engram.homewalk_source_import import SourceImportContract
from engram.homewalk_source_evidence_client import (
    SourceEvidence,
    SourceEvidenceReference,
    read_source_evidence,
    _evidence_contract,
    _number,
    _object,
    _sha,
    _unique,
    _uuid,
)
from engram.v1.common_pb2 import Scope, PrivacyClass

MEMORY_VARY = "X-Engram-Memory-Capability"
WRITE_VARY = "X-Engram-Import-Capability, X-Engram-Review-Capability"
ADMISSION_CONTRACT = "engram.homewalk-human-image-teaching-admission/v1"
STATUSES = (200, 400, 403, 408, 409, 413, 415, 503)


@dataclass(frozen=True, repr=False)
class ImageTeachingRead:
    """A point-in-time authorized result, never a reusable permission or belief."""

    original_json: bytes

    @property
    def report(self):
        return json.loads(self.original_json)

    def __repr__(self):
        return "ImageTeachingRead(<redacted>)"


@dataclass(frozen=True, repr=False)
class ImageTeachingReceipt:
    """Exact source-admission or canonical-effect receipt, never a Belief."""

    original_json: bytes

    @property
    def report(self):
        return json.loads(self.original_json)

    def __repr__(self):
        return "ImageTeachingReceipt(<redacted>)"


@dataclass(frozen=True, repr=False)
class ImageTeachingEvidence:
    """A freshly authorized teaching and the enforced original-selector MCAP.

    The exact RGB message is identified by the teaching's hashes and original
    coordinates. Other messages permitted by that source selector may be present.
    """

    teaching_json: bytes
    source: SourceEvidence

    @property
    def teaching(self):
        return json.loads(self.teaching_json)

    def __repr__(self):
        return "ImageTeachingEvidence(<redacted>)"


def _integer(value, lower, upper):
    if type(value) is not int or not lower <= value <= upper:
        raise ValueError
    return value


def _signed_number(value, lower, upper):
    if not isinstance(value, str) or not re.fullmatch(r"0|-?[1-9][0-9]{0,19}", value):
        raise ValueError
    number = int(value)
    if not lower <= number <= upper:
        raise ValueError
    return number


def _stamp(value):
    _object(value, "seconds nanos")
    return (
        _signed_number(value["seconds"], -62_135_596_800, 253_402_300_799),
        _integer(value["nanos"], 0, 999_999_999),
    )


def _scope_argument(value):
    scope = _decode_closed(value.SerializeToString(deterministic=True), Scope)
    _scope(scope)
    if scope != Scope(
        tenant_id=scope.tenant_id,
        site_id=scope.site_id,
        purpose=scope.purpose,
        privacy_class=scope.privacy_class,
    ):
        raise ValueError
    return scope


def _clocks(value):
    _object(value, "source_time session_time parent_lineage_sha256 parent_receipt_sha256")
    source, session = value["source_time"], value["session_time"]
    _object(
        source,
        "domain clock_id segment_id ticks ticks_per_second uncertainty_ns wrap_modulus_ticks wrap_count wall_time_label_rfc3339 leap_second_label",
    )
    if source["domain"] not in (
        "DEVICE_MONOTONIC",
        "MEDIA_PRESENTATION",
        "ARKIT",
        "AUDIO",
    ) or not _opaque_id(source["clock_id"]):
        raise ValueError
    _signed_number(source["ticks"], -(2**63), 2**63 - 1)
    for name in ("segment_id", "ticks_per_second"):
        _number(source[name], 2**64 - 1, 1)
    for name in ("uncertainty_ns", "wrap_modulus_ticks", "wrap_count"):
        if source[name] is not None:
            _number(source[name], 2**64 - 1, 1 if name == "wrap_modulus_ticks" else 0)
    if type(source["leap_second_label"]) is not bool or (
        source["wall_time_label_rfc3339"] is not None
        and not _opaque_id(source["wall_time_label_rfc3339"])
    ):
        raise ValueError
    _object(session, "time_ns uncertainty_ns mapping_receipt_sha256")
    _number(session["time_ns"], 2**63 - 1)
    if session["uncertainty_ns"] is not None:
        _number(session["uncertainty_ns"], 2**64 - 1)
    _sha(session["mapping_receipt_sha256"])
    parents = value["parent_lineage_sha256"]
    if not isinstance(parents, list) or not 1 <= len(parents) <= 1024:
        raise ValueError
    for parent in parents:
        _sha(parent)
    _sha(value["parent_receipt_sha256"])


def _effects(value):
    _object(
        value,
        "assertion_event_id source_import_id object_entity_id place_entity_id object_alias_id place_alias_id claim_id",
    )
    for field, identity in value.items():
        if field.endswith("alias_id") and identity is None:
            continue
        _uuid(identity)
    if value["object_entity_id"] == value["place_entity_id"]:
        raise ValueError


def _item(item, api_version):
    _object(
        item,
        "effects source_import_request_sha256 object_name place_name claim_status proposer_type proposed_by_actor_id predicate initial_confidence initial_confidence_ieee754_hex world_valid_time recorded_at independently_observed image",
    )
    _effects(item["effects"])
    _sha(item["source_import_request_sha256"])
    _uuid(item["proposed_by_actor_id"])
    if (
        item["claim_status"] != "PROPOSED"
        or item["proposer_type"] != "HUMAN"
        or item["predicate"] != "normal_location"
        or item["independently_observed"] is not False
    ):
        raise ValueError
    confidence = item["initial_confidence"]
    if (
        type(confidence) not in (int, float)
        or not math.isfinite(confidence)
        or not 0 <= confidence <= 1
        or struct.pack(">d", confidence).hex() != item["initial_confidence_ieee754_hex"]
    ):
        raise ValueError
    for endpoint in ("object", "place"):
        name = item[f"{endpoint}_name"]
        if (name is None) != (item["effects"][f"{endpoint}_alias_id"] is None):
            raise ValueError
        if name is not None and (not _opaque_id(name) or name.strip() != name):
            raise ValueError
    valid = item["world_valid_time"]
    _object(valid, "start end")
    start = _stamp(valid["start"])
    if valid["end"] is not None and _stamp(valid["end"]) <= start:
        raise ValueError
    recorded = _stamp(item["recorded_at"])
    _image_report(item["image"], item["effects"]["source_import_id"], api_version)
    return recorded, item["effects"]["assertion_event_id"]


def _image_report(image, import_id, api_version):
    _object(
        image,
        "source_event_id reference_ordinal message_wire_sha256 header_wire_sha256 pixel_payload_sha256 width height original_record_ordinal original_message_ordinal original_channel_message_ordinal original_channel_id original_sequence original_log_time_ns original_publish_time_ns clocks evidence_path",
    )
    _uuid(image["source_event_id"])
    _integer(image["reference_ordinal"], 0, 255)
    for name in ("message_wire_sha256", "header_wire_sha256", "pixel_payload_sha256"):
        _sha(image[name])
    if _integer(image["width"], 1, 16_384) * _integer(image["height"], 1, 16_384) > 16_777_216:
        raise ValueError
    for name in (
        "record_ordinal",
        "message_ordinal",
        "channel_message_ordinal",
        "log_time_ns",
        "publish_time_ns",
    ):
        _number(image[f"original_{name}"], 2**64 - 1)
    _integer(image["original_channel_id"], 0, 65_535)
    _integer(image["original_sequence"], 0, 2**32 - 1)
    _clocks(image["clocks"])
    if (
        image["evidence_path"]
        != f"/{api_version}/homewalk/source-imports/{import_id}/evidence/{image['source_event_id']}/{image['reference_ordinal']}/mcap"
    ):
        raise ValueError


def _report(wire, scope, name, identity, api_version):
    value = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
    _object(value, "contract_version checked_at scope matching_object_ids items")
    if value["contract_version"] != f"engram.homewalk-human-image-teaching/{api_version}" or value[
        "scope"
    ] != {
        "tenant_id": str(UUID(bytes=scope.tenant_id)),
        "site_id": str(UUID(bytes=scope.site_id)),
        "purpose": scope.purpose,
        "privacy_class": PrivacyClass.Name(scope.privacy_class),
    }:
        raise ValueError
    checked_at = _stamp(value["checked_at"])
    items = value["items"]
    if not isinstance(items, list) or len(items) > 32:
        raise ValueError
    order = [_item(item, api_version) for item in items]
    if order != sorted(order) or any(recorded > checked_at for recorded, _ in order):
        raise ValueError
    for key in ("assertion_event_id", "claim_id"):
        ids = [item["effects"][key] for item in items]
        if len(set(ids)) != len(ids):
            raise ValueError
    objects = sorted({item["effects"]["object_entity_id"] for item in items})
    if value["matching_object_ids"] != objects:
        raise ValueError
    if identity is not None and any(object_id != identity for object_id in objects):
        raise ValueError
    if name is not None and any(
        not any(
            item["effects"]["object_entity_id"] == object_id and item["object_name"] == name
            for item in items
        )
        for object_id in objects
    ):
        raise ValueError
    return ImageTeachingRead(wire)


def query_image_teachings(
    api_base,
    memory_capability,
    expected_scope,
    *,
    object_name=None,
    object_id=None,
    timeout_seconds=35.0,
    source_contract=SourceImportContract.PARTICIPANT,
):
    """Query one exact name or canonical ID; retain every matching object and teaching.

    Every call performs a fresh bounded authorized read. No cached facts, automatic
    retries, inferred identity merges or independently observed facts are returned.
    """
    host, port = _transport_arguments(api_base, memory_capability, timeout_seconds)
    api_version = _source_api_version(source_contract)
    try:
        scope = _scope_argument(expected_scope)
        if (object_name is None) == (object_id is None):
            raise ValueError
        if object_name is not None:
            if not _opaque_id(object_name) or object_name.strip() != object_name:
                raise ValueError
            query = "object_name=" + quote(object_name, safe="")
        else:
            _uuid(object_id)
            query = "object_id=" + object_id
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    return _send_request(
        host,
        port,
        timeout_seconds,
        "GET",
        f"/{api_version}/homewalk/image-teachings?" + query,
        {
            "Accept": "application/json",
            "X-Engram-Homewalk-Contract": f"engram.homewalk-human-image-teaching/{api_version}",
            "X-Engram-Memory-Capability": memory_capability,
        },
        None,
        lambda response: _report(
            _response_wire(response, "GET", STATUSES, "application/json", 1_048_576, MEMORY_VARY),
            scope,
            object_name,
            object_id,
            api_version,
        ),
    )


def admit_image_teaching(
    api_base, review_capability, signed_event_wire, expected_scope, *, timeout_seconds=35.0
):
    """Retain the caller's exact newly HUMAN-signed Event; exact retry is supported.

    The receiver authenticates the HUMAN source. This operation does not allocate
    identities, store a Claim, or grant permission to the caller.
    """
    return _admit_image_source(
        api_base,
        review_capability,
        signed_event_wire,
        expected_scope,
        timeout_seconds,
        SCHEMA,
        decode_human_image_teaching,
        ADMISSION_CONTRACT,
        "/v1/homewalk/human-image-teaching-assertions",
    )


def _admit_image_source(
    api_base,
    review_capability,
    signed_event_wire,
    expected_scope,
    timeout_seconds,
    schema,
    decoder,
    contract,
    path,
):
    from engram.crypto import admit_event_wire, content_hash

    host, port = _transport_arguments(api_base, review_capability, timeout_seconds)
    try:
        scope = _scope_argument(expected_scope)
        admitted = admit_event_wire(signed_event_wire)
        event = admitted.event
        if (
            (event.event_type, event.payload.type_url, event.schema_version) != schema
            or not event.HasField("signature")
            or event.content_hash != content_hash(admitted)
            or event.robot_id
            or event.robot_boot_id
            or event.HasField("source_sequence")
            or event.tenant_id != scope.tenant_id
            or event.site_id != scope.site_id
            or event.privacy_class != scope.privacy_class
            or decoder(event.payload.value).scope != scope
        ):
            raise ValueError
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None

    def result(response):
        wire = _response_wire(
            response,
            "POST",
            STATUSES,
            "application/json",
            4096,
            WRITE_VARY,
            empty_error_bodies=True,
        )
        value = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
        _object(value, "contractVersion eventId disposition admissionScope")
        if (
            value["contractVersion"] != contract
            or value["eventId"] != str(UUID(bytes=event.event_id))
            or value["disposition"] not in ("ACCEPTED", "DUPLICATE")
            or value["admissionScope"] != "local-development-only"
        ):
            raise ValueError
        return ImageTeachingReceipt(wire)

    return _send_request(
        host,
        port,
        timeout_seconds,
        "POST",
        path,
        {
            "Accept": "application/json",
            "Content-Type": "application/x-protobuf",
            "X-Engram-Homewalk-Contract": contract,
            "X-Engram-Review-Capability": review_capability,
        },
        signed_event_wire,
        result,
    )


def consume_image_teaching(
    api_base,
    import_capability,
    source_import_id,
    assertion_event_id,
    *,
    timeout_seconds=35.0,
    source_contract=SourceImportContract.PARTICIPANT,
):
    """Create/select both endpoints and store one HUMAN PROPOSED Claim atomically.

    Repeating the same immutable Event/import pair rechecks current access and
    returns the same effect IDs. A timeout has an unknown outcome; the caller
    reconciles using this exact pair, without manufacturing replacement IDs.
    """
    host, port = _transport_arguments(api_base, import_capability, timeout_seconds)
    api_version = _source_api_version(source_contract)
    contract = f"engram.homewalk-human-image-teaching/{api_version}"
    try:
        _uuid(source_import_id)
        _uuid(assertion_event_id)
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None

    def result(response):
        wire = _response_wire(
            response, "POST", STATUSES, "application/json", 4096, "X-Engram-Import-Capability"
        )
        value = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
        _object(value, "contract_version phase claim_status proposer_type effects")
        _effects(value["effects"])
        if (
            value["contract_version"] != contract
            or value["phase"] != "TEACHING_STORED"
            or value["claim_status"] != "PROPOSED"
            or value["proposer_type"] != "HUMAN"
            or value["effects"]["source_import_id"] != source_import_id
            or value["effects"]["assertion_event_id"] != assertion_event_id
        ):
            raise ValueError
        return ImageTeachingReceipt(wire)

    return _send_request(
        host,
        port,
        timeout_seconds,
        "POST",
        f"/{api_version}/homewalk/source-imports/{source_import_id}/image-teachings/{assertion_event_id}",
        {
            "Accept": "application/json",
            "X-Engram-Homewalk-Contract": contract,
            "X-Engram-Import-Capability": import_capability,
        },
        b"",
        result,
    )


def read_image_teaching_evidence(
    api_base,
    memory_capability,
    evidence_capability,
    expected_scope,
    object_id,
    assertion_event_id,
    *,
    timeout_seconds=35.0,
    source_contract=SourceImportContract.PARTICIPANT,
    evidence_contract=None,
):
    """Requery the teaching, then fetch fresh authorized metadata and original bytes.

    One total deadline covers all three requests. No prior response authorizes
    this read. Missing/denied teaching or source evidence is returned as a failure,
    without a cached teaching prefix. Media decoding belongs to the consumer.
    """
    _transport_arguments(api_base, memory_capability, timeout_seconds)
    _transport_arguments(api_base, evidence_capability, timeout_seconds)
    evidence_contract = _evidence_contract(source_contract, evidence_contract)
    try:
        _uuid(object_id)
        _uuid(assertion_event_id)
        if memory_capability == evidence_capability:
            raise ValueError
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    deadline = time.monotonic() + timeout_seconds
    try:
        memory = query_image_teachings(
            api_base,
            memory_capability,
            expected_scope,
            object_id=object_id,
            timeout_seconds=_remaining(deadline),
            source_contract=source_contract,
        )
        matches = [
            item
            for item in memory.report["items"]
            if item["effects"]["assertion_event_id"] == assertion_event_id
        ]
        if len(matches) != 1:
            raise ImportClientError("NOT_VISIBLE", status=404)
        teaching = matches[0]
        source = _read_selected_image_evidence(
            api_base,
            memory_capability,
            evidence_capability,
            expected_scope,
            teaching,
            deadline,
            source_contract,
            evidence_contract,
        )
        return ImageTeachingEvidence(
            json.dumps(teaching, separators=(",", ":"), allow_nan=False).encode(), source
        )
    except TimeoutError:
        raise ImportClientError("TIMEOUT") from None


def _read_selected_image_evidence(
    api_base,
    memory_capability,
    evidence_capability,
    expected_scope,
    teaching,
    deadline,
    source_contract,
    evidence_contract=None,
):
    image = teaching["image"]
    reference = SourceEvidenceReference(
        teaching["effects"]["source_import_id"],
        image["source_event_id"],
        image["reference_ordinal"],
        teaching["source_import_request_sha256"],
    )
    source = read_source_evidence(
        api_base,
        memory_capability,
        evidence_capability,
        reference,
        expected_scope,
        timeout_seconds=_remaining(deadline),
        source_contract=source_contract,
        evidence_contract=evidence_contract,
    )
    messages = [
        message
        for message in source.metadata.report["messages"]
        if message["data_sha256"] == image["message_wire_sha256"]
    ]
    if len(messages) != 1 or any(
        messages[0][name] != str(image[f"original_{name}"])
        for name in (
            "record_ordinal",
            "message_ordinal",
            "channel_message_ordinal",
            "channel_id",
            "sequence",
            "log_time_ns",
            "publish_time_ns",
        )
    ):
        raise ImportClientError("INVALID_RESPONSE")
    _remaining(deadline)
    return source

"""Explicit personal correction history over current authorized receiver reads."""

from dataclasses import dataclass
import json
import math
import struct
import time
from urllib.parse import quote

from engram.homewalk_client import (
    ImportClientError,
    _remaining,
    _response_wire,
    _send_request,
    _transport_arguments,
)
from engram.homewalk_demo import _opaque_id
from engram.homewalk_image_teaching_client import (
    MEMORY_VARY,
    STATUSES,
    _report as _original_report,
    _scope_argument,
    _stamp,
)
from engram.homewalk_image_teaching_client import (
    ImageTeachingReceipt,
    _admit_image_source,
    _read_selected_image_evidence,
)
from engram.homewalk_image_correction import SCHEMA, VERSION, decode_human_image_correction
from engram.homewalk_source_evidence_client import (
    SourceEvidence,
    _evidence_contract,
    _object,
    _unique,
    _uuid,
)
from engram.homewalk_source_import import SourceImportContract

HISTORY_CONTRACT = "engram.homewalk-image-teaching-history/v1"
ADMISSION_CONTRACT = "engram.homewalk-human-image-correction-admission/v1"


@dataclass(frozen=True, repr=False)
class ImageTeachingHistory:
    """A current-authorized complete testimony chain, never reusable permission."""

    original_json: bytes

    @property
    def report(self):
        return json.loads(self.original_json)

    def __repr__(self):
        return "ImageTeachingHistory(<redacted>)"


@dataclass(frozen=True, repr=False)
class ImageTeachingHistoryEvidence:
    """Freshly authorized correction history and its exact original source selector."""

    history_json: bytes
    source: SourceEvidence

    @property
    def history(self):
        return json.loads(self.history_json)

    def __repr__(self):
        return "ImageTeachingHistoryEvidence(<redacted>)"


def _effects(value):
    _object(
        value,
        "correction_event_id assertion_event_id source_import_id target_claim_id claim_id object_entity_id place_entity_id corrects_edge_id evidence_edge_id",
    )
    for identity in value.values():
        _uuid(identity)
    if (
        value["target_claim_id"] == value["claim_id"]
        or value["object_entity_id"] == value["place_entity_id"]
        or value["corrects_edge_id"] == value["evidence_edge_id"]
    ):
        raise ValueError


def _report(wire, scope, name, identity):
    value = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
    _object(value, "contract_version checked_at scope matching_object_ids items")
    if value["contract_version"] != HISTORY_CONTRACT or not isinstance(value["items"], list):
        raise ValueError
    for item in value["items"]:
        _object(item, "original corrections current_claim_id")
    # Each original section has the existing closed personal teaching shape.
    # Reuse that validation; no old-protocol read or old-protocol result is exposed.
    originals = dict(
        value,
        contract_version="engram.homewalk-human-image-teaching/v2",
        items=[item["original"] for item in value["items"]],
    )
    _original_report(json.dumps(originals, allow_nan=False).encode(), scope, name, identity, "v2")
    claims = {item["original"]["effects"]["claim_id"] for item in value["items"]}
    events = {item["original"]["effects"]["assertion_event_id"] for item in value["items"]}
    edges = set()
    checked = _stamp(value["checked_at"])
    for item in value["items"]:
        original, corrections = item["original"], item["corrections"]
        if not isinstance(corrections, list) or len(corrections) > 32:
            raise ValueError
        current = original["effects"]["claim_id"]
        place = original["effects"]["place_entity_id"]
        recorded = _stamp(original["recorded_at"])
        for correction in corrections:
            _object(
                correction,
                "effects claim_status proposer_type proposed_by_actor_id predicate initial_confidence initial_confidence_ieee754_hex world_valid_time recorded_at independently_observed reason source_import_request_sha256 evidence_path",
            )
            effect = correction["effects"]
            _effects(effect)
            confidence = correction["initial_confidence"]
            when = _stamp(correction["recorded_at"])
            if (
                correction["claim_status"] != "PROPOSED"
                or correction["proposer_type"] != "HUMAN"
                or correction["predicate"] != "normal_location"
                or correction["independently_observed"] is not False
                or correction["proposed_by_actor_id"] != original["proposed_by_actor_id"]
                or correction["world_valid_time"] != original["world_valid_time"]
                or correction["source_import_request_sha256"]
                != original["source_import_request_sha256"]
                or correction["evidence_path"] != original["image"]["evidence_path"]
                or type(confidence) not in (float, int)
                or not math.isfinite(confidence)
                or not 0 <= confidence <= 1
                or struct.pack(">d", confidence).hex()
                != correction["initial_confidence_ieee754_hex"]
                or not isinstance(correction["reason"], str)
                or not _opaque_id(correction["reason"])
                or correction["reason"].strip() != correction["reason"]
                or not recorded <= when <= checked
                or effect["target_claim_id"] != current
                or effect["place_entity_id"] == place
                or any(
                    effect[key] != original["effects"][key]
                    for key in ("assertion_event_id", "source_import_id", "object_entity_id")
                )
                or effect["claim_id"] in claims
                or effect["correction_event_id"] in events
                or effect["corrects_edge_id"] in edges
                or effect["evidence_edge_id"] in edges
            ):
                raise ValueError
            claims.add(effect["claim_id"])
            events.add(effect["correction_event_id"])
            edges.update((effect["corrects_edge_id"], effect["evidence_edge_id"]))
            current, place, recorded = effect["claim_id"], effect["place_entity_id"], when
        if item["current_claim_id"] != current:
            raise ValueError
    return ImageTeachingHistory(wire)


def query_image_teaching_history(
    api_base,
    memory_capability,
    expected_scope,
    *,
    object_name=None,
    object_id=None,
    timeout_seconds=35.0,
):
    """Read original and correcting HUMAN testimony through explicit personal history.

    Each invocation makes a new authorized request. The current Claim is the
    selected testimony, not an independently observed physical location.
    """
    host, port = _transport_arguments(api_base, memory_capability, timeout_seconds)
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
        "/v1/homewalk/image-teaching-history?" + query,
        {
            "Accept": "application/json",
            "X-Engram-Homewalk-Contract": HISTORY_CONTRACT,
            "X-Engram-Memory-Capability": memory_capability,
        },
        None,
        lambda response: _report(
            _response_wire(response, "GET", STATUSES, "application/json", 1_048_576, MEMORY_VARY),
            scope,
            object_name,
            object_id,
        ),
    )


def admit_image_correction(
    api_base, review_capability, signed_event_wire, expected_scope, *, timeout_seconds=35.0
):
    """Admit the exact newly HUMAN-signed correction under its explicit source policy.

    Source admission has no canonical correction effects. It requires current
    REVIEW permission and does not create a source-policy permission.
    """
    return _admit_image_source(
        api_base,
        review_capability,
        signed_event_wire,
        expected_scope,
        timeout_seconds,
        SCHEMA,
        decode_human_image_correction,
        ADMISSION_CONTRACT,
        "/v1/homewalk/human-image-correction-assertions",
    )


def consume_image_correction(
    api_base,
    import_capability,
    source_import_id,
    assertion_event_id,
    correction_event_id,
    *,
    timeout_seconds=35.0,
):
    """Append a canonical correction; retry the exact three IDs after unknown outcome.

    Current IMPORT and the correction's current HUMAN REVIEW remain required.
    This operation cannot select a different source, target, interval or prior
    than the retained signed intent. Old Claims and evidence remain immutable.
    """
    host, port = _transport_arguments(api_base, import_capability, timeout_seconds)
    try:
        for identity in (source_import_id, assertion_event_id, correction_event_id):
            _uuid(identity)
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
            value["contract_version"] != VERSION
            or value["phase"] != "CORRECTION_STORED"
            or value["claim_status"] != "PROPOSED"
            or value["proposer_type"] != "HUMAN"
            or value["effects"]["source_import_id"] != source_import_id
            or value["effects"]["assertion_event_id"] != assertion_event_id
            or value["effects"]["correction_event_id"] != correction_event_id
        ):
            raise ValueError
        return ImageTeachingReceipt(wire)

    return _send_request(
        host,
        port,
        timeout_seconds,
        "POST",
        f"/v1/homewalk/source-imports/{source_import_id}/image-teachings/{assertion_event_id}/corrections/{correction_event_id}",
        {
            "Accept": "application/json",
            "X-Engram-Homewalk-Contract": VERSION,
            "X-Engram-Import-Capability": import_capability,
        },
        b"",
        result,
    )


def read_image_teaching_history_evidence(
    api_base,
    memory_capability,
    evidence_capability,
    expected_scope,
    object_id,
    assertion_event_id,
    *,
    timeout_seconds=35.0,
    evidence_contract=None,
):
    """Requery the whole history, then obtain current-authorized original metadata/bytes.

    No cached history prefix is returned if either permission or exact evidence
    becomes unavailable. One deadline covers the three public requests.
    """
    _transport_arguments(api_base, memory_capability, timeout_seconds)
    _transport_arguments(api_base, evidence_capability, timeout_seconds)
    evidence_contract = _evidence_contract(SourceImportContract.PERSONAL, evidence_contract)
    try:
        _uuid(object_id)
        _uuid(assertion_event_id)
        if memory_capability == evidence_capability:
            raise ValueError
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    deadline = time.monotonic() + timeout_seconds
    try:
        report = query_image_teaching_history(
            api_base,
            memory_capability,
            expected_scope,
            object_id=object_id,
            timeout_seconds=_remaining(deadline),
        )
        matches = [
            item
            for item in report.report["items"]
            if item["original"]["effects"]["assertion_event_id"] == assertion_event_id
        ]
        if len(matches) != 1:
            raise ImportClientError("NOT_VISIBLE", status=404)
        history = matches[0]
        source = _read_selected_image_evidence(
            api_base,
            memory_capability,
            evidence_capability,
            expected_scope,
            history["original"],
            deadline,
            SourceImportContract.PERSONAL,
            evidence_contract,
        )
        return ImageTeachingHistoryEvidence(
            json.dumps(history, separators=(",", ":"), allow_nan=False).encode(), source
        )
    except TimeoutError:
        raise ImportClientError("TIMEOUT") from None

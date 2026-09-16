"""Fresh authorized HUMAN identity decisions without inferred relationships."""

from dataclasses import dataclass
import json
import math
from uuid import UUID

from engram.homewalk_client import (
    ImportClientError,
    _response_wire,
    _send_request,
    _transport_arguments,
)
from engram.homewalk_demo import _opaque_id
from engram.homewalk_image_identity import SCHEMA, VERSION, decode_human_image_identity
from engram.homewalk_image_teaching_client import (
    MEMORY_VARY,
    STATUSES,
    _image_report,
    _admit_image_source,
    _scope_argument,
    _stamp,
)
from engram.homewalk_source_evidence_client import _object, _sha, _unique, _uuid
from engram.v1.common_pb2 import PrivacyClass


@dataclass(frozen=True, repr=False)
class ImageIdentityRead:
    """One current authorized result, never cached permission or observed truth."""

    original_json: bytes

    @property
    def report(self):
        return json.loads(self.original_json)

    def __repr__(self):
        return "ImageIdentityRead(<redacted>)"


def _effects(value, import_id, assertion_id):
    _object(value, "assertion_event_id source_import_id entity_id alias_id")
    for key, identity in value.items():
        if key != "alias_id" or identity is not None:
            _uuid(identity)
    if value["assertion_event_id"] != assertion_id or value["source_import_id"] != import_id:
        raise ValueError


def _path(import_id, assertion_id):
    try:
        _uuid(import_id)
        _uuid(assertion_id)
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    return f"/v2/homewalk/source-imports/{import_id}/image-identities/{assertion_id}"


def _report(wire, scope, import_id, assertion_id):
    value = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
    _object(
        value,
        "contract_version checked_at scope effects entity_type decision name image_point reviewer_type reviewed_by_actor_id recorded_at independently_observed relationship_asserted source_import_request_sha256 image",
    )
    _effects(value["effects"], import_id, assertion_id)
    if (
        value["contract_version"] != VERSION
        or value["entity_type"] not in ("OBJECT_INSTANCE", "PLACE")
        or value["reviewer_type"] != "HUMAN"
        or value["relationship_asserted"] is not False
        or value["independently_observed"] is not False
        or _stamp(value["recorded_at"]) > _stamp(value["checked_at"])
        or value["scope"]
        != {
            "tenant_id": str(UUID(bytes=scope.tenant_id)),
            "site_id": str(UUID(bytes=scope.site_id)),
            "purpose": scope.purpose,
            "privacy_class": PrivacyClass.Name(scope.privacy_class),
        }
    ):
        raise ValueError
    _uuid(value["reviewed_by_actor_id"])
    _sha(value["source_import_request_sha256"])
    name = value["name"]
    if value["decision"] == "CREATE_DISTINCT":
        if value["effects"]["alias_id"] is None or not _opaque_id(name) or name.strip() != name:
            raise ValueError
    elif (
        value["decision"] != "SELECT_EXISTING"
        or name is not None
        or value["effects"]["alias_id"] is not None
    ):
        raise ValueError
    point = value["image_point"]
    if point is not None:
        _object(point, "x y")
        if any(
            type(v) not in (int, float) or not math.isfinite(v) or not 0 <= v <= 1
            for v in point.values()
        ):
            raise ValueError
    _image_report(value["image"], import_id, "v2")
    return ImageIdentityRead(wire)


def read_image_identity(
    api_base,
    memory_capability,
    expected_scope,
    source_import_id,
    assertion_event_id,
    *,
    timeout_seconds=35.0,
):
    """Read this exact identity decision afresh; never create or repair canonical state."""
    host, port = _transport_arguments(api_base, memory_capability, timeout_seconds)
    path = _path(source_import_id, assertion_event_id)
    try:
        scope = _scope_argument(expected_scope)
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    return _send_request(
        host,
        port,
        timeout_seconds,
        "GET",
        path,
        {
            "Accept": "application/json",
            "X-Engram-Homewalk-Contract": VERSION,
            "X-Engram-Memory-Capability": memory_capability,
        },
        None,
        lambda response: _report(
            _response_wire(response, "GET", STATUSES, "application/json", 1_048_576, MEMORY_VARY),
            scope,
            source_import_id,
            assertion_event_id,
        ),
    )


@dataclass(frozen=True, repr=False)
class ImageIdentityReceipt:
    """Exact source or canonical effect correlation, never a permission token."""

    original_json: bytes

    @property
    def report(self):
        return json.loads(self.original_json)

    def __repr__(self):
        return "ImageIdentityReceipt(<redacted>)"


def admit_image_identity(
    api_base,
    review_capability,
    signed_event_wire,
    expected_scope,
    *,
    timeout_seconds=35.0,
):
    """Admit the exact HUMAN-signed Event without creating an identity or relationship."""
    result = _admit_image_source(
        api_base,
        review_capability,
        signed_event_wire,
        expected_scope,
        timeout_seconds,
        SCHEMA,
        decode_human_image_identity,
        "engram.homewalk-human-image-identity-admission/v1",
        "/v1/homewalk/human-image-identity-assertions",
    )
    return ImageIdentityReceipt(result.original_json)


def consume_image_identity(
    api_base,
    import_capability,
    source_import_id,
    assertion_event_id,
    *,
    timeout_seconds=35.0,
):
    """Create/select one identity; reconcile response loss with the same immutable pair."""
    host, port = _transport_arguments(api_base, import_capability, timeout_seconds)
    path = _path(source_import_id, assertion_event_id)

    def result(response):
        wire = _response_wire(
            response, "POST", STATUSES, "application/json", 4096, "X-Engram-Import-Capability"
        )
        value = json.loads(wire.decode("utf-8"), object_pairs_hook=_unique)
        _object(value, "contract_version phase entity_type effects")
        _effects(value["effects"], source_import_id, assertion_event_id)
        if (
            value["contract_version"] != VERSION
            or value["phase"] != "IDENTITY_STORED"
            or value["entity_type"] not in ("OBJECT_INSTANCE", "PLACE")
        ):
            raise ValueError
        return ImageIdentityReceipt(wire)

    return _send_request(
        host,
        port,
        timeout_seconds,
        "POST",
        path,
        {
            "Accept": "application/json",
            "X-Engram-Homewalk-Contract": VERSION,
            "X-Engram-Import-Capability": import_capability,
        },
        b"",
        result,
    )

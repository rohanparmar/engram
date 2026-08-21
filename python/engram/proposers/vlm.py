"""A bounded local OpenAI-compatible VLM Claim proposer."""

from __future__ import annotations

import base64
import copy
import hashlib
import ipaddress
import json
import re
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import NoReturn
from urllib.parse import urlsplit
from uuid import UUID


_ROOT = Path(__file__).resolve().parents[3]
_PROMPT_PATH = _ROOT / "config/prompts/vlm-claim-proposals-v1.txt"
_SCHEMA_PATH = _ROOT / "schemas/model_outputs/claim-proposals-v1.schema.json"
_MAX_IMAGE_BYTES = 16 * 1024 * 1024
_MAX_RESPONSE_BYTES = 1024 * 1024
_TOKEN = re.compile(r"^[a-z][a-z0-9_.:-]{0,127}$")
_MEDIA_TYPES = frozenset({"image/jpeg", "image/png", "image/webp"})
_REPAIR_INSTRUCTION = (
    "Previous output failed the supplied contract. Regenerate from scratch, use only "
    "supplied entity UUIDs, and use an empty alternatives array unless a different "
    "supplied object is genuinely plausible."
)


class VlmError(RuntimeError):
    """Stable, redacted proposer failure."""

    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


@dataclass(frozen=True)
class EntityRef:
    entity_id: UUID
    label: str

    def __post_init__(self) -> None:
        if self.entity_id.version != 7 or not _bounded_text(self.label, 256):
            raise VlmError("INVALID_ENTITY_CONTEXT")


@dataclass(frozen=True)
class VlmConfig:
    endpoint: str
    model_registry_id: UUID
    model_id: str
    model_version: str
    model_sha256: str
    vision_projector_sha256: str
    timeout_seconds: int = 30

    def __post_init__(self) -> None:
        endpoint = urlsplit(self.endpoint)
        try:
            address = ipaddress.ip_address(endpoint.hostname or "")
        except ValueError as error:
            raise VlmError("INVALID_LOCAL_ENDPOINT") from error
        if (
            endpoint.scheme != "http"
            or not address.is_loopback
            or endpoint.username is not None
            or endpoint.password is not None
            or endpoint.query
            or endpoint.fragment
            or endpoint.path != "/v1/chat/completions"
        ):
            raise VlmError("INVALID_LOCAL_ENDPOINT")
        if not _ascii_graphic_token(self.model_id, 256) or not _ascii_graphic_token(
            self.model_version, 256
        ):
            raise VlmError("INVALID_MODEL_IDENTITY")
        if self.model_registry_id.version != 7:
            raise VlmError("INVALID_MODEL_IDENTITY")
        if not _sha256_hex(self.model_sha256) or not _sha256_hex(self.vision_projector_sha256):
            raise VlmError("INVALID_MODEL_DIGEST")
        if type(self.timeout_seconds) is not int or not 1 <= self.timeout_seconds <= 120:
            raise VlmError("INVALID_TIMEOUT")


@dataclass(frozen=True)
class ProposalRequest:
    image: bytes
    media_type: str
    source_event_id: UUID
    evidence_reference_ordinal: int
    entities: tuple[EntityRef, ...]
    predicates: tuple[str, ...]

    def __post_init__(self) -> None:
        if not self.image or len(self.image) > _MAX_IMAGE_BYTES:
            raise VlmError("INVALID_IMAGE")
        if self.media_type not in _MEDIA_TYPES:
            raise VlmError("INVALID_IMAGE_TYPE")
        if self.source_event_id.version != 7 or not (
            type(self.evidence_reference_ordinal) is int
            and 0 <= self.evidence_reference_ordinal <= 255
        ):
            raise VlmError("INVALID_EVIDENCE_CONTEXT")
        entity_ids = [entity.entity_id for entity in self.entities]
        if not 2 <= len(entity_ids) <= 64 or len(entity_ids) != len(set(entity_ids)):
            raise VlmError("INVALID_ENTITY_CONTEXT")
        if (
            not 1 <= len(self.predicates) <= 32
            or len(self.predicates) != len(set(self.predicates))
            or any(_TOKEN.fullmatch(predicate) is None for predicate in self.predicates)
        ):
            raise VlmError("INVALID_PREDICATE_CONTEXT")


@dataclass(frozen=True)
class EvidenceRegion:
    x_min_ppm: int
    y_min_ppm: int
    x_max_ppm: int
    y_max_ppm: int


@dataclass(frozen=True)
class Alternative:
    object_entity_id: UUID
    confidence_ppm: int


@dataclass(frozen=True)
class ProposedClaim:
    subject_entity_id: UUID
    predicate: str
    object_entity_id: UUID
    confidence_ppm: int
    alternatives: tuple[Alternative, ...]
    evidence_region: EvidenceRegion
    status: str = "PROPOSED"


@dataclass(frozen=True)
class ProposalBatch:
    source_event_id: UUID
    evidence_reference_ordinal: int
    model_registry_id: UUID
    model_id: str
    model_version: str
    model_sha256: str
    vision_projector_sha256: str
    model_content_sha256: str
    input_sha256: str
    prompt_sha256: str
    schema_sha256: str
    output_sha256: str
    claims: tuple[ProposedClaim, ...]
    contract_version: str = "engram.vlm-proposal-batch/v1"
    disposition: str = "PROPOSED_ONLY"


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_args: object, **_kwargs: object) -> None:
        return None


class OpenAICompatibleVlm:
    """Calls one pinned loopback model and validates its proposal-only output."""

    def __init__(self, config: VlmConfig) -> None:
        self._config = config
        self._prompt = _PROMPT_PATH.read_bytes()
        self._schema_bytes = _SCHEMA_PATH.read_bytes()
        try:
            schema = json.loads(self._schema_bytes)
        except (UnicodeDecodeError, json.JSONDecodeError) as error:
            raise VlmError("INVALID_LOCAL_SCHEMA") from error
        if not isinstance(schema, dict):
            raise VlmError("INVALID_LOCAL_SCHEMA")
        self._schema = schema

    def propose(self, request: ProposalRequest) -> ProposalBatch:
        context = {
            "entities": [
                {"entity_id": str(entity.entity_id), "label": entity.label}
                for entity in request.entities
            ],
            "predicates": list(request.predicates),
        }
        context_bytes = _canonical_json(context)
        request_schema = _schema_for_request(self._schema, request)
        request_schema_bytes = _canonical_json(request_schema)
        input_sha256 = hashlib.sha256(
            b"engram.vlm-input/v1\0"
            + hashlib.sha256(request.image).digest()
            + b"\0"
            + context_bytes
        ).hexdigest()
        body = {
            "model": self._config.model_id,
            "temperature": 0,
            "messages": [
                {"role": "system", "content": self._prompt.decode("utf-8")},
                {
                    "role": "user",
                    "content": [
                        {"type": "text", "text": context_bytes.decode("utf-8")},
                        {
                            "type": "image_url",
                            "image_url": {
                                "url": "data:"
                                + request.media_type
                                + ";base64,"
                                + base64.b64encode(request.image).decode("ascii")
                            },
                        },
                    ],
                },
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "engram_vlm_claim_proposals_v1",
                    "strict": True,
                    "schema": request_schema,
                },
            },
        }
        encoded_body = _canonical_json(body)
        prompt_sha256 = hashlib.sha256(self._prompt).hexdigest()
        for attempt in range(2):
            try:
                claims, output_sha256 = _decode_response(self._post(encoded_body), request)
                break
            except VlmError as error:
                if attempt == 0 and error.code in {
                    "INVALID_MODEL_RESPONSE",
                    "INVALID_MODEL_OUTPUT",
                }:
                    body["messages"][1]["content"][0]["text"] = (
                        context_bytes.decode("utf-8") + "\n\n" + _REPAIR_INSTRUCTION
                    )
                    prompt_sha256 = hashlib.sha256(
                        self._prompt + b"\n\n" + _REPAIR_INSTRUCTION.encode()
                    ).hexdigest()
                    encoded_body = _canonical_json(body)
                    continue
                raise
        return ProposalBatch(
            source_event_id=request.source_event_id,
            evidence_reference_ordinal=request.evidence_reference_ordinal,
            model_registry_id=self._config.model_registry_id,
            model_id=self._config.model_id,
            model_version=self._config.model_version,
            model_sha256=self._config.model_sha256,
            vision_projector_sha256=self._config.vision_projector_sha256,
            model_content_sha256=_model_content_sha256(
                self._config.model_sha256,
                self._config.vision_projector_sha256,
            ),
            input_sha256=input_sha256,
            prompt_sha256=prompt_sha256,
            schema_sha256=hashlib.sha256(request_schema_bytes).hexdigest(),
            output_sha256=output_sha256,
            claims=claims,
        )

    def _post(self, body: bytes) -> bytes:
        request = urllib.request.Request(
            self._config.endpoint,
            data=body,
            headers={"Accept": "application/json", "Content-Type": "application/json"},
            method="POST",
        )
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), _NoRedirect())
        try:
            with opener.open(request, timeout=self._config.timeout_seconds) as response:
                if response.status != 200:
                    raise VlmError("MODEL_REQUEST_FAILED")
                payload = response.read(_MAX_RESPONSE_BYTES + 1)
        except (OSError, urllib.error.URLError, urllib.error.HTTPError) as error:
            raise VlmError("MODEL_REQUEST_FAILED") from error
        if len(payload) > _MAX_RESPONSE_BYTES:
            raise VlmError("MODEL_RESPONSE_LIMIT_EXCEEDED")
        return payload


def _decode_response(
    response: bytes, request: ProposalRequest
) -> tuple[tuple[ProposedClaim, ...], str]:
    try:
        outer = json.loads(
            response,
            object_pairs_hook=_unique_json_object,
            parse_constant=_reject_json_constant,
        )
        choices = outer["choices"]
        content = choices[0]["message"]["content"]
        output = json.loads(
            content,
            object_pairs_hook=_unique_json_object,
            parse_constant=_reject_json_constant,
        )
    except (KeyError, IndexError, TypeError, UnicodeDecodeError, json.JSONDecodeError) as error:
        raise VlmError("INVALID_MODEL_RESPONSE") from error
    if not isinstance(choices, list) or not choices or not isinstance(content, str):
        raise VlmError("INVALID_MODEL_RESPONSE")
    if not isinstance(output, dict) or set(output) != {"schema_version", "claims"}:
        raise VlmError("INVALID_MODEL_OUTPUT")
    if output["schema_version"] != "engram.vlm-claim-proposals/v1":
        raise VlmError("INVALID_MODEL_OUTPUT")
    raw_claims = output["claims"]
    if not isinstance(raw_claims, list) or len(raw_claims) > 1:
        raise VlmError("INVALID_MODEL_OUTPUT")
    allowed_entities = {entity.entity_id for entity in request.entities}
    allowed_predicates = set(request.predicates)
    claims = tuple(
        _decode_claim(claim, allowed_entities, allowed_predicates) for claim in raw_claims
    )
    propositions = {
        (claim.subject_entity_id, claim.predicate, claim.object_entity_id) for claim in claims
    }
    if len(propositions) != len(claims):
        raise VlmError("INVALID_MODEL_OUTPUT")
    return claims, _model_output_sha256(claims)


def _decode_claim(
    raw: object, allowed_entities: set[UUID], allowed_predicates: set[str]
) -> ProposedClaim:
    keys = {
        "subject_entity_id",
        "predicate",
        "object_entity_id",
        "confidence_ppm",
        "alternatives",
        "evidence_region",
    }
    if not isinstance(raw, dict) or set(raw) != keys:
        raise VlmError("INVALID_MODEL_OUTPUT")
    subject = _allowed_uuid(raw["subject_entity_id"], allowed_entities)
    object_id = _allowed_uuid(raw["object_entity_id"], allowed_entities)
    predicate = raw["predicate"]
    confidence = _ppm(raw["confidence_ppm"])
    alternatives = raw["alternatives"]
    if (
        subject == object_id
        or not isinstance(predicate, str)
        or predicate not in allowed_predicates
        or not isinstance(alternatives, list)
        or alternatives
    ):
        raise VlmError("INVALID_MODEL_OUTPUT")
    decoded_alternatives = tuple(
        _decode_alternative(value, allowed_entities) for value in alternatives
    )
    alternative_ids = [value.object_entity_id for value in decoded_alternatives]
    if (
        subject in alternative_ids
        or object_id in alternative_ids
        or len(alternative_ids) != len(set(alternative_ids))
    ):
        raise VlmError("INVALID_MODEL_OUTPUT")
    region = _decode_region(raw["evidence_region"])
    return ProposedClaim(
        subject_entity_id=subject,
        predicate=predicate,
        object_entity_id=object_id,
        confidence_ppm=confidence,
        alternatives=decoded_alternatives,
        evidence_region=region,
    )


def _decode_alternative(raw: object, allowed_entities: set[UUID]) -> Alternative:
    if not isinstance(raw, dict) or set(raw) != {"object_entity_id", "confidence_ppm"}:
        raise VlmError("INVALID_MODEL_OUTPUT")
    return Alternative(
        object_entity_id=_allowed_uuid(raw["object_entity_id"], allowed_entities),
        confidence_ppm=_ppm(raw["confidence_ppm"]),
    )


def _decode_region(raw: object) -> EvidenceRegion:
    keys = {"x_min_ppm", "y_min_ppm", "x_max_ppm", "y_max_ppm"}
    if not isinstance(raw, dict) or set(raw) != keys:
        raise VlmError("INVALID_MODEL_OUTPUT")
    values = {key: _ppm(raw[key]) for key in keys}
    if values != {
        "x_min_ppm": 0,
        "y_min_ppm": 0,
        "x_max_ppm": 1_000_000,
        "y_max_ppm": 1_000_000,
    }:
        raise VlmError("INVALID_MODEL_OUTPUT")
    return EvidenceRegion(**values)


def _allowed_uuid(value: object, allowed: set[UUID]) -> UUID:
    try:
        parsed = UUID(value) if isinstance(value, str) else None
    except ValueError as error:
        raise VlmError("INVALID_MODEL_OUTPUT") from error
    if parsed is None or parsed not in allowed:
        raise VlmError("INVALID_MODEL_OUTPUT")
    return parsed


def _ppm(value: object) -> int:
    if type(value) is not int or not 0 <= value <= 1_000_000:
        raise VlmError("INVALID_MODEL_OUTPUT")
    return value


def _canonical_json(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode()


def _schema_for_request(schema: dict[str, object], request: ProposalRequest) -> dict[str, object]:
    specialized = copy.deepcopy(schema)
    try:
        properties = specialized["properties"]
        properties["claims"]["maxItems"] = 1
        claim_properties = properties["claims"]["items"]["properties"]
        entity_ids = [str(entity.entity_id) for entity in request.entities]
        claim_properties["subject_entity_id"]["enum"] = entity_ids
        claim_properties["object_entity_id"]["enum"] = entity_ids
        claim_properties["predicate"]["enum"] = list(request.predicates)
        claim_properties["alternatives"]["maxItems"] = 0
        region = claim_properties["evidence_region"]["properties"]
        region["x_min_ppm"]["const"] = 0
        region["y_min_ppm"]["const"] = 0
        region["x_max_ppm"]["const"] = 1_000_000
        region["y_max_ppm"]["const"] = 1_000_000
    except (KeyError, TypeError) as error:
        raise VlmError("INVALID_LOCAL_SCHEMA") from error
    return specialized


def _bounded_text(value: str, max_bytes: int) -> bool:
    return isinstance(value, str) and 1 <= len(value.encode("utf-8")) <= max_bytes


def _ascii_graphic_token(value: str, max_bytes: int) -> bool:
    if not isinstance(value, str):
        return False
    encoded = value.encode("utf-8")
    return 1 <= len(encoded) <= max_bytes and all(0x21 <= byte <= 0x7E for byte in encoded)


def _sha256_hex(value: str) -> bool:
    return len(value) == 64 and all(character in "0123456789abcdef" for character in value)


def _model_content_sha256(model_sha256: str, vision_projector_sha256: str) -> str:
    return hashlib.sha256(
        b"engram.vlm-artifact-set/v1\0"
        + bytes.fromhex(model_sha256)
        + bytes.fromhex(vision_projector_sha256)
    ).hexdigest()


def _model_output_sha256(claims: tuple[ProposedClaim, ...]) -> str:
    hasher = hashlib.sha256()
    hasher.update(b"engram.vlm-output/v1\0")
    hasher.update(len(claims).to_bytes(8, "big"))
    for claim in claims:
        hasher.update(claim.subject_entity_id.bytes)
        predicate = claim.predicate.encode("ascii")
        hasher.update(len(predicate).to_bytes(8, "big"))
        hasher.update(predicate)
        hasher.update(claim.object_entity_id.bytes)
        hasher.update(claim.confidence_ppm.to_bytes(4, "big"))
        hasher.update(len(claim.alternatives).to_bytes(8, "big"))
        for alternative in claim.alternatives:
            hasher.update(alternative.object_entity_id.bytes)
            hasher.update(alternative.confidence_ppm.to_bytes(4, "big"))
        for coordinate in (
            claim.evidence_region.x_min_ppm,
            claim.evidence_region.y_min_ppm,
            claim.evidence_region.x_max_ppm,
            claim.evidence_region.y_max_ppm,
        ):
            hasher.update(coordinate.to_bytes(4, "big"))
    return hasher.hexdigest()


def _reject_json_constant(_value: str) -> NoReturn:
    raise VlmError("INVALID_MODEL_OUTPUT")


def _unique_json_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise VlmError("INVALID_MODEL_OUTPUT")
        result[key] = value
    return result

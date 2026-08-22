"""Build the bounded model-run receipt consumed by Hub proposal ingestion."""

from __future__ import annotations

import json
from dataclasses import asdict, dataclass
from typing import Any
from uuid import UUID

from google.protobuf.struct_pb2 import Struct

from .vlm import ProposalBatch, VlmError


_DISPOSITIONS = frozenset(
    {
        "PROPOSED",
        "QUARANTINED_CALIBRATION_DOMAIN",
        "QUARANTINED_PRIVACY_DOMAIN",
    }
)
_U64_MAX = (1 << 64) - 1


@dataclass(frozen=True)
class ModelRunFacts:
    """Observed serving facts and the trusted policy disposition for one run."""

    calibration_domain: str
    domain_policy_epoch: int
    domain_policy_sha256: str
    serving_runtime: str
    prompt_template_id: str
    sampling_parameters: dict[str, object]
    latency_us: int
    cost_microusd: int
    prompt_tokens: int
    completion_tokens: int
    media_units: int
    cache_status: str
    safety_filters: dict[str, object]
    disposition: str

    def __post_init__(self) -> None:
        for value, maximum in (
            (self.calibration_domain, 128),
            (self.serving_runtime, 256),
            (self.prompt_template_id, 256),
            (self.cache_status, 32),
        ):
            if not _token(value, maximum):
                raise VlmError("INVALID_MODEL_RUN_FACTS")
        for value in (
            self.domain_policy_epoch,
            self.latency_us,
            self.cost_microusd,
            self.prompt_tokens,
            self.completion_tokens,
            self.media_units,
        ):
            if type(value) is not int or not 0 <= value <= _U64_MAX:
                raise VlmError("INVALID_MODEL_RUN_FACTS")
        if self.domain_policy_epoch == 0 or not _sha256(self.domain_policy_sha256):
            raise VlmError("INVALID_MODEL_RUN_FACTS")
        if self.disposition not in _DISPOSITIONS:
            raise VlmError("INVALID_MODEL_RUN_FACTS")
        _bounded_object(self.sampling_parameters)
        _bounded_object(self.safety_filters)


def build_model_run_payload(batch: ProposalBatch, facts: ModelRunFacts) -> Struct:
    """Return the exact Struct payload for a signed model-actor Event."""

    batch_json = _canonical_json(_jsonable(asdict(batch)))
    if len(batch_json.encode()) > 1024 * 1024:
        raise VlmError("MODEL_RUN_LIMIT_EXCEEDED")
    fields = {
        "contract_version": "engram.model-proposal-run/v1",
        "proposal_batch_json": batch_json,
        "calibration_domain": facts.calibration_domain,
        "domain_policy_epoch": str(facts.domain_policy_epoch),
        "domain_policy_sha256": facts.domain_policy_sha256,
        "serving_runtime": facts.serving_runtime,
        "prompt_template_id": facts.prompt_template_id,
        "sampling_parameters_json": _canonical_json(facts.sampling_parameters),
        "latency_us": str(facts.latency_us),
        "cost_microusd": str(facts.cost_microusd),
        "prompt_tokens": str(facts.prompt_tokens),
        "completion_tokens": str(facts.completion_tokens),
        "media_units": str(facts.media_units),
        "cache_status": facts.cache_status,
        "safety_filters_json": _canonical_json(facts.safety_filters),
        "disposition": facts.disposition,
    }
    payload = Struct()
    payload.update(fields)
    return payload


def serialize_model_run_payload(batch: ProposalBatch, facts: ModelRunFacts) -> bytes:
    """Serialize the run payload deterministically for `google.protobuf.Any`."""

    return build_model_run_payload(batch, facts).SerializeToString(deterministic=True)


def _bounded_object(value: object) -> None:
    if not isinstance(value, dict):
        raise VlmError("INVALID_MODEL_RUN_FACTS")
    encoded = _canonical_json(value).encode()
    if len(encoded) > 4096:
        raise VlmError("MODEL_RUN_LIMIT_EXCEEDED")


def _token(value: object, maximum: int) -> bool:
    if not isinstance(value, str):
        return False
    encoded = value.encode()
    return 1 <= len(encoded) <= maximum and all(0x21 <= byte <= 0x7E for byte in encoded)


def _sha256(value: object) -> bool:
    return (
        isinstance(value, str)
        and len(value) == 64
        and all(character in "0123456789abcdef" for character in value)
    )


def _canonical_json(value: object) -> str:
    try:
        return json.dumps(
            value,
            allow_nan=False,
            ensure_ascii=False,
            separators=(",", ":"),
            sort_keys=True,
        )
    except (TypeError, ValueError) as error:
        raise VlmError("INVALID_MODEL_RUN_FACTS") from error


def _jsonable(value: Any) -> Any:
    if isinstance(value, UUID):
        return str(value)
    if isinstance(value, dict):
        return {key: _jsonable(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [_jsonable(item) for item in value]
    return value

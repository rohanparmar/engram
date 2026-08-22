#!/usr/bin/env python3
"""Conformance checks for the M4-008 model-proposal Inspector contract."""

from __future__ import annotations

import copy
from pathlib import Path

from robot_manifest_schema_contract import (
    SchemaValidationError,
    parse_openapi,
    validate_schema,
)


ROOT = Path(__file__).resolve().parents[1]
OPENAPI = ROOT / "api" / "openapi.yaml"
MODEL_EVENT_ID = "019c8f20-0000-7000-8000-000000000021"
SOURCE_EVENT_ID = "019c8f20-0000-7000-8000-000000000020"
TIMESTAMP_MIN_NS = -62_135_596_800_000_000_000
TIMESTAMP_MAX_NS = 253_402_300_799_999_999_999
UINT64_MAX = 18_446_744_073_709_551_615


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(message)


def representative_response() -> dict:
    return {
        "contract_version": "engram.inspector-model-proposal/draft-v1",
        "authority_evaluated": False,
        "access_profile": "engram.local-memory-inspector-capability/v1",
        "receipt_authority": "LOCAL_DEVELOPMENT_ONLY",
        "truth_boundary": {
            "model_output_kind": "PROPOSAL",
            "belief_status": "NOT_A_BELIEF",
            "claim_materialization": "PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED",
            "direct_belief_materialization_allowed": False,
        },
        "durable_disposition": "PROPOSED",
        "run": {
            "event_id": MODEL_EVENT_ID,
            "source_actor_id": "019c8f20-0000-7000-8000-000000000032",
            "observed_at_ns": "1787321600123000000",
            "recorded_at_ns": "1787321601456000000",
            "trace_id": "44" * 16,
            "content_blake3": "55" * 32,
            "input_sha256": "ba" * 32,
            "privacy_class": "SITE_INTERNAL",
        },
        "model": {
            "registry_id": "019c8f20-0000-7000-8000-000000000010",
            "model_id": "smolvlm-local",
            "version": "model-version+runtime",
            "model_sha256": "9d" * 32,
            "vision_projector_sha256": "d1" * 32,
            "content_sha256": "63" * 32,
            "serving_runtime": "llama.cpp-b10567",
            "calibration_domain": "visual-relation-demo",
        },
        "prompt": {
            "run_contract_version": "engram.model-proposal-run/v1",
            "output_contract_version": "engram.vlm-proposal-batch/v1",
            "event_schema_version": "draft-0001",
            "template_id": "vlm-claim-proposals-v1",
            "prompt_sha256": "7f" * 32,
            "schema_sha256": "5b" * 32,
            "sampling_parameters": {"temperature": 0},
        },
        "output": {
            "sha256": "26" * 32,
            "claims": [
                {
                    "subject_entity_id": "019c8f20-0000-7000-8000-000000000002",
                    "predicate": "supports",
                    "object_entity_id": "019c8f20-0000-7000-8000-000000000001",
                    "confidence_ppm": 850000,
                    "alternatives": [],
                    "evidence_region": {
                        "x_min_ppm": 0,
                        "y_min_ppm": 0,
                        "x_max_ppm": 1000000,
                        "y_max_ppm": 1000000,
                    },
                    "status": "PROPOSED",
                }
            ],
        },
        "evidence": {
            "event_id": SOURCE_EVENT_ID,
            "reference_ordinal": 0,
            "evidence_id": "019c8f20-0000-7000-8000-000000000040",
            "start_time_ns": "1787321600000000000",
            "end_time_ns": "1787321601000000000",
            "frame_start": "0",
            "frame_end": "29",
            "coordinate_frame": "camera_optical",
            "channel_or_topic": "/camera/rgb",
            "transcript_span": "",
            "exact_mcap_available": True,
            "rerun_available": True,
        },
        "usage": {
            "prompt_tokens": "128",
            "completion_tokens": "32",
            "media_units": "1",
            "latency_us": "125000",
            "cost_microusd": "0",
            "cache_status": "MISS",
        },
        "safety_filters": {"enabled": True},
        "policy": {"epoch": "1", "sha256": "a3" * 32},
    }


document = parse_openapi(OPENAPI.read_text(encoding="utf-8"))
path = document["paths"].get("/v1/model-proposals/{event_id}")
require(path is not None, "model proposal Inspector path is missing")
operation = path["get"]
require(operation["operationId"] == "getModelProposal", "operation ID changed")
require("query" in operation["description"], "query-free contract must be documented")
require("Belief" in operation["description"], "Proposal versus Belief boundary is missing")
header = next(
    parameter
    for parameter in operation["parameters"]
    if parameter["name"] == "X-Engram-Memory-Capability"
)
require(header["required"] is True, "memory capability must be required")
response_ref = operation["responses"]["200"]["content"]["application/json"]["schema"]
require(
    response_ref == {"$ref": "#/components/schemas/ModelProposalEnvelope"},
    "200 response schema changed",
)

schema = document["components"]["schemas"]["ModelProposalEnvelope"]


def canonical_signed_decimal(value: object, label: str) -> int:
    if not isinstance(value, str) or value == "":
        raise SchemaValidationError(f"{label} is not a decimal string")
    if value == "0":
        return 0
    digits = value[1:] if value.startswith("-") else value
    if not digits.isdigit() or digits.startswith("0"):
        raise SchemaValidationError(f"{label} is not canonical")
    return int(value)


def canonical_u64(value: object, label: str) -> int:
    parsed = canonical_signed_decimal(value, label)
    if parsed < 0 or parsed > UINT64_MAX:
        raise SchemaValidationError(f"{label} is outside uint64")
    return parsed


def validate_projection_invariants(value: dict) -> None:
    """Check cross-field rules that JSON Schema cannot express here."""
    boundary = value["truth_boundary"]
    disposition = value["durable_disposition"]
    claims = value["output"]["claims"]
    expected_materialization = (
        "QUARANTINED_NO_CLAIM"
        if disposition.startswith("QUARANTINED_")
        else ("PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED" if claims else "NO_CANDIDATE_CLAIMS")
    )
    if boundary["claim_materialization"] != expected_materialization:
        raise SchemaValidationError("truth boundary does not match disposition/output")

    for field in ("observed_at_ns", "recorded_at_ns"):
        timestamp = canonical_signed_decimal(value["run"][field], field)
        if not TIMESTAMP_MIN_NS <= timestamp <= TIMESTAMP_MAX_NS:
            raise SchemaValidationError(f"{field} is outside Protobuf Timestamp range")

    for field in (
        "prompt_tokens",
        "completion_tokens",
        "media_units",
        "latency_us",
        "cost_microusd",
    ):
        canonical_u64(value["usage"][field], f"usage.{field}")

    evidence = value["evidence"]
    for start_field, end_field in (
        ("start_time_ns", "end_time_ns"),
        ("frame_start", "frame_end"),
    ):
        start = evidence[start_field]
        end = evidence[end_field]
        if start is None:
            if end is not None:
                raise SchemaValidationError(f"{end_field} requires {start_field}")
            continue
        if end is None:
            continue
        if start_field == "start_time_ns":
            start_value = canonical_signed_decimal(start, start_field)
            end_value = canonical_signed_decimal(end, end_field)
        else:
            start_value = canonical_u64(start, start_field)
            end_value = canonical_u64(end, end_field)
        if end_value < start_value:
            raise SchemaValidationError(f"{end_field} must not precede {start_field}")


def validate_projection(value: dict) -> None:
    validate_schema(value, schema, document)
    validate_projection_invariants(value)


def reverse_frame_pair(value: dict) -> None:
    value["evidence"]["frame_start"] = "1"
    value["evidence"]["frame_end"] = "0"


validate_projection(representative_response())

run_schema = document["components"]["schemas"]["ModelProposalRun"]
require(
    run_schema["properties"]["content_blake3"] == {"$ref": "#/components/schemas/LowerBlake3"},
    "run Event integrity must use BLAKE3-256",
)
require(
    "content_sha256" not in run_schema["properties"],
    "run Event kept stale SHA-256 integrity field",
)
prompt_schema = document["components"]["schemas"]["ModelProposalPromptTrace"]
for field, expected in {
    "run_contract_version": "engram.model-proposal-run/v1",
    "output_contract_version": "engram.vlm-proposal-batch/v1",
    "event_schema_version": "draft-0001",
}.items():
    require(
        prompt_schema["properties"][field].get("const") == expected,
        f"prompt constant changed: {field}",
    )
model_schema = document["components"]["schemas"]["ModelProposalModelTrace"]
for field in ("model_sha256", "vision_projector_sha256", "content_sha256"):
    require(
        model_schema["properties"][field] == {"$ref": "#/components/schemas/LowerSha256"},
        f"model/artifact SHA-256 field changed: {field}",
    )
require(
    document["components"]["schemas"]["ModelProposalOutput"]["properties"]["sha256"]
    == {"$ref": "#/components/schemas/LowerSha256"},
    "output SHA-256 field changed",
)

for mutation in (
    lambda value: value["truth_boundary"].__setitem__("belief_status", "BELIEF"),
    lambda value: value["truth_boundary"].__setitem__(
        "direct_belief_materialization_allowed", True
    ),
    lambda value: value["truth_boundary"].__setitem__(
        "claim_materialization", "MATERIALIZED_AS_PROPOSED_CLAIM"
    ),
    lambda value: value["output"]["claims"][0].__setitem__("status", "ACCEPTED"),
    lambda value: value["output"]["claims"][0]["alternatives"].append(
        {
            "object_entity_id": "019c8f20-0000-7000-8000-000000000003",
            "confidence_ppm": 1,
        }
    ),
    lambda value: value["output"]["claims"][0]["evidence_region"].__setitem__("x_max_ppm", 999_999),
    lambda value: value["run"].__setitem__("content_sha256", "55" * 32),
    lambda value: value["prompt"].__setitem__(
        "run_contract_version", "engram.model-proposal-run/v2"
    ),
    lambda value: value["run"].__setitem__("observed_at_ns", "01"),
    lambda value: value["run"].__setitem__("recorded_at_ns", str(TIMESTAMP_MAX_NS + 1)),
    lambda value: value["usage"].__setitem__("prompt_tokens", "18446744073709551616"),
    lambda value: value["evidence"].__setitem__("end_time_ns", "1787321599999999999"),
    reverse_frame_pair,
    lambda value: value["evidence"].__setitem__("start_time_ns", None),
    lambda value: value.__setitem__("unknown", True),
):
    malformed = copy.deepcopy(representative_response())
    mutation(malformed)
    try:
        validate_projection(malformed)
    except SchemaValidationError:
        pass
    else:
        raise SystemExit("model proposal schema accepted a weakened or unknown contract")

empty_output = copy.deepcopy(representative_response())
empty_output["output"]["claims"] = []
empty_output["truth_boundary"]["claim_materialization"] = "NO_CANDIDATE_CLAIMS"
validate_projection(empty_output)

equal_endpoints = copy.deepcopy(representative_response())
equal_endpoints["evidence"]["end_time_ns"] = equal_endpoints["evidence"]["start_time_ns"]
equal_endpoints["evidence"]["frame_end"] = equal_endpoints["evidence"]["frame_start"]
validate_projection(equal_endpoints)

start_only = copy.deepcopy(representative_response())
start_only["evidence"]["end_time_ns"] = None
start_only["evidence"]["frame_end"] = None
validate_projection(start_only)

quarantined = copy.deepcopy(representative_response())
quarantined["durable_disposition"] = "QUARANTINED_CALIBRATION_DOMAIN"
quarantined["truth_boundary"]["claim_materialization"] = "QUARANTINED_NO_CLAIM"
validate_projection(quarantined)

print("M4-008 model proposal OpenAPI contract checks passed.")

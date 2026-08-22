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
            "claim_materialization": "MATERIALIZED_AS_PROPOSED_CLAIM",
            "direct_belief_materialization_allowed": False,
        },
        "durable_disposition": "PROPOSED",
        "run": {
            "event_id": MODEL_EVENT_ID,
            "source_actor_id": "019c8f20-0000-7000-8000-000000000032",
            "observed_at_ns": "1787321600123000000",
            "recorded_at_ns": "1787321601456000000",
            "trace_id": "44" * 16,
            "content_sha256": "55" * 32,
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
validate_schema(representative_response(), schema, document)

for mutation in (
    lambda value: value["truth_boundary"].__setitem__("belief_status", "BELIEF"),
    lambda value: value["truth_boundary"].__setitem__(
        "direct_belief_materialization_allowed", True
    ),
    lambda value: value["output"]["claims"][0].__setitem__("status", "ACCEPTED"),
    lambda value: value["output"]["claims"][0]["alternatives"].append(
        {
            "object_entity_id": "019c8f20-0000-7000-8000-000000000003",
            "confidence_ppm": 1,
        }
    ),
    lambda value: value.__setitem__("unknown", True),
):
    malformed = copy.deepcopy(representative_response())
    mutation(malformed)
    try:
        validate_schema(malformed, schema, document)
    except SchemaValidationError:
        pass
    else:
        raise SystemExit("model proposal schema accepted a weakened or unknown contract")

print("M4-008 model proposal OpenAPI contract checks passed.")

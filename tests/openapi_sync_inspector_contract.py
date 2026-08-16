#!/usr/bin/env python3
"""Conformance checks for the bounded synchronization Inspector HTTP contract."""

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


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(message)


document = parse_openapi(OPENAPI.read_text(encoding="utf-8"))
paths = document["paths"]
schemas = document["components"]["schemas"]
index_path = paths["/v1/sync"]["get"]
errors_path = paths["/v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors"]["get"]

require(index_path["operationId"] == "listSync", "sync index operation changed")
require(errors_path["operationId"] == "getSyncEventErrors", "event error operation changed")
for parameter in errors_path["parameters"]:
    if parameter["in"] == "path":
        require(
            parameter["schema"]["pattern"].startswith("^[0-9a-f]{8}"),
            f"{parameter['name']} must be canonical UUIDv7",
        )

header = next(
    item for item in errors_path["parameters"] if item["name"] == "X-Engram-Memory-Capability"
)
require(header["required"] is True, "memory capability must be required")
require("body" in index_path["description"], "sync index route must document body-free use")
for retained_domain in (
    "session",
    "Event-batch",
    "Event-result",
    "Evidence-ticket",
    "upload-observation",
    "durability-receipt",
):
    require(
        retained_domain in index_path["description"],
        f"sync index must name the bounded {retained_domain} domain",
    )
require(
    "16,384 rows" in index_path["description"]
    and "413 instead of a partial count" in index_path["description"],
    "sync index must document its exact fail-closed history boundary",
)
require(
    "16,384-row retained-history domain" in index_path["responses"]["413"]["description"],
    "sync index 413 response must name retained-history overflow",
)
require("query" in errors_path["description"], "event error route must document query-free use")
require("body" in errors_path["description"], "event error route must document body-free use")

response_schema = schemas["SyncEventErrorEnvelope"]
required = response_schema["required"]
expected = [
    "contract_version",
    "authority_evaluated",
    "access_profile",
    "receipt_authority",
    "observation_profile",
    "window_profile",
    "scope_interpretation",
    "newest_first",
    "robot_id",
    "robot_boot_id",
    "diagnosis",
    "included_error_count",
    "more_errors_available",
    "causes",
]
require(required == expected, "event error response fields changed")
require(response_schema["additionalProperties"] is False, "event error response must be strict")
for invariant in (
    "included_error_count",
    "more_errors_available",
    "unique (result_status, reason_code)",
    "occurrence counts sum exactly",
    "newest-first",
):
    require(
        invariant in response_schema["description"],
        f"event error schema must document {invariant} invariant",
    )
properties = response_schema["properties"]
require(
    properties["contract_version"]["const"] == "engram.inspector-sync-event-errors/draft-v1",
    "event error contract changed",
)
require(properties["authority_evaluated"]["const"] is False, "event error authority flag changed")
require(
    properties["observation_profile"]["const"] == "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY",
    "event error observation profile changed",
)
require(
    properties["window_profile"]["const"] == "LATEST_64_PERSISTED_ERROR_RESULTS",
    "event error window changed",
)
require(
    properties["scope_interpretation"]["const"] == "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
    "event error scope changed",
)
require(properties["newest_first"]["const"] is True, "event error ordering changed")
require(
    properties["diagnosis"]["enum"] == ["CAUSES_FOUND", "NO_REJECTED_OR_QUARANTINED_RESULTS"],
    "event error diagnosis changed",
)
require(
    properties["included_error_count"]["$ref"] == "#/components/schemas/SyncEventErrorWindowCount",
    "event error count must preserve the exact 0..64 window bound",
)
require(properties["causes"]["maxItems"] == 12, "event error causes must fit 12 groups")
require(
    "Unique status/reason groups" in properties["causes"]["description"],
    "event error causes must document aggregate semantics",
)
cause = schemas["SyncEventErrorCause"]
require(cause["additionalProperties"] is False, "event error causes must be strict")
require(
    "unique rejected/quarantined" in cause["description"],
    "event error causes must document uniqueness",
)
require(
    cause["required"]
    == [
        "result_status",
        "reason_code",
        "recent_occurrence_count",
        "latest_result_persisted_at",
    ],
    "event error cause fields changed",
)
require(
    cause["properties"]["recent_occurrence_count"]["$ref"]
    == "#/components/schemas/PositiveSyncEventErrorWindowCount",
    "recent occurrence count must preserve the exact positive window bound",
)
require(
    cause["properties"]["latest_result_persisted_at"]["$ref"]
    == "#/components/schemas/ExactInspectorTime",
    "latest persisted time must preserve exact timestamp",
)
exact_time = schemas["ExactInspectorTime"]
require(
    "-62135596800 through 253402300799" in exact_time["description"],
    "exact Inspector time must document its canonical year range",
)
require(
    exact_time["properties"]["seconds"]["maxLength"] == 12,
    "exact Inspector seconds must retain the bounded canonical width",
)
seconds_schema = exact_time["properties"]["seconds"]
for accepted_seconds in (
    "-62135596800",
    "-1",
    "0",
    "1",
    "253402300799",
):
    validate_schema(accepted_seconds, seconds_schema, document)
for rejected_seconds in (
    "-62135596801",
    "-0",
    "01700000000",
    "253402300800",
):
    try:
        validate_schema(rejected_seconds, seconds_schema, document)
    except SchemaValidationError:
        pass
    else:
        raise SystemExit(f"exact Inspector seconds accepted invalid value {rejected_seconds}")

timestamp_invariants = exact_time.get("x-engram-invariants")
require(isinstance(timestamp_invariants, list), "exact time invariants must be structured")


def require_invariant(invariants: list[dict], expected: dict, label: str) -> None:
    require(
        any(
            all(invariant.get(key) == value for key, value in expected.items())
            for invariant in invariants
        ),
        label,
    )


require_invariant(
    timestamp_invariants,
    {
        "id": "canonical-rfc3339",
        "kind": "cross-field-equality",
        "fields": ["seconds", "nanos", "rfc3339"],
    },
    "exact time must declare seconds/nanos/RFC3339 equality",
)
error_invariants = response_schema.get("x-engram-invariants")
require(isinstance(error_invariants, list), "event error invariants must be structured")
for expected_invariant in (
    {
        "id": "count-sum",
        "kind": "aggregate",
        "fields": ["included_error_count", "causes[*].recent_occurrence_count"],
    },
    {
        "id": "more-errors-window",
        "kind": "implication",
        "fields": ["more_errors_available", "included_error_count"],
    },
    {
        "id": "cause-order",
        "kind": "ordering",
        "fields": ["causes[*].latest_result_persisted_at"],
    },
):
    require_invariant(
        error_invariants,
        expected_invariant,
        f"missing event error invariant {expected_invariant['id']}",
    )
for status in ("400", "403", "404", "413", "500", "503"):
    problem = errors_path["responses"][status]["content"]["application/json"]["schema"]
    require(
        problem["$ref"] == "#/components/schemas/InspectorProblemEnvelope",
        f"HTTP {status} must use InspectorProblemEnvelope",
    )
index_limit_problem = index_path["responses"]["413"]["content"]["application/json"]["schema"]
require(
    index_limit_problem["$ref"] == "#/components/schemas/InspectorProblemEnvelope",
    "sync index history overflow must use InspectorProblemEnvelope",
)


def exact_time(seconds: str) -> dict:
    return {
        "seconds": seconds,
        "nanos": 0,
        "rfc3339": "2023-11-14T22:13:20.000000000Z",
    }


robot_id = "01989abc-0000-7000-8000-000000000005"
boot_id = "01989abc-0000-7000-8000-000000000006"
sync_index = {
    "contract_version": "engram.inspector-sync-index/draft-v1",
    "authority_evaluated": False,
    "access_profile": "engram.local-memory-inspector-capability/v1",
    "observation_profile": "PERSISTED_HUB_FACTS_ONLY",
    "receipt_authority": "LOCAL_DEVELOPMENT_ONLY",
    "connectivity_status_available": False,
    "edge_runtime_status_available": False,
    "controls_available": False,
    "robots": [
        {
            "robot_id": robot_id,
            "connectivity_status": "UNKNOWN",
            "edge_event_backlog_status": "NOT_REPORTED",
            "edge_evidence_backlog_status": "NOT_REPORTED",
            "edge_disk_status": "NOT_REPORTED",
            "degraded_mode_status": "NOT_REPORTED",
            "policy_version_status": "NOT_REPORTED",
            "model_version_status": "NOT_REPORTED",
            "artifact_update_hint_status": "NOT_REPORTED",
            "controls_available": False,
            "active_manifest": None,
            "boots": [
                {
                    "robot_boot_id": boot_id,
                    "active_session_id": "01989abc-0000-7000-8000-000000000007",
                    "active_session_epoch": "1",
                    "session_count": "1",
                    "selected_protocol_version": "engram.sync/draft-v1",
                    "active_session_opened_at": exact_time("1700000000"),
                    "head_updated_at": exact_time("1700000000"),
                    "cursor_receipt_id": "01989abc-0000-7000-8000-000000000008",
                    "resolved_through_source_sequence": None,
                    "durable_watermark": None,
                    "durable_beyond_contiguous_prefix": False,
                    "event_batch_operation_count": "1",
                    "event_results": {
                        "accepted": "0",
                        "duplicate": "0",
                        "rejected": "2",
                        "quarantined": "1",
                    },
                    "event_result_reason_detail_status": "NOT_INCLUDED",
                    "latest_result_persisted_at": exact_time("1700000000"),
                    "evidence": {
                        "ticket_count": "0",
                        "upload_observation_count": "0",
                        "durability_receipt_count": "0",
                        "tickets_without_upload_observation_count": "0",
                        "uploads_without_durability_receipt_count": "0",
                        "latest_ticket_issued_at": None,
                        "latest_upload_verified_at": None,
                        "latest_durability_persisted_at": None,
                    },
                }
            ],
        }
    ],
}
sync_errors = {
    "contract_version": "engram.inspector-sync-event-errors/draft-v1",
    "authority_evaluated": False,
    "access_profile": "engram.local-memory-inspector-capability/v1",
    "receipt_authority": "LOCAL_DEVELOPMENT_ONLY",
    "observation_profile": "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY",
    "window_profile": "LATEST_64_PERSISTED_ERROR_RESULTS",
    "scope_interpretation": "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
    "newest_first": True,
    "robot_id": robot_id,
    "robot_boot_id": boot_id,
    "diagnosis": "CAUSES_FOUND",
    "included_error_count": "3",
    "more_errors_available": False,
    "causes": [
        {
            "result_status": "REJECTED",
            "reason_code": "SCOPE_MISMATCH",
            "recent_occurrence_count": "3",
            "latest_result_persisted_at": exact_time("1700000000"),
        }
    ],
}
validate_schema(sync_index, schemas["SyncIndexEnvelope"], document)
validate_schema(sync_errors, schemas["SyncEventErrorEnvelope"], document)

unknown = copy.deepcopy(sync_errors)
unknown["causes"][0]["private_message"] = "must stay hidden"
try:
    validate_schema(unknown, schemas["SyncEventErrorEnvelope"], document)
except SchemaValidationError:
    pass
else:
    raise SystemExit("event error schema accepted an undocumented private field")

print("Sync Inspector OpenAPI contract checks passed.")

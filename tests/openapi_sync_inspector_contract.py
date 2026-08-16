#!/usr/bin/env python3
"""Conformance checks for the bounded synchronization Inspector HTTP contract."""

from __future__ import annotations

import copy
from datetime import datetime, timezone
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
v1_index_path = paths["/v1/sync"]["get"]
v2_index_path = paths["/v2/sync"]["get"]
errors_path = paths["/v1/sync/{robot_id}/boots/{robot_boot_id}/event-errors"]["get"]

require(v1_index_path["operationId"] == "listSync", "sync v1 index operation changed")
require(v2_index_path["operationId"] == "listSyncV2", "sync v2 index operation changed")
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
for index_path, label in ((v1_index_path, "v1"), (v2_index_path, "v2")):
    require("body" in index_path["description"], f"sync {label} route must document body-free use")
    require(
        "query" in index_path["description"], f"sync {label} route must document query-free use"
    )
    require(
        "16,384 rows" in index_path["description"]
        and "413 instead of a partial count" in index_path["description"],
        f"sync {label} index must document its exact fail-closed history boundary",
    )
    require(
        "16,384-row retained-history domain" in index_path["responses"]["413"]["description"],
        f"sync {label} 413 response must name retained-history overflow",
    )

for retained_domain in (
    "session",
    "Event-batch",
    "Event-result",
    "Evidence-ticket",
    "upload-observation",
    "durability-receipt",
):
    require(
        retained_domain in v1_index_path["description"]
        and retained_domain in v2_index_path["description"],
        f"sync indexes must name the bounded {retained_domain} domain",
    )
require(
    "persisted Hub facts only" in v1_index_path["description"]
    and "runtime-observation" not in v1_index_path["description"],
    "sync v1 must remain the persisted-Hub-facts-only contract",
)
require(
    "runtime-observation" in v2_index_path["description"]
    and "persisted Hub runtime projection" in v2_index_path["description"],
    "sync v2 must document persisted runtime observations",
)
require("query" in errors_path["description"], "event error route must document query-free use")
require("body" in errors_path["description"], "event error route must document body-free use")
for status in ("400", "403", "413", "500", "503"):
    require(
        v1_index_path["responses"][status]["content"]["application/json"]["schema"]
        == v2_index_path["responses"][status]["content"]["application/json"]["schema"],
        f"sync v1/v2 {status} response schemas must remain compatible",
    )
require(
    v1_index_path["responses"]["200"]["headers"] == v2_index_path["responses"]["200"]["headers"],
    "sync v1/v2 cache and capability-vary headers must remain compatible",
)
require(
    v1_index_path["parameters"] == v2_index_path["parameters"],
    "sync v1/v2 capability parameters must remain compatible",
)
require(
    v1_index_path["responses"]["200"]["content"]["application/json"]["schema"]["$ref"]
    == "#/components/schemas/SyncIndexEnvelope",
    "sync v1 must retain its draft-v1 response type",
)
require(
    v2_index_path["responses"]["200"]["content"]["application/json"]["schema"]["$ref"]
    == "#/components/schemas/SyncIndexV2Envelope",
    "sync v2 must expose its explicit runtime response type",
)
require(
    schemas["SyncIndexEnvelope"]["properties"]["contract_version"]["const"]
    == "engram.inspector-sync-index/draft-v1"
    and schemas["SyncIndexEnvelope"]["properties"]["observation_profile"]["const"]
    == "PERSISTED_HUB_FACTS_ONLY",
    "sync v1 envelope constants changed",
)
require(
    "runtime_observation" not in schemas["SyncIndexRobot"]["properties"],
    "sync v1 robot must not expose runtime observations",
)
require(
    schemas["SyncIndexV2Envelope"]["properties"]["contract_version"]["const"]
    == "engram.inspector-sync-index/draft-v2"
    and "runtime_observation" in schemas["SyncIndexV2Robot"]["properties"],
    "sync v2 runtime response type changed",
)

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

workload_transport = schemas["SyncRuntimeTransport"]["oneOf"][1]
require(
    workload_transport["properties"]["profile"]["const"] == "WORKLOAD_MTLS",
    "workload transport profile changed",
)
require(
    workload_transport["properties"]["authentication"]["const"]
    == "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
    "workload transport authentication must name Hub-recorded provenance",
)


def exact_time(seconds: str) -> dict:
    instant = datetime.fromtimestamp(int(seconds), tz=timezone.utc)
    return {
        "seconds": seconds,
        "nanos": 0,
        "rfc3339": instant.strftime("%Y-%m-%dT%H:%M:%S") + ".000000000Z",
    }


robot_id = "01989abc-0000-7000-8000-000000000005"
boot_id = "01989abc-0000-7000-8000-000000000006"
sync_index = {
    "contract_version": "engram.inspector-sync-index/draft-v2",
    "authority_evaluated": False,
    "access_profile": "engram.local-memory-inspector-capability/v1",
    "observation_profile": "PERSISTED_HUB_RUNTIME_OBSERVATIONS",
    "receipt_authority": "LOCAL_DEVELOPMENT_ONLY",
    "connectivity_status_available": True,
    "edge_runtime_status_available": True,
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
            "runtime_observation": None,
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
sync_index_v1 = copy.deepcopy(sync_index)
sync_index_v1.update(
    {
        "contract_version": "engram.inspector-sync-index/draft-v1",
        "observation_profile": "PERSISTED_HUB_FACTS_ONLY",
        "connectivity_status_available": False,
        "edge_runtime_status_available": False,
    }
)
for robot in sync_index_v1["robots"]:
    robot["connectivity_status"] = "UNKNOWN"
    for field in (
        "edge_event_backlog_status",
        "edge_evidence_backlog_status",
        "edge_disk_status",
        "degraded_mode_status",
        "policy_version_status",
        "model_version_status",
        "artifact_update_hint_status",
    ):
        robot[field] = "NOT_REPORTED"
    robot.pop("runtime_observation")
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
validate_schema(sync_index_v1, schemas["SyncIndexEnvelope"], document)
validate_schema(sync_index, schemas["SyncIndexV2Envelope"], document)
validate_schema(sync_errors, schemas["SyncEventErrorEnvelope"], document)


def runtime_heartbeat_index() -> dict:
    value = copy.deepcopy(sync_index)
    robot = value["robots"][0]
    session_id = "01989abc-0000-7000-8000-000000000007"
    boot_id = robot["boots"][0]["robot_boot_id"]
    observed = exact_time("1700000010")
    recorded = exact_time("1700000000")
    observation_id = "01989abc-0000-7000-8000-000000000010"
    heartbeat = {
        "observation_id": observation_id,
        "producer_revision": "9",
        "observed_at": observed,
        "recorded_at": recorded,
        "robot_boot_id": boot_id,
        "session_id": session_id,
        "session_epoch": "1",
        "transport": {
            "profile": "WORKLOAD_MTLS",
            "authentication": "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
        },
        "provenance": "EDGE_HEARTBEAT_RUNTIME_SNAPSHOT",
        "event_queue": {"item_count": "0", "byte_count": "0", "status": "REPORTED"},
        "evidence_queue": {"item_count": "2", "byte_count": "4096", "status": "REPORTED"},
        "disk": {"free_bytes": "0", "status": "REPORTED"},
        "degraded": {
            "mode": "VERIFY_ONLY",
            "generation": "4",
            "reasons": [
                {
                    "code": "POLICY_STALE",
                    "minimum_mode": "NORMAL",
                    "guidance": "refresh policy",
                    "recovery_condition": "policy is current",
                },
                {
                    "code": "AUTHORITY_MISSING",
                    "minimum_mode": "VERIFY_ONLY",
                    "guidance": "do not dispatch",
                    "recovery_condition": "authority is present",
                },
            ],
            "envelope": {
                "durable_capture": "NO_ADDITIONAL_RESTRICTION",
                "memory_reads": "REFUSE_MEMORY_DEPENDENT",
                "verification": "REQUIRED",
                "protected_actions": "ABSTAIN_OR_DENY",
            },
        },
        "artifacts": [
            {
                "artifact_name": "controller",
                "version": "1.2.3",
                "content_hash": "0" * 64,
                "status": "DECLARED_ASSERTION",
                "source": "DECLARED_ASSERTION",
            }
        ],
    }
    robot.update(
        {
            "connectivity_status": "ONLINE",
            "edge_event_backlog_status": "REPORTED",
            "edge_evidence_backlog_status": "REPORTED",
            "edge_disk_status": "REPORTED",
            "degraded_mode_status": "VERIFY_ONLY",
            "runtime_observation": {
                "lifecycle": {
                    "observation_id": observation_id,
                    "producer_revision": "9",
                    "kind": "HEARTBEAT",
                    "observed_at": observed,
                    "recorded_at": recorded,
                    "robot_boot_id": boot_id,
                    "session_id": session_id,
                    "session_epoch": "1",
                    "transport": {
                        "profile": "WORKLOAD_MTLS",
                        "authentication": "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
                    },
                    "provenance": "PERSISTED_CANONICAL_HEARTBEAT",
                },
                "heartbeat": heartbeat,
            },
        }
    )
    return value


heartbeat_index = runtime_heartbeat_index()
validate_schema(heartbeat_index, schemas["SyncIndexV2Envelope"], document)
for field in ("active_session_epoch", "session_count"):
    invalid_positive = copy.deepcopy(heartbeat_index)
    invalid_positive["robots"][0]["boots"][0][field] = "0"
    try:
        validate_schema(invalid_positive, schemas["SyncIndexV2Envelope"], document)
    except SchemaValidationError:
        pass
    else:
        raise SystemExit(f"sync index schema accepted zero {field}")
for observation_part in ("lifecycle", "heartbeat"):
    for field in ("producer_revision", "session_epoch"):
        invalid_positive = copy.deepcopy(heartbeat_index)
        invalid_positive["robots"][0]["runtime_observation"][observation_part][field] = "0"
        try:
            validate_schema(invalid_positive, schemas["SyncIndexV2Envelope"], document)
        except SchemaValidationError:
            pass
        else:
            raise SystemExit(f"runtime {observation_part} schema accepted zero {field}")
for accepted_text in (" ", "~"):
    accepted = copy.deepcopy(heartbeat_index)
    accepted["robots"][0]["runtime_observation"]["heartbeat"]["degraded"]["reasons"][0][
        "guidance"
    ] = accepted_text
    validate_schema(accepted, schemas["SyncIndexV2Envelope"], document)
for rejected_text in ("\t", "\x1f", "\x7f", "é", "", "a" * 1025):
    invalid_text = copy.deepcopy(heartbeat_index)
    invalid_text["robots"][0]["runtime_observation"]["heartbeat"]["degraded"]["reasons"][0][
        "guidance"
    ] = rejected_text
    try:
        validate_schema(invalid_text, schemas["SyncIndexV2Envelope"], document)
    except SchemaValidationError:
        pass
    else:
        raise SystemExit(
            f"runtime text schema accepted a non-printable, empty, or oversized value: {rejected_text!r}"
        )
goodbye_index = copy.deepcopy(heartbeat_index)
goodbye_robot = goodbye_index["robots"][0]
goodbye_robot["connectivity_status"] = "OFFLINE"
goodbye_robot["runtime_observation"]["lifecycle"].update(
    {
        "observation_id": "01989abc-0000-7000-8000-000000000011",
        "producer_revision": "10",
        "kind": "GOODBYE",
        "observed_at": exact_time("1700000020"),
        "recorded_at": exact_time("1700000005"),
        "provenance": "PERSISTED_CANONICAL_GOODBYE",
    }
)
goodbye_robot["edge_event_backlog_status"] = "REPORTED"
goodbye_robot["edge_evidence_backlog_status"] = "REPORTED"
goodbye_robot["edge_disk_status"] = "REPORTED"
goodbye_robot["degraded_mode_status"] = "VERIFY_ONLY"
validate_schema(goodbye_index, schemas["SyncIndexV2Envelope"], document)

invalid_runtime = copy.deepcopy(heartbeat_index)
invalid_runtime["robots"][0]["runtime_observation"]["heartbeat"] = None
try:
    validate_schema(invalid_runtime, schemas["SyncIndexV2Envelope"], document)
except SchemaValidationError:
    pass
else:
    raise SystemExit("ONLINE heartbeat schema accepted a null heartbeat")

invalid_queue = copy.deepcopy(heartbeat_index)
invalid_queue["robots"][0]["runtime_observation"]["heartbeat"]["event_queue"] = {
    "item_count": None,
    "byte_count": None,
    "status": "REPORTED",
}
try:
    validate_schema(invalid_queue, schemas["SyncIndexV2Envelope"], document)
except SchemaValidationError:
    pass
else:
    raise SystemExit("reported queue schema accepted unavailable counts")

invalid_transport = copy.deepcopy(heartbeat_index)
invalid_transport["robots"][0]["runtime_observation"]["heartbeat"]["transport"][
    "authentication"
] = "LOCAL_DEVELOPMENT_ONLY"
try:
    validate_schema(invalid_transport, schemas["SyncIndexV2Envelope"], document)
except SchemaValidationError:
    pass
else:
    raise SystemExit("transport schema accepted a mismatched authentication profile")

legacy_transport = copy.deepcopy(heartbeat_index)
legacy_transport["robots"][0]["runtime_observation"]["heartbeat"]["transport"]["authentication"] = (
    "WORKLOAD_MTLS_AUTHENTICATED"
)
try:
    validate_schema(legacy_transport, schemas["SyncIndexV2Envelope"], document)
except SchemaValidationError:
    pass
else:
    raise SystemExit("transport schema accepted the legacy workload authentication label")

unknown = copy.deepcopy(sync_errors)
unknown["causes"][0]["private_message"] = "must stay hidden"
try:
    validate_schema(unknown, schemas["SyncEventErrorEnvelope"], document)
except SchemaValidationError:
    pass
else:
    raise SystemExit("event error schema accepted an undocumented private field")

print("Sync Inspector OpenAPI contract checks passed.")

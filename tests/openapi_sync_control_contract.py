#!/usr/bin/env python3
"""Conformance checks for the admission-only Pause Evidence HTTP contract."""

from __future__ import annotations

import copy
import re
import sys
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OPENAPI = ROOT / "api" / "openapi.yaml"
sys.path.insert(0, str(Path(__file__).resolve().parent))

from robot_manifest_schema_contract import (  # noqa: E402
    SchemaValidationError,
    parse_openapi,
    validate_schema,
)


PATH = "/v1/sync/{robot_id}/boots/{robot_boot_id}:pause-evidence"
UUIDV7_PATTERN = r"^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$"
STATUS_ENUM = [
    "PENDING_EDGE_CONTACT",
    "DISPATCHED",
    "APPLIED",
    "REJECTED",
    "SUPERSEDED",
    "EXPIRED",
    "UNSUPPORTED",
]


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(message)


def expect_rejected(value: object, schema: object, document: dict, label: str) -> None:
    try:
        validate_schema(value, schema, document)
    except SchemaValidationError:
        return
    raise SystemExit(f"{label} was accepted by the OpenAPI schema")


def validate_pause_request(value: object, schema: object, document: dict) -> None:
    """Apply the numeric bounds not covered by the shared lightweight validator."""
    validate_schema(value, schema, document)
    if isinstance(value, dict):
        lifetime = value.get("lifetime_milliseconds")
        if (
            not isinstance(lifetime, int)
            or isinstance(lifetime, bool)
            or not 1 <= lifetime <= 600000
        ):
            raise SchemaValidationError("lifetime_milliseconds violates numeric bounds")


require(OPENAPI.is_file(), "api/openapi.yaml is missing")
source = OPENAPI.read_text(encoding="utf-8")

# The textual assertions remain runnable without a third-party YAML package.
for literal in (
    f"{PATH}:",
    "X-Engram-Sync-Control-Capability",
    "Idempotency-Key",
    "server derives",
    "authorized audit+request",
    "does not mean delivery or application",
    "Retry is unavailable",
    "engram.sync-control/draft-v1",
):
    require(literal in source, f"OpenAPI contract omitted {literal!r}")
require(
    "query parameters are forbidden" in source.lower(),
    "OpenAPI contract omitted query prohibition",
)

document = parse_openapi(source)
operation = document["paths"][PATH]["post"]
require(
    set(operation["responses"]) == {"202", "400", "403", "404", "409", "413", "500", "503"},
    "Pause Evidence must expose only the specified success and error statuses",
)

parameters = {(item["in"], item["name"]): item for item in operation["parameters"]}
for location, name in (
    ("path", "robot_id"),
    ("path", "robot_boot_id"),
    ("header", "X-Engram-Sync-Control-Capability"),
    ("header", "Idempotency-Key"),
):
    require((location, name) in parameters, f"missing required {location} parameter {name}")
    require(parameters[(location, name)]["required"] is True, f"{name} must be required")

for name in ("robot_id", "robot_boot_id"):
    schema = parameters[("path", name)]["schema"]
    require(schema["type"] == "string", f"{name} must be a string UUIDv7")
    require(schema["pattern"] == UUIDV7_PATTERN, f"{name} must use the canonical UUIDv7 pattern")

capability = parameters[("header", "X-Engram-Sync-Control-Capability")]["schema"]
require(capability["type"] == "string", "control capability must be opaque text")
require(capability["minLength"] >= 32, "control capability must have a high-entropy minimum")
require(capability["maxLength"] == 256, "control capability maximum changed")

idempotency = parameters[("header", "Idempotency-Key")]["schema"]
require(idempotency["format"] == "uuid", "Idempotency-Key must be a UUID")
require(idempotency["pattern"] == UUIDV7_PATTERN, "Idempotency-Key must be UUIDv7")

request_body = operation["requestBody"]
require(request_body["required"] is True, "Pause Evidence body must be required")
request_schema = request_body["content"]["application/json"]["schema"]
require(
    request_schema["$ref"] == "#/components/schemas/SyncPauseEvidenceRequest",
    "Pause Evidence must use the closed request schema",
)

response = operation["responses"]["202"]
headers = response["headers"]
require(headers["Cache-Control"]["schema"]["const"] == "no-store", "202 must be no-store")
require(
    headers["Vary"]["schema"]["const"] == "X-Engram-Sync-Control-Capability",
    "202 must vary by the separate control capability",
)
for status, error_response in operation["responses"].items():
    require("Cache-Control" in error_response["headers"], f"HTTP {status} must be no-store")
    require("Vary" in error_response["headers"], f"HTTP {status} must vary by capability")
    require(
        error_response["headers"]["Cache-Control"]["schema"]["const"] == "no-store",
        f"HTTP {status} cache policy changed",
    )
    require(
        error_response["headers"]["Vary"]["schema"]["const"] == "X-Engram-Sync-Control-Capability",
        f"HTTP {status} capability vary changed",
    )
response_schema = response["content"]["application/json"]["schema"]
require(
    response_schema["$ref"] == "#/components/schemas/SyncPauseEvidenceResponse",
    "202 must use the closed response schema",
)

schemas = document["components"]["schemas"]
request = schemas["SyncPauseEvidenceRequest"]
require(request["required"] == ["reason", "lifetime_milliseconds"], "request fields drifted")
require(request["additionalProperties"] is False, "request must be closed")
require(
    request["properties"]["lifetime_milliseconds"]["type"] == "integer",
    "lifetime must be JSON integer",
)
require(request["properties"]["lifetime_milliseconds"]["minimum"] == 1, "lifetime minimum drifted")
require(
    request["properties"]["lifetime_milliseconds"]["maximum"] == 600000,
    "lifetime maximum drifted",
)

response_contract = schemas["SyncPauseEvidenceResponse"]
expected_fields = [
    "contract_version",
    "authority_evaluated",
    "access_profile",
    "receipt_authority",
    "control_request_id",
    "audit_event_id",
    "outcome_id",
    "status",
    "requested_at",
    "expires_at",
    "replayed",
]
require(response_contract["required"] == expected_fields, "202 response fields or order changed")
require(response_contract["additionalProperties"] is False, "202 response must be closed")
require(
    response_contract["properties"]["authority_evaluated"]["const"] is False,
    "admission response must not claim authority evaluation",
)
require(
    response_contract["properties"]["access_profile"]["const"]
    == "engram.local-sync-control-capability/v1",
    "access profile drifted",
)
require(
    response_contract["properties"]["receipt_authority"]["const"] == "LOCAL_DEVELOPMENT_ONLY",
    "receipt authority drifted",
)
require(
    schemas["SyncControlStatus"]["enum"] == STATUS_ENUM,
    "Pause Evidence status enum drifted",
)

robot_id = "01989abc-0000-7000-8000-000000000005"
request_value = {"reason": "maintenance window", "lifetime_milliseconds": 600000}
response_value = {
    "contract_version": "engram.sync-control/draft-v1",
    "authority_evaluated": False,
    "access_profile": "engram.local-sync-control-capability/v1",
    "receipt_authority": "LOCAL_DEVELOPMENT_ONLY",
    "control_request_id": robot_id,
    "audit_event_id": "01989abc-0000-7000-8000-000000000006",
    "outcome_id": None,
    "status": "PENDING_EDGE_CONTACT",
    "requested_at": "2026-08-17T12:34:56.123Z",
    "expires_at": "2026-08-17T12:44:56.123Z",
    "replayed": False,
}
validate_pause_request(request_value, request, document)
validate_schema(response_value, response_contract, document)
terminal_response = copy.deepcopy(response_value)
terminal_response["outcome_id"] = "01989abc-0000-7000-8000-000000000007"
terminal_response["status"] = "SUPERSEDED"
validate_schema(terminal_response, response_contract, document)

for invalid_request in (
    {**request_value, "lifetime_milliseconds": 0},
    {**request_value, "lifetime_milliseconds": 600001},
    {**request_value, "lifetime_milliseconds": 1.5},
    {**request_value, "reason": "contains\nnewline"},
    {**request_value, "unexpected": True},
):
    try:
        validate_pause_request(invalid_request, request, document)
    except SchemaValidationError:
        continue
    raise SystemExit("invalid Pause Evidence request was accepted by the OpenAPI schema")

invalid_response = copy.deepcopy(response_value)
invalid_response["status"] = "CONFLICT"
expect_rejected(invalid_response, response_contract, document, "diagnostic CONFLICT status")
invalid_response = copy.deepcopy(response_value)
del invalid_response["outcome_id"]
expect_rejected(
    invalid_response,
    response_contract,
    document,
    "response without nullable outcome_id",
)
invalid_response = copy.deepcopy(response_value)
invalid_response["authority_evaluated"] = True
expect_rejected(
    invalid_response,
    response_contract,
    document,
    "response claiming authority evaluation",
)

for timestamp in (response_value["requested_at"], response_value["expires_at"]):
    require(timestamp.endswith("Z"), "timestamps must be RFC3339 UTC")
    datetime.fromisoformat(timestamp.replace("Z", "+00:00"))
require(
    re.fullmatch(UUIDV7_PATTERN, response_value["control_request_id"]) is not None,
    "representative control_request_id is not UUIDv7",
)
print("Pause Evidence OpenAPI contract checks passed.")

#!/usr/bin/env python3
"""Conformance checks for the local AppendEvents HTTP candidate contract."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OPENAPI = ROOT / "api" / "openapi.yaml"

parser = argparse.ArgumentParser()
parser.add_argument(
    "--runtime",
    action="store_true",
    help="validate representative live Axum responses against the parsed contract",
)
args = parser.parse_args()

EXPECTED_STATUSES = [
    "EVENT_APPEND_STATUS_ACCEPTED",
    "EVENT_APPEND_STATUS_DUPLICATE",
    "EVENT_APPEND_STATUS_REJECTED",
    "EVENT_APPEND_STATUS_QUARANTINED",
    "EVENT_APPEND_STATUS_RETRYABLE_ERROR",
]
EXPECTED_REASONS = [
    "EVENT_APPEND_REASON_CODE_UNSPECIFIED",
    "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE",
    "EVENT_APPEND_REASON_CODE_UNKNOWN_SCHEMA",
    "EVENT_APPEND_REASON_CODE_INTEGRITY_OR_SOURCE_REJECTED",
    "EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH",
    "EVENT_APPEND_REASON_CODE_STALE_POLICY_MATCH",
    "EVENT_APPEND_REASON_CODE_IDENTITY_CONFLICT",
    "EVENT_APPEND_REASON_CODE_BATCH_HASH_MISMATCH",
    "EVENT_APPEND_REASON_CODE_UNSUPPORTED_COMPRESSION",
    "EVENT_APPEND_REASON_CODE_IDEMPOTENCY_CONFLICT",
    "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE",
]
UINT64_DECIMAL_PATTERN = (
    r"^(?:0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}"
    r"|184[0-3][0-9]{16}|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}"
    r"|184467[0-3][0-9]{13}|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}"
    r"|1844674407[0-2][0-9]{9}|18446744073[0-6][0-9]{8}"
    r"|1844674407370[0-8][0-9]{6}|18446744073709[0-4][0-9]{5}"
    r"|184467440737095[0-4][0-9]{4}|18446744073709550[0-9]{3}"
    r"|18446744073709551[0-5][0-9]{2}|1844674407370955160[0-9]"
    r"|1844674407370955161[0-4]|18446744073709551615)$"
)


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(message)


require(OPENAPI.is_file(), "api/openapi.yaml is missing")
source = OPENAPI.read_text(encoding="utf-8")

# These bounded assertions keep the check dependency-free and still run when
# PyYAML is unavailable.
for literal in (
    "/v1/events:append:",
    "Idempotency-Key",
    "sha256:<batchHash>",
    "trusted server Scope",
    "robotBootId",
    "eventWires",
    "COMPRESSION_NONE",
    "batchHash",
    "highestDurableSourceSequence",
    "updateHints",
    "serverTime",
    "contentEncoding: base64",
    "maxLength: 1398104",
    "application/problem+json",
    "engram.append-events.batch-hash/draft-v1",
):
    require(literal in source, f"OpenAPI contract omitted {literal!r}")

for value in EXPECTED_STATUSES + EXPECTED_REASONS:
    require(value in source, f"OpenAPI contract omitted enum value {value}")

try:
    import yaml  # type: ignore[import-not-found]
except ImportError:
    require(not args.runtime, "PyYAML is required for runtime OpenAPI conformance")
    print("AppendEvents OpenAPI bounded contract checks passed (PyYAML unavailable).")
    raise SystemExit(0)

document = yaml.safe_load(source)
post = document["paths"]["/v1/events:append"]["post"]
header = next(item for item in post["parameters"] if item["name"] == "Idempotency-Key")
require(
    header["in"] == "header" and header["required"] is True,
    "Idempotency-Key must be required",
)
require(
    header["schema"]["pattern"] == "^sha256:[A-Za-z0-9+/]{43}=$",
    "idempotency key must bind a SHA-256 batchHash",
)

schemas = document["components"]["schemas"]
request = schemas["AppendEventsRequest"]
require(
    request["required"] == ["context", "robotBootId", "eventWires", "compression", "batchHash"],
    "AppendEvents request fields or order changed",
)
require(
    request["properties"]["compression"]["const"] == "COMPRESSION_NONE",
    "only COMPRESSION_NONE is supported",
)
require(request["properties"]["eventWires"]["x-ordered"] is True, "eventWires must be ordered")
require(
    request["properties"]["eventWires"]["maxItems"] == 64,
    "eventWires must retain the 64-event public limit",
)
require(
    request["properties"]["robotBootId"]["$ref"] == "#/components/schemas/Base64Bytes",
    "robotBootId must be base64 bytes",
)
require(
    request["properties"]["eventWires"]["items"]["allOf"][0]["$ref"]
    == "#/components/schemas/Base64Bytes",
    "each eventWire must retain the base64 byte schema",
)
require(
    request["properties"]["eventWires"]["items"]["maxLength"] == 1_398_104,
    "each encoded eventWire must retain the 1 MiB decoded limit",
)
require(
    schemas["RequestContextAssertion"]["required"]
    == ["principalId", "tenantId", "siteId", "robotId", "purpose"],
    "trusted Scope comparison assertions changed",
)
require(schemas["Base64Bytes"]["contentEncoding"] == "base64", "opaque bytes must use base64")

batch_hash = schemas["Sha256Base64"]
require(
    batch_hash["minLength"] == batch_hash["maxLength"] == 44,
    "batchHash must encode exactly 32 bytes",
)

response = schemas["AppendEventsResponse"]
require(
    response["required"] == ["results", "updateHints", "serverTime"],
    "append response fields changed",
)
require(
    "highestDurableSourceSequence" not in response["required"],
    "highest durable sequence must remain optional",
)
require(
    response["properties"]["results"]["x-ordered"] is True, "results must preserve request order"
)
result = schemas["EventAppendResult"]
require(schemas["EventAppendStatus"]["enum"] == EXPECTED_STATUSES, "append status enum drifted")
require(schemas["EventAppendReasonCode"]["enum"] == EXPECTED_REASONS, "append reason enum drifted")
require(
    result["properties"]["status"]["$ref"] == "#/components/schemas/EventAppendStatus",
    "result status must use the exact append status schema",
)
require(
    result["properties"]["reasonCode"]["$ref"] == "#/components/schemas/EventAppendReasonCode",
    "result reasonCode must use the stable append reason schema",
)
require(
    result["properties"]["admissionScope"]["const"]
    == "EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY",
    "local candidate admission Scope drifted",
)
highest = response["properties"]["highestDurableSourceSequence"]
require(
    highest["type"] == "string" and highest["pattern"] == UINT64_DECIMAL_PATTERN,
    "highest sequence must be a uint64 decimal string",
)
for accepted in ("0", "1", "18446744073709551615"):
    require(
        re.fullmatch(UINT64_DECIMAL_PATTERN, accepted) is not None,
        f"uint64 pattern rejected {accepted}",
    )
for rejected in ("00", "-1", "18446744073709551616"):
    require(
        re.fullmatch(UINT64_DECIMAL_PATTERN, rejected) is None,
        f"uint64 pattern accepted {rejected}",
    )
require(
    response["properties"]["serverTime"]["format"] == "date-time", "serverTime must be RFC 3339"
)
require(
    "reasonCode" in schemas["AppendEventsProblem"]["required"],
    "request failures need a stable reasonCode",
)
for status in ("400", "403", "409", "413", "503"):
    problem = post["responses"][status]["content"]["application/problem+json"]["schema"]
    require(
        problem["$ref"] == "#/components/schemas/AppendEventsProblem",
        f"HTTP {status} must return a stable append problem",
    )


def require_object_shape(value: object, schema: dict, name: str) -> dict:
    require(isinstance(value, dict), f"{name} must be an object")
    required = set(schema.get("required", []))
    properties = set(schema.get("properties", {}))
    keys = set(value)
    require(required <= keys, f"{name} omitted required fields: {sorted(required - keys)}")
    if schema.get("additionalProperties") is False:
        require(
            keys <= properties, f"{name} returned undocumented fields: {sorted(keys - properties)}"
        )
    return value


def validate_runtime_projection() -> None:
    completed = subprocess.run(
        [
            str(ROOT / "scripts" / "mise.sh"),
            "exec",
            "--",
            "cargo",
            "run",
            "--quiet",
            "-p",
            "engram-hub",
            "--example",
            "append_events_openapi_fixture",
        ],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    require(
        completed.returncode == 0,
        f"AppendEvents runtime fixture failed: {completed.stderr.strip()}",
    )
    fixture = json.loads(completed.stdout.strip().splitlines()[-1])

    success = require_object_shape(
        fixture["success"],
        {
            "required": ["status", "contentType", "body"],
            "properties": {"status": {}, "contentType": {}, "body": {}},
            "additionalProperties": False,
        },
        "success fixture",
    )
    require(success["status"] == 200, "runtime success must use HTTP 200")
    require(
        success["contentType"].startswith("application/json"), "runtime success media type drifted"
    )
    success_body = require_object_shape(
        success["body"], schemas["AppendEventsResponse"], "AppendEventsResponse"
    )
    require(
        isinstance(success_body["results"], list) and len(success_body["results"]) == 1,
        "runtime success must return one ordered result",
    )
    runtime_result = require_object_shape(
        success_body["results"][0], schemas["EventAppendResult"], "EventAppendResult"
    )
    require(
        runtime_result["status"] in schemas["EventAppendStatus"]["enum"],
        "runtime status is outside the OpenAPI enum",
    )
    require(
        runtime_result["reasonCode"] in schemas["EventAppendReasonCode"]["enum"],
        "runtime reason is outside the OpenAPI enum",
    )
    require(
        runtime_result["admissionScope"]
        == schemas["EventAppendResult"]["properties"]["admissionScope"]["const"],
        "runtime admission Scope drifted",
    )
    require(
        re.fullmatch(UINT64_DECIMAL_PATTERN, success_body["highestDurableSourceSequence"]),
        "runtime durable sequence is not a uint64 decimal string",
    )
    require(isinstance(success_body["updateHints"], list), "runtime updateHints must be an array")
    for index, hint in enumerate(success_body["updateHints"]):
        require_object_shape(hint, schemas["ArtifactVersionHint"], f"updateHints[{index}]")
    require(
        isinstance(success_body["serverTime"], str) and success_body["serverTime"].endswith("Z"),
        "runtime serverTime must be an RFC 3339 UTC string",
    )

    problem = require_object_shape(
        fixture["problem"],
        {
            "required": ["status", "contentType", "body"],
            "properties": {"status": {}, "contentType": {}, "body": {}},
            "additionalProperties": False,
        },
        "problem fixture",
    )
    require(problem["status"] == 400, "missing idempotency key must use HTTP 400")
    require(
        problem["contentType"] == "application/problem+json", "runtime problem media type drifted"
    )
    problem_body = require_object_shape(
        problem["body"], schemas["AppendEventsProblem"], "AppendEventsProblem"
    )
    require(
        problem_body["reasonCode"] in schemas["EventAppendReasonCode"]["enum"],
        "runtime problem reason is outside the OpenAPI enum",
    )
    require(
        isinstance(problem_body["humanSafeMessage"], str),
        "runtime problem must contain a human-safe message",
    )
    require(
        isinstance(problem_body["retryable"], bool), "runtime problem retryable must be boolean"
    )


if args.runtime:
    validate_runtime_projection()

print(
    "AppendEvents OpenAPI runtime conformance checks passed."
    if args.runtime
    else "AppendEvents OpenAPI contract checks passed."
)

#!/usr/bin/env python3
"""Import-scoped evidence metadata is closed, bounded, and lossless on the wire."""

from __future__ import annotations

import copy
from pathlib import Path

from jsonschema import Draft202012Validator, ValidationError
from robot_manifest_schema_contract import parse_openapi

ROUTE = "/v1/homewalk/imports/{import_id}/evidence/{event_id}/{reference_ordinal}"


def example() -> dict:
    identifier = "01950000-0000-7000-8000-000000000601"
    return {
        "contract_version": "engram.native-source-evidence/draft-v1",
        "import_id": identifier,
        "checked_at": {
            "seconds": "1700000000",
            "nanos": 101,
            "rfc3339": "2023-11-14T22:13:20.000000101Z",
        },
        "canonical_observations_available": False,
        "semantic_media_decoded": False,
        "request_sha256": "12" * 32,
        "source_policy_sha256": "34" * 32,
        "event_id": identifier,
        "event_wire_sha256": "56" * 32,
        "reference_ordinal": "0",
        "evidence_id": identifier,
        "selector_profile": "mcap-log-time-channel-order-half-open-v0",
        "content_sha256": "78" * 32,
        "file_bytes": "4096",
        "privacy_class": "SITE_INTERNAL",
        "topic": "/camera/left",
        "selection": {
            "start_time_ns": "9007199254740993",
            "end_time_exclusive_ns": "18446744073709551615",
            "frame_start": None,
            "frame_end_exclusive": None,
        },
        "messages": [
            {
                "message_ordinal": "0",
                "channel_message_ordinal": "0",
                "channel_id": "65535",
                "log_time_ns": "9007199254740993",
                "publish_time_ns": "18446744073709551615",
            }
        ],
    }


def main() -> None:
    document = parse_openapi((Path(__file__).resolve().parents[1] / "api/openapi.yaml").read_text())
    operation = document["paths"][ROUTE]["get"]
    headers = {
        p["name"] for p in operation["parameters"] if p["in"] == "header" and p.get("required")
    }
    assert headers == {"X-Engram-Memory-Capability", "X-Engram-Evidence-Capability"}
    schema = operation["responses"]["200"]["content"]["application/json"]["schema"]
    validator = Draft202012Validator({**schema, "components": document["components"]})
    report = example()
    validator.validate(report)
    changed = copy.deepcopy(report)
    changed["reference_ordinal"] = "255"
    changed["messages"] = []
    validator.validate(changed)
    changed = copy.deepcopy(report)
    changed["messages"] = [
        dict(report["messages"][0], message_ordinal=str(i), channel_message_ordinal=str(i))
        for i in range(256)
    ]
    validator.validate(changed)
    invalid = []
    for key, value in (
        ("canonical_observations_available", True),
        ("semantic_media_decoded", True),
        ("reference_ordinal", "256"),
        ("reference_ordinal", "00"),
        ("reference_ordinal", 0),
        ("file_bytes", "18446744073709551616"),
        ("file_bytes", 4096),
        ("content_sha256", "AB" * 32),
        ("locator", "/private/capture.mcap"),
        ("topic", ""),
        ("topic", "x" * 4097),
        ("topic", "/camera\n"),
        ("topic", "\u0000"),
        ("topic", "/camera\u0085"),
    ):
        changed = copy.deepcopy(report)
        changed[key] = value
        invalid.append(changed)
    for key, value in (
        ("channel_id", "65536"),
        ("channel_id", "01"),
        ("log_time_ns", 9007199254740993),
        ("publish_time_ns", "18446744073709551616"),
        ("sensor_metadata", {"private": "value"}),
    ):
        changed = copy.deepcopy(report)
        changed["messages"][0][key] = value
        invalid.append(changed)
    changed = copy.deepcopy(report)
    del changed["selection"]["frame_start"]
    invalid.append(changed)
    changed = copy.deepcopy(report)
    changed["messages"] *= 257
    invalid.append(changed)
    changed = copy.deepcopy(report)
    changed["selection"]["start_time_ns"] = None
    invalid.append(changed)
    changed = copy.deepcopy(report)
    changed["selection"]["frame_end_exclusive"] = "1"
    invalid.append(changed)
    for changed in invalid:
        try:
            validator.validate(changed)
        except ValidationError:
            continue
        raise AssertionError("native evidence schema accepted invalid or private metadata")
    print(f"Native evidence OpenAPI examples passed (3 valid, {len(invalid)} invalid).")


if __name__ == "__main__":
    main()

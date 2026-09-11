#!/usr/bin/env python3
"""Native identity wire examples preserve unresolved review without a current Entity."""

from __future__ import annotations

import copy
from pathlib import Path

from robot_manifest_schema_contract import (
    SchemaValidationError,
    parse_openapi,
    validate_schema,
)


def main() -> None:
    document = parse_openapi((Path(__file__).resolve().parents[1] / "api/openapi.yaml").read_text())
    operation = document["paths"]["/v1/homewalk/imports/{import_id}/identity"]["get"]
    schema = operation["responses"]["200"]["content"]["application/json"]["schema"]
    identifier = "01950000-0000-7000-8000-000000000601"
    check = {
        "candidate_id": "lookalike-mug",
        "external_identity_id": "capture-object-2",
        "status": "UNRESOLVED",
        "observed_entity_id": None,
        "resolved_entity_id": None,
        "hypothesis_id": None,
        "review_hypothesis_id": identifier,
    }
    report = {
        "contract_version": "engram.native-identity-explanation/draft-v1",
        "import_id": identifier,
        "checked_at": {
            "seconds": "1700000000",
            "nanos": 0,
            "rfc3339": "2023-11-14T22:13:20Z",
        },
        "canonical_observations_available": False,
        "identity_checks": [check],
    }
    validate_schema(report, schema, document)
    for status in ("REJECTED", "NO_LONGER_CURRENT", "UNAVAILABLE"):
        candidate = copy.deepcopy(report)
        candidate["identity_checks"][0].update(status=status, review_hypothesis_id=None)
        validate_schema(candidate, schema, document)
    current = copy.deepcopy(report)
    current["identity_checks"][0].update(
        status="CURRENT",
        observed_entity_id=identifier,
        resolved_entity_id=identifier,
        hypothesis_id=identifier,
    )
    validate_schema(current, schema, document)

    invalid = []
    unavailable_review = copy.deepcopy(report)
    unavailable_review["identity_checks"][0]["status"] = "UNAVAILABLE"
    invalid.append(unavailable_review)
    for field, value in (
        ("resolved_entity_id", identifier),
        ("status", "CONFIRMED"),
        ("review_hypothesis_id", "external-object-id"),
        ("private_secret", "not-part-of-this-contract"),
        ("candidate_id", "hidden\u0085control"),
    ):
        candidate = copy.deepcopy(report)
        candidate["identity_checks"][0][field] = value
        invalid.append(candidate)
    missing_current = copy.deepcopy(current)
    missing_current["identity_checks"][0]["hypothesis_id"] = None
    invalid.append(missing_current)
    invented_observations = copy.deepcopy(report)
    invented_observations["canonical_observations_available"] = True
    invalid.append(invented_observations)
    oversized = copy.deepcopy(report)
    oversized["identity_checks"] *= 257
    invalid.append(oversized)
    for candidate in invalid:
        try:
            validate_schema(candidate, schema, document)
        except SchemaValidationError:
            continue
        raise AssertionError("native identity schema accepted an invalid wire example")
    print("Native identity OpenAPI wire examples passed (5 valid, 9 invalid).")


if __name__ == "__main__":
    main()

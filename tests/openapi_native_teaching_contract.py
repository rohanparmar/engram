#!/usr/bin/env python3
"""Public teaching representation retains attribution, exact time and source boundaries."""

from __future__ import annotations

from pathlib import Path

from jsonschema import Draft202012Validator
from robot_manifest_schema_contract import parse_openapi


def main() -> None:
    root = Path(__file__).resolve().parents[1]
    document = parse_openapi((root / "api/openapi.yaml").read_text())
    route = "/v1/homewalk/imports/{import_id}/human-teachings/{assertion_event_id}"
    schema = document["paths"][route]["get"]["responses"]["200"]["content"]["application/json"][
        "schema"
    ]
    validator = Draft202012Validator({**schema, "components": document["components"]})
    identifier = "01950000-0000-7000-8000-000000000601"
    stamp = {"seconds": "1700000000", "nanos": 123, "rfc3339": "2023-11-14T22:13:20.000000123Z"}
    report = dict.fromkeys(
        (
            "import_id",
            "assertion_event_id",
            "claim_id",
            "subject_entity_id",
            "place_entity_id",
            "source_event_id",
            "proposed_by_actor_id",
        ),
        identifier,
    )
    report.update(
        contract_version="engram.native-human-teaching-read/draft-v1",
        predicate="normal_location",
        claim_status="PROPOSED",
        proposer_type="HUMAN",
        valid_from=stamp,
        valid_until=None,
        recorded_at=stamp,
        initial_confidence=0.0,
        initial_confidence_ieee754_hex="0000000000000000",
        independently_observed=False,
        source_evidence=[
            {
                "event_id": identifier,
                "reference_ordinal": 0,
                "evidence_path": f"/v1/homewalk/imports/{identifier}/evidence/{identifier}/0",
            }
        ],
    )
    validator.validate(report)
    validator.validate(
        report | {"initial_confidence": -0.0, "initial_confidence_ieee754_hex": "8000000000000000"}
    )
    for field, value in (
        ("claim_status", "VERIFIED"),
        ("proposer_type", "MODEL"),
        ("independently_observed", True),
        ("initial_confidence", 1.1),
        ("initial_confidence_ieee754_hex", "not-prior-bits"),
        ("source_evidence", []),
        ("source_evidence", report["source_evidence"] * 257),
        ("authority", "invented"),
    ):
        assert not validator.is_valid(report | {field: value}), field
    print("Native teaching OpenAPI checks passed (2 valid, 8 invalid).")


if __name__ == "__main__":
    main()

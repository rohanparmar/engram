#!/usr/bin/env python3
"""Retained measurement JSON preserves exact source values and unknown inputs."""

from __future__ import annotations

import copy
from pathlib import Path

from jsonschema import Draft202012Validator, ValidationError
from robot_manifest_schema_contract import parse_openapi


def example() -> dict:
    identifier = "01950000-0000-7000-8000-000000000601"
    instant = {"seconds": "1700000000", "nanos": 101, "rfc3339": "2023-11-14T22:13:20.000000101Z"}

    def artifact(kind: str) -> dict:
        return {
            "kind": "HOMEWALK_ARTIFACT_KIND_" + kind,
            "hash_profile": "HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES",
            "artifact": {"name": "fixture", "version": "1", "content_hash": "ab" * 32},
        }

    refs = dict(
        clock=artifact("CLOCK_QUALIFICATION"),
        frame=artifact("FRAME_QUALIFICATION"),
        quality=artifact("WORLD_PROFILE"),
    )
    source = {
        "event_id": identifier,
        "actor_id": identifier,
        "event_wire_sha256": "cd" * 32,
        "measurement_contract_version": "engram.homewalk-observation-measurement/v1",
        "candidate": {
            "source_session_id": "arbitrary-session",
            "source_package_sha256": "ef" * 32,
            "imported_revision": "18446744073709551615",
            "candidate_batch_event_id": identifier,
            "candidate_batch_sha256": "12" * 32,
            "external_candidate_id": "unfamiliar-object",
            "candidate_sha256": "34" * 32,
        },
        "source_evidence": [{"event_id": identifier, "evidence_ref_ordinal": 0}],
        "source_frame": "capture-frame",
        "measured_at": instant,
        "measurement_valid_time": {"start": instant, "end": None},
        "clock_uncertainty_ns": None,
        "subject_bounds": None,
        "reference_bounds": None,
        "subject_error_bound_m": None,
        "reference_error_bound_m": None,
        "clock_qualification": refs["clock"],
        "frame_qualification": refs["frame"],
        "quality_profile": refs["quality"],
    }
    return {
        "contract_version": "engram.native-measurement-explanation/draft-v1",
        "import_id": identifier,
        "checked_at": instant,
        "canonical_observations_available": False,
        "validator_version": "fixture-version",
        "request_sha256": "56" * 32,
        "world_profile_sha256": "78" * 32,
        "source_policy_sha256": "90" * 32,
        "installed_measurement_artifacts": refs,
        "candidates": [
            {
                "candidate_id": "unfamiliar-object",
                "verdict": "UNKNOWN",
                "reasons": ["CLOCK_INPUT_UNAVAILABLE", "MEASUREMENT_PROFILE_MISMATCH"],
            }
        ],
        "measurement_sources": [source],
    }


def main() -> None:
    document = parse_openapi((Path(__file__).resolve().parents[1] / "api/openapi.yaml").read_text())
    schema = document["paths"]["/v1/homewalk/imports/{import_id}/measurements"]["get"]["responses"][
        "200"
    ]["content"]["application/json"]["schema"]
    validator = Draft202012Validator({**schema, "components": document["components"]})
    report = example()
    validator.validate(report)
    for uncertainty in ("0", "18446744073709551615"):
        changed = copy.deepcopy(report)
        changed["measurement_sources"][0]["clock_uncertainty_ns"] = uncertainty
        validator.validate(changed)
    invalid = []
    for key, value in (
        ("clock_uncertainty_ns", 0),
        ("clock_uncertainty_ns", "01"),
        ("clock_uncertainty_ns", "18446744073709551616"),
        ("subject_error_bound_m", -1),
        ("actor_id", "private-name"),
        ("event_wire_sha256", "AB" * 32),
        ("guessed_entity_id", "no"),
    ):
        changed = copy.deepcopy(report)
        changed["measurement_sources"][0][key] = value
        invalid.append(changed)
    changed = copy.deepcopy(report)
    del changed["measurement_sources"][0]["clock_uncertainty_ns"]
    invalid.append(changed)
    changed = copy.deepcopy(report)
    changed["measurement_sources"][0]["source_evidence"][0]["evidence_ref_ordinal"] = 256
    invalid.append(changed)
    changed = copy.deepcopy(report)
    changed["canonical_observations_available"] = True
    invalid.append(changed)
    changed = copy.deepcopy(report)
    changed["measurement_sources"] *= 257
    invalid.append(changed)
    for changed in invalid:
        try:
            validator.validate(changed)
        except ValidationError:
            continue
        raise AssertionError("measurement schema accepted an invalid wire example")
    print(f"Measurement OpenAPI examples passed (3 valid, {len(invalid)} invalid).")


if __name__ == "__main__":
    main()

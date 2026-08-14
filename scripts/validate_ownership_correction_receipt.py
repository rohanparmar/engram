#!/usr/bin/env python3
"""Validate the exact JSON contract emitted by the ownership correction demo."""

from __future__ import annotations

from datetime import datetime
import json
import re
import sys
from typing import Any
from uuid import UUID


TOP_LEVEL_FIELDS = {
    "belief_id",
    "correction_event_id",
    "correction_status",
    "corrects_edge_id",
    "historical_recorded_as_of",
    "new_claim_id",
    "seed",
    "target_claim_id",
}
EXPECTED_TOP_LEVEL = {
    "correction_event_id": "01920000-0000-7000-8000-000000000402",
    "correction_status": "PROJECTED",
    "corrects_edge_id": "01920000-0000-7000-8000-000000000801",
    "new_claim_id": "01920000-0000-7000-8000-000000000704",
    "target_claim_id": "01920000-0000-7000-8000-000000000703",
}
EXPECTED_SEED = {
    "alice_claim_id": "01920000-0000-7000-8000-000000000701",
    "bob_claim_id": "01920000-0000-7000-8000-000000000702",
    "late_wrong_claim_id": "01920000-0000-7000-8000-000000000703",
    "source_event_id": "01920000-0000-7000-8000-000000000401",
    "status": "CANONICAL",
    "supersedes_edge_id": "01920000-0000-7000-8000-000000000800",
}
RECORDED_CUT = re.compile(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{9}Z")


class ReceiptError(RuntimeError):
    """The adapter receipt does not match the fixed demo contract."""


def exact_object(value: Any, fields: set[str], label: str) -> dict[str, Any]:
    if not isinstance(value, dict) or set(value) != fields:
        actual = set(value) if isinstance(value, dict) else set()
        raise ReceiptError(
            f"{label} fields differ: missing={sorted(fields - actual)}, "
            f"unexpected={sorted(actual - fields)}"
        )
    return value


def exact_text(value: Any, expected: str, label: str) -> None:
    if not isinstance(value, str):
        raise ReceiptError(f"{label} must be a string")
    if value != expected:
        raise ReceiptError(f"{label} differs from the fixed demo contract")


def validate(receipt: Any) -> dict[str, Any]:
    document = exact_object(receipt, TOP_LEVEL_FIELDS, "receipt")
    for field, expected in EXPECTED_TOP_LEVEL.items():
        exact_text(document[field], expected, field)

    seed = exact_object(document["seed"], set(EXPECTED_SEED), "seed")
    for field, expected in EXPECTED_SEED.items():
        exact_text(seed[field], expected, f"seed.{field}")

    belief_id = document["belief_id"]
    if not isinstance(belief_id, str):
        raise ReceiptError("belief_id must be a string")
    try:
        parsed_belief = UUID(belief_id)
    except ValueError as error:
        raise ReceiptError("belief_id must be a canonical UUIDv7") from error
    if parsed_belief.version != 7 or str(parsed_belief) != belief_id:
        raise ReceiptError("belief_id must be a canonical UUIDv7")

    recorded_cut = document["historical_recorded_as_of"]
    if not isinstance(recorded_cut, str):
        raise ReceiptError("historical_recorded_as_of must be a string")
    if RECORDED_CUT.fullmatch(recorded_cut) is None:
        raise ReceiptError("historical_recorded_as_of must use nine-digit UTC precision")
    try:
        datetime.fromisoformat(recorded_cut.replace("Z", "+00:00"))
    except ValueError as error:
        raise ReceiptError("historical_recorded_as_of must be a valid timestamp") from error
    return document


def main() -> int:
    try:
        receipt = json.loads(sys.stdin.read())
        document = validate(receipt)
    except (json.JSONDecodeError, ReceiptError) as error:
        print(f"ownership correction receipt rejected: {error}", file=sys.stderr)
        return 1

    fields = (
        "correction_status",
        "correction_event_id",
        "new_claim_id",
        "target_claim_id",
        "corrects_edge_id",
        "belief_id",
        "historical_recorded_as_of",
    )
    print("|".join(document[field] for field in fields))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

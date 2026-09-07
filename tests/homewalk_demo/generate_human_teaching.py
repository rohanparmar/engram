"""Synthetic HUMAN assertion wires, independent of generated/prod consumers."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import field, uuid, varint
from generate_review_inputs import message, teaching

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/human-teaching.json"
VERSION = "engram.homewalk-human-teaching-assertion/v1"


def corpus():
    cases = []
    original = message(teaching())

    def add(name, body, error=None, bits=None):
        wire = message(body) if isinstance(body, dict) else body
        case = {"name": name, "wire_hex": wire.hex(), "sha256": hashlib.sha256(wire).hexdigest()}
        if error:
            case["error"] = error
        if bits is not None:
            case["confidence_bits_le"] = bits
        cases.append(case)

    def wrapper(value=0.0, inner=original):
        return {1: [VERSION], 2: [inner], 3: [value]}

    for name, probability, bits in (
        ("zero", 0.0, "0000000000000000"),
        ("negative_zero", -0.0, "0000000000000080"),
        ("one", 1.0, "000000000000f03f"),
        ("quarter", 0.25, "000000000000d03f"),
    ):
        add(name, wrapper(probability), bits=bits)
    add(
        "normal_location",
        wrapper(0.25, message(teaching() | {5: ["normal_location"]})),
        bits="000000000000d03f",
    )
    scope_with_time = message(
        {1: [uuid(20)], 2: [uuid(21)], 8: ["synthetic-purpose"], 9: [teaching()[8][0]], 11: [2]}
    )
    # Wrapper + teaching + Scope + TimeInterval + Timestamp = five messages.
    add(
        "depth_five",
        wrapper(0.25, message(teaching() | {3: [scope_with_time]})),
        bits="000000000000d03f",
    )
    add(
        "maximum_nested_identifier",
        wrapper(0.25, message(teaching() | {4: ["x" * 256]})),
        bits="000000000000d03f",
    )
    for value, name in (
        (float("nan"), "nan"),
        (float("inf"), "infinity"),
        (-float("inf"), "negative_infinity"),
        (-0.01, "negative"),
        (1.01, "over_one"),
    ):
        add(name, wrapper(value), "invalid_argument")
    valid = wrapper()
    for tag in (1, 2, 3):
        add(
            f"missing_{tag}",
            {k: v for k, v in valid.items() if k != tag},
            "unsupported_contract" if tag == 1 else "invalid_argument",
        )
    add("future", valid | {1: ["future/v2"]}, "unsupported_contract")
    add("unknown_outer", message(valid) + field(90, 1), "invalid_argument")
    add("duplicate_version", field(1, VERSION) + message(valid), "invalid_argument")
    add("duplicate_teaching", message(valid) + field(2, original), "invalid_argument")
    add("duplicate_confidence", message(valid) + message({3: [1.0]}), "invalid_argument")
    add("wrong_confidence_wire_kind", message(valid | {3: [1]}), "invalid_argument")
    add("truncated_confidence", message(valid)[:-1], "invalid_argument")
    add("truncated_nested", wrapper(inner=original[:-1]), "invalid_argument")
    add("empty_teaching", wrapper(inner=b""), "invalid_argument")
    add("unknown_nested", wrapper(inner=original + field(90, 1)), "invalid_argument")
    add(
        "duplicate_nested", wrapper(inner=field(1, teaching()[1][0]) + original), "invalid_argument"
    )
    add(
        "noncanonical_outer_order",
        field(2, original) + field(1, VERSION) + message({3: [0.0]}),
        "invalid_argument",
    )
    add("noncanonical_outer_varint", b"\x8a\x00" + message(valid)[1:], "invalid_argument")
    add("noncanonical_nested_varint", wrapper(inner=b"\x8a\x00" + original[1:]), "invalid_argument")
    add(
        "nested_observation_not_teaching",
        wrapper(inner=message(teaching() | {5: ["observed_at"]})),
        "invalid_argument",
    )
    add(
        "nested_identifier_over_limit",
        wrapper(inner=message(teaching() | {4: ["x" * 257]})),
        "invalid_argument",
    )
    add(
        "nested_missing_scope",
        wrapper(inner=message({k: v for k, v in teaching().items() if k != 3})),
        "invalid_argument",
    )
    nested_candidate = teaching()[2][0] + field(90, 1)
    add(
        "unknown_candidate",
        wrapper(inner=message(teaching() | {2: [nested_candidate]})),
        "invalid_argument",
    )
    add(
        "unknown_scope",
        wrapper(inner=message(teaching() | {3: [teaching()[3][0] + field(90, 1)]})),
        "invalid_argument",
    )
    add(
        "unknown_timestamp",
        wrapper(inner=message(teaching() | {8: [message({1: [message({1: [100], 90: [1]})]})]})),
        "invalid_argument",
    )
    # The teaching alone has 25 fields; wrapper contributes 3 more. This input
    # fits the old scanner's 4096-field bound alone, but not the whole wrapper.
    aggregate = original + field(4, "x") * 4069
    add("aggregate_4097", wrapper(inner=aggregate), "invalid_argument")
    add("length_overflow", varint(2 << 3 | 2) + varint((1 << 64) - 1), "invalid_argument")
    return {
        "provenance": "INDEPENDENT_SYNTHETIC_NOT_HUMAN_SIGNATURE_OR_QUALIFICATION",
        "contract_version": VERSION,
        "original_teaching_hex": original.hex(),
        "valid_zero_field_occurrences": 28,
        "valid_zero_message_depth": 4,
        "cases": cases,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    encoded = json.dumps(corpus(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(encoded)
    elif OUTPUT.read_text() != encoded:
        raise SystemExit("human teaching fixture drift")
    print(f"Human teaching fixtures verified: {len(corpus()['cases'])} cases")

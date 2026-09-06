"""Independent synthetic closed source assertions; no generated codec imports."""

import argparse
import json
import struct
from pathlib import Path

from generate_fixtures import field, uuid, varint

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/review-inputs.json"


def message(fields):
    return b"".join(
        varint(tag << 3 | 1) + struct.pack("<d", value)
        if isinstance(value, float)
        else field(tag, value)
        for tag, values in sorted(fields.items())
        for value in values
    )


def candidate():
    return message(
        {
            1: ["synthetic-session"],
            2: [b"\x11" * 32],
            3: [1],
            4: [uuid(1)],
            5: [b"\x22" * 32],
            6: ["assertion-1"],
            7: [b"\x33" * 32],
        }
    )


def declaration():
    return {
        1: ["engram.homewalk-observed-identity/v1"],
        2: [candidate()],
        3: [1],
        4: [1],
        5: ["object-1"],
        6: [message({1: [uuid(2)], 2: [0]})],
    }


def effect():
    return {
        1: ["engram.homewalk-identity-effect/v1"],
        2: [candidate()],
        3: ["synthetic-producer"],
        4: [uuid(3)],
        5: [uuid(4)],
        6: [uuid(5)],
        7: [1],
        8: [1],
        9: ["object-1"],
        10: [uuid(6)],
        11: [uuid(7)],
        12: [1],
        13: [uuid(8)],
    }


def teaching():
    return {
        1: ["engram.homewalk-predicate-teaching/v1"],
        2: [candidate()],
        3: [message({1: [uuid(20)], 2: [uuid(21)], 8: ["synthetic-purpose"], 11: [2]})],
        4: ["object-1"],
        5: ["owned_by"],
        7: [uuid(22)],
        8: [message({1: [message({1: [100]})], 2: [message({1: [200]})]})],
        9: [message({1: [uuid(2)], 2: [0]})],
    }


def artifact(kind):
    return message(
        {
            1: [kind],
            2: [message({1: [f"synthetic-{kind}"], 2: ["v1"], 3: [bytes([kind]) * 32]})],
            3: [1],
        }
    )


def bounds(frame="metric-map", minimum=1.0, maximum=2.0):
    return message(
        {
            1: [frame],
            2: [minimum],
            3: [minimum],
            4: [minimum],
            5: [maximum],
            6: [maximum],
            7: [maximum],
        }
    )


def measurement():
    return {
        1: ["engram.homewalk-observation-measurement/v1"],
        2: [candidate()],
        3: [message({1: [uuid(2)], 2: [0]})],
        4: [artifact(11)],
        5: [artifact(12)],
        6: [artifact(7)],
        7: ["metric-map"],
        8: [message({1: [100], 2: [1]})],
        9: [message({1: [message({1: [100]})], 2: [message({1: [100], 2: [2]})]})],
        10: [0],
    }


def corpus():
    cases = []

    def add(name, kind, body, error=None):
        value = {
            "name": name,
            "kind": kind,
            "wire_hex": (message(body) if isinstance(body, dict) else body).hex(),
        }
        if error:
            value["error"] = error
        cases.append(value)

    for kind, base, required in (
        ("declaration", declaration(), range(1, 7)),
        ("effect", effect(), range(1, 14)),
        ("teaching", teaching(), (1, 2, 3, 4, 5, 7, 8, 9)),
        ("measurement", measurement(), range(1, 10)),
    ):
        add(f"{kind}_valid", kind, base)
        for tag in required:
            add(
                f"{kind}_missing_{tag}",
                kind,
                {k: v for k, v in base.items() if k != tag},
                "unsupported_contract" if tag == 1 else "invalid_argument",
            )
        add(f"{kind}_future", kind, base | {1: ["future/v2"]}, "unsupported_contract")
        add(f"{kind}_unknown_field", kind, message(base) + field(90, 1), "invalid_argument")
        add(
            f"{kind}_nested_unknown",
            kind,
            base | {2: [candidate() + field(90, 1)]},
            "invalid_argument",
        )
        add(f"{kind}_duplicate", kind, message(base) + field(1, base[1][0]), "invalid_argument")
        add(f"{kind}_truncated", kind, message(base)[:-1], "invalid_argument")
        add(f"{kind}_wrong_wire_kind", kind, b"\x08\x01" + message(base), "invalid_argument")
        add(f"{kind}_oversized_identifier", kind, base | {1: ["x" * 257]}, "invalid_argument")
        add(
            f"{kind}_zero_revision",
            kind,
            base
            | {
                2: [
                    message(
                        {
                            1: ["synthetic-session"],
                            2: [b"\x11" * 32],
                            4: [uuid(1)],
                            5: [b"\x22" * 32],
                            6: ["assertion-1"],
                            7: [b"\x33" * 32],
                        }
                    )
                ]
            },
            "invalid_argument",
        )
    add("declaration_value_anchor", "declaration", declaration() | {3: [2], 4: [2]})
    add("declaration_unknown_slot", "declaration", declaration() | {3: [3]}, "invalid_argument")
    add(
        "declaration_missing_ordinal",
        "declaration",
        declaration() | {6: [message({1: [uuid(2)]})]},
        "invalid_argument",
    )
    add(
        "declaration_duplicate_source",
        "declaration",
        declaration() | {6: declaration()[6] * 2},
        "invalid_argument",
    )
    add(
        "declaration_too_many_sources",
        "declaration",
        declaration() | {6: [message({1: [uuid(index)], 2: [0]}) for index in range(257)]},
        "invalid_argument",
    )
    add(
        "declaration_predecode_field_budget",
        "declaration",
        declaration() | {6: declaration()[6] * 1400},
        "invalid_argument",
    )
    add("effect_remain_unresolved", "effect", effect() | {12: [4]})
    add("effect_same", "effect", effect() | {12: [2], 14: [uuid(9)]})
    add("effect_reject", "effect", {k: v for k, v in (effect() | {12: [3]}).items() if k != 13})
    add("effect_compensated", "effect", effect() | {15: [uuid(10)], 16: [uuid(11)]})
    for name, body in (
        ("value_borrowed_subject", effect() | {7: [2]}),
        ("same_without_merge", effect() | {12: [2]}),
        ("new_with_merge", effect() | {14: [uuid(9)]}),
        ("reject_with_resolution", effect() | {12: [3]}),
        ("split_without_previous", effect() | {15: [uuid(10)]}),
        ("reused_source_id", effect() | {5: effect()[4]}),
    ):
        add("effect_" + name, "effect", body, "invalid_argument")
    add(
        "teaching_normal_location",
        "teaching",
        {
            k: v
            for k, v in (teaching() | {5: ["normal_location"], 6: ["anchor-1"]}).items()
            if k != 7
        },
    )
    add("teaching_correction", "teaching", teaching() | {10: [uuid(30)]})
    for name, body in (
        ("observation_is_not_teaching", teaching() | {5: ["inside"]}),
        ("both_value_arms", teaching() | {6: ["anchor-1"]}),
        ("bad_canonical_entity", teaching() | {7: [b"bad"]}),
        ("unscoped", teaching() | {3: [message({8: ["synthetic-purpose"]})]}),
        (
            "reversed_interval",
            teaching() | {8: [message({1: [message({1: [200]})], 2: [message({1: [100]})]})]},
        ),
        ("invalid_lineage", teaching() | {10: [b"bad"]}),
        ("duplicate_source", teaching() | {9: teaching()[9] * 2}),
    ):
        add("teaching_" + name, "teaching", body, "invalid_argument")
    add(
        "measurement_absent_uncertainty_is_not_zero",
        "measurement",
        {k: v for k, v in measurement().items() if k != 10},
    )
    measured_bounds = measurement() | {
        11: [bounds()],
        12: [bounds(minimum=0.5, maximum=3.0)],
        13: [0.0],
        14: [0.1],
    }
    add("measurement_explicit_bounds", "measurement", measured_bounds)
    add("measurement_start_inclusive", "measurement", measurement() | {8: [message({1: [100]})]})
    for name, body in (
        ("end_exclusive", measurement() | {8: [message({1: [100], 2: [2]})]}),
        ("before_start", measurement() | {8: [message({1: [99]})]}),
        ("nanos_overflow", measurement() | {8: [message({1: [100], 2: [1_000_000_000]})]}),
        ("wrong_clock_artifact", measurement() | {4: [artifact(12)]}),
        ("wrong_quality_artifact", measurement() | {6: [artifact(1)]}),
        ("frame_mismatch", measured_bounds | {11: [bounds(frame="other-frame")]}),
        ("inverted_bounds", measured_bounds | {11: [bounds(minimum=3.0, maximum=2.0)]}),
        ("infinite_bounds", measured_bounds | {11: [bounds(maximum=float("inf"))]}),
        ("nan_error", measured_bounds | {13: [float("nan")]}),
        ("negative_error", measured_bounds | {14: [-0.1]}),
        ("missing_error", {k: v for k, v in measured_bounds.items() if k != 13}),
        ("error_without_bounds", measurement() | {13: [0.0]}),
    ):
        add("measurement_" + name, "measurement", body, "invalid_argument")
    return {"status": "SYNTHETIC_SHAPE_NOT_SOURCE_AUTHORITY_OR_QUALIFICATION", "cases": cases}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(corpus(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("review input corpus drift")
    print(f"review input corpus verified: {len(corpus()['cases'])} cases")

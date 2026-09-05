"""Synthetic ingestion vectors built without generated messages or production decoders."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import field, message, uuid

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/ingest.json"


def assessment():
    return {
        1: ["engram.homewalk-assessment/v1"],
        2: [uuid(1)],
        3: [b"\x11" * 32],
        4: [b"\x22" * 32],
        5: ["hw:v2:candidate:synthetic-mug"],
        6: [uuid(2)],
        7: [uuid(3)],
        8: ["synthetic-proposer/v1"],
        9: [0],
        10: [1],
        14: [message({2: [1], 3: [1_000_000]})],
        15: [0],
    }


def verification():
    documents = [
        message(
            {
                1: [role],
                2: [message({1: [uuid(10 + role)], 2: [0]})],
                3: [bytes([role]) * 32],
                4: [100 + role],
            }
        )
        for role in range(1, 11)
    ]
    return {
        1: ["engram.homewalk-source-verification/v1"],
        2: ["homewalk-fceb11b-native-verification/v1"],
        3: [message({1: ["synthetic-verifier"], 2: ["v1"], 3: [b"\x31" * 32]})],
        4: ["hw:v2:session:synthetic-home"],
        5: [1],
        6: [b"\x01" * 32],
        7: [101],
        8: documents,
        **{tag: [bytes([tag + 20]) * 32] for tag in range(9, 17)},
        17: [1],
        18: [
            message(
                {
                    1: [message({1: [uuid(1)], 2: [0]})],
                    2: ["hw:v2:artifact:synthetic-mcap"],
                    3: [b"\x41" * 32],
                    4: [512],
                }
            )
        ],
        19: [bytes([1, 2, 3, 4])],
        20: [message({1: ["synthetic-export-policy"], 2: ["v1"], 3: [b"\x51" * 32]})],
    }


def import_body():
    return {
        1: ["engram.homewalk-import/v1"],
        2: ["hw:v2:session:synthetic-home"],
        3: [b"\x01" * 32],
        4: [b"\x02" * 32],
        5: [uuid(index) for index in (1, 3, 4, 5, *range(11, 21))],
        6: [message({1: [uuid(1)], 2: [0]})],
        7: [b"\x11" * 32],
        8: [uuid(2)],
        9: ["engram.homewalk-identity/v1"],
        10: [1],
    }


def verified_import(body=None):
    return {
        1: ["engram.homewalk-import/v2"],
        2: [message(import_body() if body is None else body)],
        3: [uuid(3)],
        4: [uuid(4)],
        5: [uuid(5)],
    }


def fixtures():
    cases = []

    def add(name, kind, fields, error=None):
        wire = fields if isinstance(fields, bytes) else message(fields)
        value = {"name": name, "kind": kind, "wire_hex": wire.hex(), "error": error}
        if kind == "import" and error is None:
            value["request_sha256"] = hashlib.sha256(
                b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V2\0" + wire
            ).hexdigest()
        cases.append(value)

    for kind, fields in (
        ("assessment", assessment()),
        ("verification", verification()),
        ("import", verified_import()),
    ):
        wire = message(fields)
        add("golden", kind, fields)
        add("unknown_version", kind, fields | {1: ["unknown/v99"]}, "unsupported_contract")
        add("unknown_critical", kind, wire + field(100, 1), "invalid_argument")
        add("duplicate_singular", kind, field(1, fields[1][0]) + wire, "invalid_argument")
        add(
            "reordered",
            kind,
            field(2, fields[2][0]) + message(fields | {2: []}),
            "invalid_argument",
        )
        add("truncated", kind, wire[:-1], "invalid_argument")
        for tag in fields:
            add(
                f"missing_{tag}",
                kind,
                fields | {tag: []},
                "invalid_argument"
                if tag != 1 and not (kind == "verification" and tag == 2)
                else "unsupported_contract",
            )

    base = assessment()
    for name, change, error in (
        ("full_confidence", {9: [1_000_000]}, None),
        ("over_confidence", {9: [1_000_001]}, "invalid_argument"),
        ("uint32_overflow", {9: [2**32]}, "invalid_argument"),
        ("short_batch_digest", {3: [b"x"]}, "invalid_argument"),
        ("short_candidate_digest", {4: [b"x"]}, "invalid_argument"),
        ("bad_model_uuid", {7: [b"x" * 16]}, "invalid_argument"),
        ("byte_limit", {5: ["é" * 128]}, None),
        ("over_byte_limit", {5: ["é" * 129]}, "invalid_argument"),
        ("control_identifier", {5: ["private\x85identifier"]}, "invalid_argument"),
        ("invalid_utf8", {5: [b"\xff"]}, "invalid_argument"),
        ("unknown_calibration", {10: [99]}, "invalid_argument"),
        ("calibration_missing_proofs", {10: [2]}, "invalid_argument"),
        ("over_tolerance", {15: [2]}, "invalid_argument"),
        ("missing_probability", {14: [message({2: [1]})]}, "invalid_argument"),
        ("false_new_entity", {14: [message({2: [0], 3: [1_000_000]})]}, "invalid_argument"),
        ("missing_new_entity", {14: [message({1: [uuid(9)], 3: [1_000_000]})]}, "invalid_argument"),
        ("under_mass", {14: [message({2: [1], 3: [999_998]})]}, "invalid_argument"),
        ("exact_mass_no_tolerance", {14: [message({2: [1], 3: [999_999]})]}, "invalid_argument"),
        (
            "one_ppm_float_outside_tolerance",
            {14: [message({2: [1], 3: [999_999]})], 15: [1]},
            "invalid_argument",
        ),
        (
            "one_ppm_float_inside_tolerance",
            {14: [message({2: [1], 3: [1_000_000]}), message({1: [uuid(9)], 3: [1]})], 15: [1]},
            None,
        ),
        ("unknown_nested", {14: [base[14][0] + field(99, 1)]}, "invalid_argument"),
        (
            "both_oneof_arms",
            {14: [message({1: [uuid(9)], 2: [1], 3: [1_000_000]})]},
            "invalid_argument",
        ),
    ):
        add(name, "assessment", base | change, error)
    alternatives = base[14] + [message({1: [uuid(index)], 3: [0]}) for index in range(1, 256)]
    add("distribution_256", "assessment", base | {14: alternatives})
    add(
        "distribution_257",
        "assessment",
        base | {14: alternatives + [message({1: [uuid(256)], 3: [0]})]},
        "invalid_argument",
    )
    add(
        "duplicate_known",
        "assessment",
        base | {14: alternatives[:2] + alternatives[1:2]},
        "invalid_argument",
    )
    add(
        "reversed_known",
        "assessment",
        base | {14: alternatives[:1] + alternatives[1:3][::-1]},
        "invalid_argument",
    )
    calibrated = base | {
        10: [2],
        11: ["synthetic-only"],
        12: [message({1: ["synthetic-calibration"], 2: ["v1"], 3: [b"\x33" * 32]})],
        13: [message({1: [uuid(4)], 2: [0]})],
    }
    add("calibrated_shape_only", "assessment", calibrated)
    for tag in (11, 12, 13):
        add(f"calibration_missing_{tag}", "assessment", calibrated | {tag: []}, "invalid_argument")
    add("unqualified_with_profile", "assessment", calibrated | {10: [1]}, "invalid_argument")

    base = verification()
    for name, change, error in (
        ("unknown_native_profile", {2: ["unknown/v2"]}, "unsupported_contract"),
        ("authenticated_shape_only", {17: [2]}, None),
        ("unknown_authentication", {17: [3]}, "invalid_argument"),
        ("archive_hash_disagrees", {6: [b"\x99" * 32]}, "invalid_argument"),
        ("archive_size_disagrees", {7: [102]}, "invalid_argument"),
        ("package_pass_without_tree", {19: [bytes([1, 2, 3])]}, "invalid_argument"),
        ("repeated_aspect", {19: [bytes([1, 2, 3, 3])]}, "invalid_argument"),
        ("reordered_aspects", {19: [bytes([4, 3, 2, 1])]}, "invalid_argument"),
        ("unknown_aspect", {19: [bytes([1, 2, 3, 99])]}, "invalid_argument"),
        ("missing_document", {8: base[8][:-1]}, "invalid_argument"),
        ("extra_document", {8: base[8] + base[8][:1]}, "invalid_argument"),
        ("reordered_documents", {8: base[8][::-1]}, "invalid_argument"),
        ("uint64_revision", {5: [2**64 - 1]}, None),
        ("uint64_overflow", {5: [2**64]}, "invalid_argument"),
        ("duplicate_members", {18: base[18] * 2}, "invalid_argument"),
        (
            "unknown_nested_document",
            {8: [base[8][0] + field(99, 1)] + base[8][1:]},
            "invalid_argument",
        ),
    ):
        add(name, "verification", base | change, error)
    for tag in range(9, 17):
        add(
            f"short_native_digest_{tag}",
            "verification",
            base | {tag: [b"short"]},
            "invalid_argument",
        )

    def member(ordinal, digest=b"\x41" * 32, event=1):
        return message(
            {
                1: [message({1: [uuid(event)], 2: [ordinal]})],
                2: ["hw:v2:artifact:synthetic-mcap"],
                3: [digest],
                4: [512],
            }
        )

    members = [member(ordinal) for ordinal in range(256)]
    add("members_256", "verification", base | {18: members})
    add(
        "members_257",
        "verification",
        base | {18: members + [member(0, event=2)]},
        "invalid_argument",
    )
    add(
        "member_digest_conflict",
        "verification",
        base | {18: [member(0), member(1, b"\x99" * 32)]},
        "invalid_argument",
    )
    add("reversed_members", "verification", base | {18: members[:2][::-1]}, "invalid_argument")

    overlap = {
        1: [message({1: [uuid(12)], 2: [0]})],
        2: ["hw:v2:artifact:synthetic-manifest"],
        3: [b"\x02" * 32],
        4: [102],
    }
    add("agreeing_document_member_selection", "verification", base | {18: [message(overlap)]})
    add(
        "conflicting_document_member_hash",
        "verification",
        base | {18: [message(overlap | {3: [b"\x99" * 32]})]},
        "invalid_argument",
    )
    add(
        "conflicting_document_member_size",
        "verification",
        base | {18: [message(overlap | {4: [103]})]},
        "invalid_argument",
    )

    base = verified_import()
    for name, change in (
        ("same_event_two_roles", {4: base[3]}),
        ("assessment_is_verification", {5: base[3]}),
        ("unlisted_assessment", {5: [uuid(99)]}),
        ("duplicate_assessment", {5: base[5] * 2}),
        ("unknown_nested_import", {2: [base[2][0] + field(99, 1)]}),
    ):
        add(name, "import", base | change, "invalid_argument")
    pairs = []

    def pair(name, request, assertion, error=None):
        pairs.append(
            {
                "name": name,
                "request_hex": message(request).hex(),
                "verification_hex": message(assertion).hex(),
                "error": error,
            }
        )

    request = verified_import()
    native = verification()
    pair("golden", request, native)
    archive = {1: [1], 2: [message({1: [uuid(11)], 2: [0]})], 3: [b"\x99" * 32], 4: [101]}
    changed_archive = native | {6: [b"\x99" * 32], 8: [message(archive)] + native[8][1:]}
    pair("shape_valid_wrong_archive", request, changed_archive, "digest_conflict")
    pair(
        "matching_changed_archive",
        verified_import(import_body() | {3: [b"\x99" * 32]}),
        changed_archive,
    )
    manifest = {1: [2], 2: [message({1: [uuid(12)], 2: [0]})], 3: [b"\x99" * 32], 4: [102]}
    pair(
        "shape_valid_wrong_manifest",
        request,
        native | {8: native[8][:1] + [message(manifest)] + native[8][2:]},
        "digest_conflict",
    )
    unlisted = {1: [10], 2: [message({1: [uuid(99)], 2: [0]})], 3: [b"\x0a" * 32], 4: [110]}
    pair(
        "unlisted_document_event",
        request,
        native | {8: native[8][:-1] + [message(unlisted)]},
        "digest_conflict",
    )
    pair("wrong_session", request, native | {4: ["different-session"]}, "digest_conflict")
    pair("wrong_revision", request, native | {5: [2]}, "digest_conflict")
    pair("extra_selected_member", request, native | {18: [member(0), member(1)]}, "digest_conflict")
    two_selected = import_body() | {
        6: [message({1: [uuid(1)], 2: [ordinal]}) for ordinal in (0, 1)]
    }
    pair("missing_selected_member", verified_import(two_selected), native, "digest_conflict")
    pair(
        "matching_two_selected_members",
        verified_import(two_selected),
        native | {18: [member(0), member(1)]},
    )
    pair(
        "manifest_self_is_not_file_hash",
        verified_import(import_body() | {4: native[9]}),
        native,
        "digest_conflict",
    )
    return {
        "format": "engram.homewalk-ingest-fixtures/v1",
        "provenance": "SYNTHETIC_CONTRACT_ONLY",
        "cases": cases,
        "pairs": pairs,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("ingest fixture drift")
    print(
        f"Ingest fixtures verified: {len(fixtures()['cases'])} cases, {len(fixtures()['pairs'])} pairs"
    )

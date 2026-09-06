#!/usr/bin/env python3
"""Independent map-free receipt wires; no generated protobuf implementation used."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import field, fixture, message, uuid

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/responses.json"
DOMAIN = b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V1\0"


def responses(verified=False):
    request = next(
        case for case in fixture()["cases"] if case["kind"] == "import" and case["name"] == "golden"
    )
    version = "engram.homewalk-import/v1"
    receipt_domain = DOMAIN
    source_ids = [uuid(1)]
    package = b"\x11" * 32
    if verified:
        from generate_ingest import import_body, verified_import

        inner = import_body()
        wire = message(verified_import())
        request = {
            "wire_hex": wire.hex(),
            "request_sha256": hashlib.sha256(
                b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V2\0" + wire
            ).hexdigest(),
        }
        version = "engram.homewalk-import/v2"
        receipt_domain = b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V2\0"
        source_ids = inner[5]
        package = inner[3][0]
    scope = message({1: [uuid(10)], 2: [uuid(11)], 8: ["fixture-contract"], 11: [2]})
    mapping = {
        1: ["engram.homewalk-identity/v1"],
        2: ["homewalk:synthetic"],
        3: ["hw:candidate:mug"],
        4: [uuid(13)],
        5: [uuid(14)],
        6: [1],
        8: [uuid(1)],
        9: [uuid(2)],
        10: [uuid(15)],
    }
    complete = {
        1: [version],
        2: [uuid(12)],
        3: [5],
        4: source_ids,
        5: [uuid(20)],
        6: [message(mapping)],
        7: [uuid(21)],
        8: [uuid(22)],
        10: [package],
        11: [bytes.fromhex(request["request_sha256"])],
        13: [scope],
        14: [1],
    }
    cases = []

    def sealed(fields):
        return message(fields | {12: [hashlib.sha256(receipt_domain + message(fields)).digest()]})

    def add(name, fields, error=None):
        cases.append({"name": name, "wire_hex": sealed(fields).hex(), "error": error})

    add("complete", complete)
    for phase in range(1, 5):
        add(f"pending_{phase}", complete | {3: [phase], 7: [], 8: []})
    for phase in (6, 7):
        add(f"failed_{phase}", complete | {3: [phase], 9: [message({1: [13], 2: [7], 3: [1]})]})
    for name, change, error in (
        ("unknown_version", {1: ["unknown/v2"]}, "unsupported_contract"),
        ("wrong_request", {11: [b"\x88" * 32]}, "digest_conflict"),
        ("wrong_package", {10: [b"\x88" * 32]}, "digest_conflict"),
        ("zero_revision", {14: []}, "invalid_argument"),
        ("unknown_phase", {3: [99]}, "invalid_argument"),
        ("unspecified_phase", {3: []}, "invalid_argument"),
        (
            "wrong_scope",
            {13: [message({1: [uuid(10)], 2: [uuid(19)], 8: ["fixture-contract"], 11: [2]})]},
            "invalid_argument",
        ),
        ("no_scope", {13: []}, "invalid_argument"),
        ("no_sources", {4: []}, "invalid_argument"),
        ("unrequested_source", {4: [uuid(30)]}, "invalid_argument"),
        ("duplicate_sources", {4: [uuid(1), uuid(1)]}, "invalid_argument"),
        ("no_evidence", {5: []}, "invalid_argument"),
        ("wrong_evidence_id", {5: [b"x" * 32]}, "invalid_argument"),
        ("no_mapping", {6: []}, "invalid_argument"),
        ("no_claim", {7: []}, "invalid_argument"),
        ("no_projection", {8: []}, "invalid_argument"),
        ("complete_with_failure", {9: [message({1: [13], 2: [7]})]}, "invalid_argument"),
        ("failed_without_reason", {3: [7]}, "invalid_argument"),
        ("unknown_failure", {3: [7], 9: [message({1: [13], 2: [99]})]}, "invalid_argument"),
        ("mismatched_failure_pair", {3: [7], 9: [message({1: [1], 2: [7]})]}, "invalid_argument"),
    ):
        add(name, complete | change, error)
    for name, change in (
        ("unresolved_complete", {6: [4]}),
        ("rejected_complete", {6: [3]}),
        ("unknown_mapping_version", {1: ["unknown/v2"]}),
        ("missing_hypothesis", {5: []}),
        ("missing_mapping_event", {10: []}),
        ("unrequested_review", {9: [uuid(90)]}),
        ("missing_review", {9: []}),
        ("missing_mapping_source", {8: []}),
        ("invalid_reversal", {11: [b"x"]}),
        ("self_reversal", {11: mapping[10]}),
    ):
        add(name, complete | {6: [message(mapping | change)]}, "invalid_argument")
    for tag, name in ((5, "evidence"), (7, "claims"), (8, "projections")):
        add(name + "_256", complete | {tag: [uuid(i) for i in range(1000, 1256)]})
        add(
            name + "_257",
            complete | {tag: [uuid(i) for i in range(1000, 1257)]},
            "invalid_argument",
        )
    good = sealed(complete)
    invalid_scope = message({1: [uuid(10)], 2: [uuid(11)], 8: ["fixture-contract"], 11: [99]})
    cases.append(
        {
            "name": "matching_invalid_scope",
            "wire_hex": sealed(complete | {13: [invalid_scope]}).hex(),
            "scope_wire_hex": invalid_scope.hex(),
            "error": "invalid_argument",
        }
    )
    cases.extend(
        [
            {
                "name": "tampered_hash",
                "wire_hex": message(complete | {12: [b"\x00" * 32]}).hex(),
                "error": "digest_conflict",
            },
            {
                "name": "unknown_critical",
                "wire_hex": (good + field(100, 1)).hex(),
                "error": "invalid_argument",
            },
            {
                "name": "duplicate_version",
                "wire_hex": (field(1, complete[1][0]) + good).hex(),
                "error": "invalid_argument",
            },
        ]
    )
    if verified:
        add(
            "inner_v1_request_digest",
            complete
            | {
                11: [
                    hashlib.sha256(
                        b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V1\0" + message(inner)
                    ).digest()
                ]
            },
            "digest_conflict",
        )
        add(
            "v1_receipt_version",
            complete | {1: ["engram.homewalk-import/v1"]},
            "unsupported_contract",
        )
        cases.append(
            {
                "name": "v1_receipt_domain",
                "wire_hex": message(
                    complete | {12: [hashlib.sha256(DOMAIN + message(complete)).digest()]}
                ).hex(),
                "error": "digest_conflict",
            }
        )
        cases.append(
            {
                "name": "different_outer_assessment",
                "wire_hex": good.hex(),
                "request_wire_hex": message(verified_import() | {5: [uuid(11)]}).hex(),
                "error": "digest_conflict",
            }
        )
    return {
        "format": f"engram.homewalk-response-fixtures/v{2 if verified else 1}",
        "provenance": "SYNTHETIC independent wire writer; not durable import or Homewalk acceptance",
        "request_wire_hex": request["wire_hex"],
        "scope_wire_hex": scope.hex(),
        "cases": cases,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--verified", action="store_true")
    args = parser.parse_args()
    document = responses(args.verified)
    output = OUTPUT.with_name("verified-responses.json") if args.verified else OUTPUT
    if args.write:
        output.write_text(json.dumps(document, indent=2) + "\n")
    elif json.loads(output.read_text()) != document:
        raise SystemExit("C-02 response fixture content drift")
    print(f"C-02 response fixture check passed: {len(document['cases'])} cases")

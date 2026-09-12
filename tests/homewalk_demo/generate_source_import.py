"""Independent synthetic source-import wires; no generated messages or receiver."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import field, message, uuid
from generate_ingest import verification

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/source-import.json"
VERSION = "engram.homewalk-source-import/v1"
REQUEST_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_REQUEST\0V1\0"
RECEIPT_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V1\0"


def request():
    return {
        1: [VERSION],
        2: ["hw:v2:session:synthetic-home"],
        3: [b"\x01" * 32],
        4: [b"\x02" * 32],
        5: [uuid(index) for index in (1, 3, *range(11, 21))],
        6: [message({1: [uuid(1)], 2: [0]})],
        7: [1],
        8: [uuid(3)],
    }


def assertion():
    return verification() | {
        1: ["engram.homewalk-source-verification/v2"],
        2: ["homewalk-aa9aad6-native-verification/v1"],
    }


def scope():
    return message({1: [uuid(100)], 2: [uuid(101)], 8: ["source-import-fixture"], 11: [2]})


def sealed_receipt(fields):
    unsigned = message(fields | {12: []})
    return message(fields | {12: [hashlib.sha256(RECEIPT_DOMAIN + unsigned).digest()]})


def fixtures():
    base = request()
    request_wire = message(base)
    request_hash = hashlib.sha256(REQUEST_DOMAIN + request_wire).digest()
    requests = []

    def add_request(name, fields, error=None):
        wire = fields if isinstance(fields, bytes) else message(fields)
        requests.append(
            {
                "name": name,
                "wire_hex": wire.hex(),
                "error": error,
                "request_sha256": hashlib.sha256(REQUEST_DOMAIN + wire).hexdigest(),
            }
        )

    add_request("golden", base)
    add_request("maximum_revision", base | {7: [2**64 - 1]})
    for tag in base:
        add_request(
            f"missing_{tag}",
            base | {tag: []},
            "unsupported_contract" if tag == 1 else "invalid_argument",
        )
    for name, fields, error in (
        ("old_version", base | {1: ["engram.homewalk-import/v1"]}, "unsupported_contract"),
        ("short_archive", base | {3: [b"x"]}, "invalid_argument"),
        ("short_manifest", base | {4: [b"x"]}, "invalid_argument"),
        ("zero_revision", base | {7: [0]}, "invalid_argument"),
        ("overflow_revision", base | {7: [2**64]}, "invalid_argument"),
        ("control_session", base | {2: ["private\x85session"]}, "invalid_argument"),
        ("long_session", base | {2: ["é" * 129]}, "invalid_argument"),
        ("bad_verification_id", base | {8: [b"x" * 16]}, "invalid_argument"),
        ("unlisted_verification", base | {8: [uuid(30)]}, "invalid_argument"),
        ("duplicate_event", base | {5: base[5] + base[5][-1:]}, "invalid_argument"),
        ("unordered_events", base | {5: base[5][::-1]}, "invalid_argument"),
        ("unlisted_selection", base | {6: [message({1: [uuid(30)], 2: [0]})]}, "invalid_argument"),
        ("missing_ordinal", base | {6: [message({1: [uuid(1)]})]}, "invalid_argument"),
        ("high_ordinal", base | {6: [message({1: [uuid(1)], 2: [256]})]}, "invalid_argument"),
        ("duplicate_selection", base | {6: base[6] * 2}, "invalid_argument"),
        ("unknown", request_wire + field(100, 1), "invalid_argument"),
        ("duplicate_version", field(1, VERSION) + request_wire, "invalid_argument"),
        ("truncated", request_wire[:-1], "invalid_argument"),
    ):
        add_request(name, fields, error)

    assertions = []
    for name, command, source, error in (
        ("golden", base, assertion(), None),
        ("old_profile", base, verification(), "unsupported_contract"),
        ("extra_source", base | {5: base[5] + [uuid(30)]}, assertion(), "digest_conflict"),
        ("missing_document", base | {5: base[5][:-1]}, assertion(), "digest_conflict"),
        ("wrong_session", base | {2: ["another-session"]}, assertion(), "digest_conflict"),
        ("wrong_revision", base | {7: [2]}, assertion(), "digest_conflict"),
        (
            "manifest_self_is_not_file_hash",
            base | {4: assertion()[9]},
            assertion(),
            "digest_conflict",
        ),
        (
            "wrong_ordinal",
            base | {6: [message({1: [uuid(1)], 2: [1]})]},
            assertion(),
            "digest_conflict",
        ),
    ):
        assertions.append(
            {
                "name": name,
                "request_hex": message(command).hex(),
                "wire_hex": message(source).hex(),
                "error": error,
            }
        )

    receipt = {
        1: [VERSION],
        2: [uuid(200)],
        3: [3],
        4: base[5],
        5: [uuid(210), uuid(211)],
        10: base[3],
        11: [request_hash],
        13: [scope()],
        14: [1],
    }
    receipts = []
    for name, fields, error in (
        ("source_verified", receipt, None),
        ("started", receipt | {3: [1], 4: [], 5: []}, None),
        ("pending", receipt | {3: [2], 5: [], 9: [message({1: [13], 2: [7], 3: [1]})]}, None),
        ("semantic_phase_4", receipt | {3: [4]}, "invalid_argument"),
        ("complete_phase_5", receipt | {3: [5]}, "invalid_argument"),
        ("no_phase", receipt | {3: []}, "invalid_argument"),
        ("missing_accepted", receipt | {4: base[5][:-1]}, "invalid_argument"),
        ("missing_verified", receipt | {5: []}, "invalid_argument"),
        ("unknown_accepted", receipt | {4: base[5] + [uuid(30)]}, "invalid_argument"),
        ("duplicate_verified", receipt | {5: [uuid(210), uuid(210)]}, "invalid_argument"),
        (
            "wrong_scope",
            receipt
            | {
                13: [
                    message({1: [uuid(99)], 2: [uuid(101)], 8: ["source-import-fixture"], 11: [2]})
                ]
            },
            "invalid_argument",
        ),
        ("wrong_request", receipt | {11: [b"x" * 32]}, "digest_conflict"),
        ("wrong_archive", receipt | {10: [b"x" * 32]}, "digest_conflict"),
        ("zero_receipt_revision", receipt | {14: [0]}, "invalid_argument"),
        (
            "source_verified_failure",
            receipt | {9: [message({1: [13], 2: [7], 3: [1]})]},
            "invalid_argument",
        ),
        ("reserved_mapping_field", receipt | {6: [b"x"]}, "invalid_argument"),
        ("reserved_claim_field", receipt | {7: [uuid(250)]}, "invalid_argument"),
        ("reserved_projection_field", receipt | {8: [uuid(251)]}, "invalid_argument"),
    ):
        receipts.append({"name": name, "wire_hex": sealed_receipt(fields).hex(), "error": error})
    return {
        "provenance": "SYNTHETIC_INDEPENDENT_PROTOBUF_WRITER_NOT_PRODUCER_ACCEPTANCE",
        "contract_version": VERSION,
        "request_hex": request_wire.hex(),
        "scope_hex": scope().hex(),
        "requests": requests,
        "assertions": assertions,
        "receipts": receipts,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    encoded = json.dumps(fixtures(), indent=2) + "\n"
    if args.check:
        if OUTPUT.read_text() != encoded:
            raise SystemExit("source-import fixture drift")
    else:
        OUTPUT.write_text(encoded)

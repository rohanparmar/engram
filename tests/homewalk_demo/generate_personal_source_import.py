"""Independent personal source-only wire; synthetic, without receiver/generated code."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import message, uuid
from generate_ingest import verification
from generate_source_import import request, scope

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "specs/homewalk-demo/v1/fixtures/personal-source-import.json"
)
VERSION = "engram.homewalk-source-import/v2"
REQUEST_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_REQUEST\0V2\0"
RECEIPT_DOMAIN = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V2\0"


def fixtures():
    roles = (1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13)
    command = request() | {
        1: [VERSION],
        5: [uuid(index) for index in (1, 3, *(10 + role for role in roles))],
    }
    wire = message(command)
    digest = hashlib.sha256(REQUEST_DOMAIN + wire).digest()
    source = verification() | {
        1: ["engram.homewalk-source-verification/v5"],
        2: ["homewalk-3def75f-personal-verification/v1"],
        8: [
            message(
                {
                    1: [role],
                    2: [message({1: [uuid(10 + role)], 2: [0]})],
                    3: [bytes([role]) * 32],
                    4: [100 + role],
                }
            )
            for role in roles
        ],
    }
    receipt = {
        1: [VERSION],
        2: [uuid(200)],
        3: [3],
        4: command[5],
        5: [uuid(210), uuid(211)],
        10: command[3],
        11: [digest],
        13: [scope()],
        14: [1],
    }
    receipt[12] = [hashlib.sha256(RECEIPT_DOMAIN + message(receipt)).digest()]
    return {
        "evidence_class": "ENGRAM_SYNTHETIC_WIRE_ONLY",
        "request_hex": wire.hex(),
        "request_sha256": digest.hex(),
        "assertion_hex": message(source).hex(),
        "receipt_hex": message(receipt).hex(),
        "scope_hex": scope().hex(),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    rendered = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(rendered)
    elif OUTPUT.read_text() != rendered:
        raise SystemExit("personal source-import corpus drift")

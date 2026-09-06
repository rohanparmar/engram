"""Independent synthetic closed source assertions; no generated codec imports."""

import argparse
import json
from pathlib import Path

from generate_fixtures import message, uuid

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/review-inputs.json"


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


def corpus():
    return {
        "status": "SYNTHETIC_SHAPE_NOT_SOURCE_AUTHORITY_OR_QUALIFICATION",
        "cases": [
            {
                "name": "observed_subject",
                "kind": "declaration",
                "wire_hex": message(declaration()).hex(),
            }
        ],
    }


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

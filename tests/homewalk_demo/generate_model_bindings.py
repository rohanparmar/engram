#!/usr/bin/env python3
"""Independent synthetic Draft wire vectors, not a model or registrar fixture."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import field, message, uuid

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/model-bindings.json"


def fixtures():
    manifest = {
        1: [uuid(1)],
        2: ["synthetic-v1"],
        3: ["synthetic-test-only"],
        4: [bytes([2])],
        5: ["image"],
        9: ["recorded-fixture"],
        10: [1],
        11: [bytes([2])],
        13: ["NOASSERTION-fixture"],
        14: ["fixture:non-executable"],
        15: ["proposer"],
        16: [bytes([7]) * 32],
    }
    outer = {1: ["engram.homewalk-model-binding/v1"], 2: [message(manifest)], 3: [uuid(2)]}
    wire = message(outer)
    cases = [
        {
            "name": "golden",
            "wire_hex": wire.hex(),
            "error": None,
            "manifest_wire_sha256": hashlib.sha256(message(manifest)).hexdigest(),
        }
    ]

    def add(name, wire, error="invalid_argument"):
        cases.append({"name": name, "wire_hex": wire.hex(), "error": error})

    add("unsupported_version", message(outer | {1: ["unknown/v2"]}), "unsupported_contract")
    add("unknown_outer", wire + field(100, 1))
    add("duplicate_version", field(1, outer[1][0]) + wire)
    add("unknown_model_actor", message(outer | {3: [bytes(16)]}))
    for name, changed in (
        ("missing_capability", {4: []}),
        ("unknown_capability", {4: [bytes([99])]}),
        ("repeated_capability", {4: [bytes([2, 2])]}),
        ("non_proposer_role", {15: ["belief_writer"]}),
        ("hidden_struct", {6: [b""]}),
        ("calibration_assertion", {12: [b""]}),
        ("invalid_version", {2: ["not a proposer token"]}),
        ("unknown_manifest_field", {17: [1]}),
        ("unknown_privacy", {11: [bytes([99])]}),
        ("duplicate_modality", {5: ["image", "image"]}),
        ("oversized_metadata", {14: ["x" * 257]}),
        ("wrong_model_hash", {16: [bytes(31)]}),
    ):
        add(name, message(outer | {2: [message(manifest | changed)]}))
    return {
        "profile": "engram.homewalk-model-binding/v1",
        "source": "independent synthetic byte writer; no model qualification",
        "cases": cases,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("model-binding vector drift")
    print(f"model-binding vectors verified: {len(fixtures()['cases'])} cases")

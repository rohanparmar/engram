#!/usr/bin/env python3
"""Engram-authored synthetic spatial vectors; Python stdlib hash oracle only."""

import argparse
import copy
import hashlib
import json
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-observations.json"
SITE = "abababababababababababababababab"


def identifier(kind, value):
    return f"hw:v2:{kind}:{SITE}:{value:032x}"


def anchor_document():
    frame = identifier("frame", 101)
    graph = identifier("artifact", 102)
    return {
        "schema_version": "1.0.0",
        "artifact_type": "AR_ANCHOR",
        "artifact_id": identifier("artifact", 103),
        "source_artifact_id": identifier("artifact", 104),
        "session_id": identifier("session", 105),
        "captured_at_session_ns": 6,
        "transform_graph": {
            "artifact_id": graph,
            "graph_id": graph,
            "graph_revision": 3,
            "content_sha256": "12" * 32,
            "canonical_frame_id": identifier("frame", 106),
        },
        "source_content_sha256": "34" * 32,
        "parent_lineage_sha256": ["12" * 32, "34" * 32],
        "privacy_label": "INTERNAL",
        "applicability": "APPLICABLE",
        "degraded_state": None,
        "limits": {"max_anchors": 65536},
        "anchors": [
            {
                "anchor_id": "engram-fixture-plane-a",
                "kind": "PLANE",
                "source_frame_id": frame,
                "transform_ref": {
                    "graph_id": graph,
                    "graph_revision": 3,
                    "source_frame_id": frame,
                    "target_frame_id": identifier("frame", 106),
                    "session_time_ns": 6,
                },
                "source_from_item": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1],
                "extent_m": [1, 2, 0.05],
                "observed_at_session_ns": 2,
                "last_updated_session_ns": 5,
                "valid_until_session_ns": 9,
                "tracking_state": "TRACKING",
                "confidence": 0.875,
                "classification": {
                    "source": "APPLE_ARKIT",
                    "label": "synthetic-plane",
                    "confidence": 0.875,
                    "semantic_role": "SOURCE_OBSERVATION",
                },
            }
        ],
    }


def vector(name, document):
    material = json.dumps(document, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
    document["artifact_sha256"] = hashlib.sha256(material).hexdigest()
    raw = json.dumps(document, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    return {
        "name": name,
        "raw_json": raw,
        "raw_sha256": hashlib.sha256(raw.encode()).hexdigest(),
        "artifact_sha256": document["artifact_sha256"],
        "anchor_ids": [anchor["anchor_id"] for anchor in document["anchors"]],
    }


def signed_zero_vectors():
    document = anchor_document()
    document["anchors"][0]["classification"]["label"] = (
        'literal -0; quote "-0"; slash \\-0; café 🫖'
    )
    raw = json.dumps(document, indent=2, ensure_ascii=False)
    result = []
    cases = [
        (token, raw.replace('"confidence": 0.875', f'"confidence": {token}', 1))
        for token in ["-0", "-0.0", "-0e0", "-0E+0", "-0e-0"]
    ]
    cases += [
        ("only-string-minus-zero", raw),
        (
            "unicode-escaped-minus-zero",
            json.dumps(document).replace('"confidence": 0.875', '"confidence": -0', 1),
        ),
        (
            "integer-field-minus-zero",
            raw.replace('"observed_at_session_ns": 2', '"observed_at_session_ns": -0', 1),
        ),
        (
            "matrix-inner-minus-zero",
            raw.replace("[\n        1,\n        0,", "[\n        1,\n        -0,", 1),
        ),
    ]
    for name, changed in cases:
        material = json.loads(changed)
        digest = hashlib.sha256(
            json.dumps(material, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        ).hexdigest()
        wire = changed[:-1] + f', "artifact_sha256": "{digest}"}}\n'
        result.append(
            {
                "name": name,
                "raw_json": wire,
                "raw_sha256": hashlib.sha256(wire.encode()).hexdigest(),
                "artifact_sha256": digest,
            }
        )
    return result


def collection_boundaries():
    result = []
    cases = [("anchors", count, 1) for count in [0, 1, 65536, 65537]]
    cases += [("lineage", 1, count) for count in [0, 1, 128, 129]]
    for family, anchors, lineage in cases:
        document = anchor_document()
        source = document["anchors"][0]
        document["anchors"] = [
            source | {"anchor_id": f"engram-boundary-{index}"} for index in range(anchors)
        ]
        document["parent_lineage_sha256"] = [f"{index:064x}" for index in range(lineage)]
        material = json.dumps(
            document, sort_keys=True, separators=(",", ":"), allow_nan=False
        ).encode()
        digest = hashlib.sha256(material).hexdigest()
        document["artifact_sha256"] = digest
        raw = json.dumps(document, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        result.append(
            {
                "name": f"{family}-{anchors if family == 'anchors' else lineage}",
                "anchors": anchors,
                "lineage": lineage,
                "artifact_sha256": digest,
                "raw_sha256": hashlib.sha256(raw).hexdigest(),
                "raw_bytes": len(raw),
            }
        )
    return result


def expected():
    ordinary = anchor_document()
    numbers = copy.deepcopy(ordinary)
    item = numbers["anchors"][0]
    item["source_from_item"][3] = -0.0
    item["source_from_item"][7] = 1e-6
    item["source_from_item"][11] = 1e5
    item["extent_m"] = [1.0, 0.3, 1e-7]
    item["classification"]["label"] = "café 🫖\u007f"
    item["confidence"] = 0.84551240822557006
    limits = copy.deepcopy(ordinary)
    limits["captured_at_session_ns"] = 9223372036854775000
    limits["transform_graph"]["graph_revision"] = 18446744073709550000
    item = limits["anchors"][0]
    item["transform_ref"]["graph_revision"] = 18446744073709550000
    item["transform_ref"]["session_time_ns"] = 9223372036854775000
    item["valid_until_session_ns"] = 9223372036854775000
    floats = copy.deepcopy(ordinary)
    samples = random.Random(27)
    floats["anchors"] = []
    for index in range(128):
        item = copy.deepcopy(ordinary["anchors"][0])
        item["anchor_id"] = f"engram-fixture-plane-{index}"
        item["confidence"] = samples.random()
        item["classification"]["confidence"] = samples.random()
        floats["anchors"].append(item)
    kinds = copy.deepcopy(ordinary)
    kinds["applicability"] = "DEGRADED"
    kinds["degraded_state"] = "synthetic tracking fixture"
    kinds["anchors"] = []
    for index, kind in enumerate(["PLANE", "IMAGE", "OBJECT", "BODY", "WORLD_MAP", "UNKNOWN"]):
        item = copy.deepcopy(ordinary["anchors"][0])
        item["anchor_id"] = f"engram-kind-fixture-{index}"
        item["kind"] = kind
        kinds["anchors"].append(item)
    minimized = copy.deepcopy(ordinary)
    minimized["anchors"][0]["confidence"] = 0.9570470026580679
    integral = copy.deepcopy(ordinary)
    integral["captured_at_session_ns"] = 6.0
    integral["transform_graph"]["graph_revision"] = 3.0
    integral["limits"]["max_anchors"] = 65536.0
    item = integral["anchors"][0]
    for field in ["observed_at_session_ns", "last_updated_session_ns", "valid_until_session_ns"]:
        item[field] = float(item[field])
    item["transform_ref"]["graph_revision"] = 3.0
    item["transform_ref"]["session_time_ns"] = 6.0
    return {
        "provenance": "Engram-authored synthetic data; no captured or copied Homewalk data",
        "native_source_revision": "fceb11b0879f276d4a7094dfaada74a9c7df1810",
        "signed_zero_vectors": signed_zero_vectors(),
        "collection_boundaries": collection_boundaries(),
        "vectors": [
            vector("ordinary", ordinary),
            vector("numeric-unicode", numbers),
            vector("integer-limits", limits),
            vector("float-roundtrip", floats),
            vector("native-kinds", kinds),
            vector("minimized-decimal", minimized),
            vector("integral-float-encoding", integral),
        ],
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    document = expected()
    wire = json.dumps(document, indent=2, ensure_ascii=False) + "\n"
    if args.write:
        OUTPUT.write_text(wire)
    elif json.loads(OUTPUT.read_text()) != document:
        raise SystemExit("native observation fixture drift")
    print("native observation Python oracle: 7 base, 9 signed-zero, 8 collection vectors")

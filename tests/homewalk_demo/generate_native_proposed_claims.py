"""Independent unqualified native Claim profile and framed-ID compatibility vectors.

Only synthetic bytes and Python's standard library; no Rust/generated messages.
Existing native archives, original selectors and fixture files are not rewritten.
"""

import argparse
import hashlib
import json
from pathlib import Path
from uuid import UUID

from generate_fixtures import message, uuid

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-proposed-claims.json"


def native_id(number):
    return UUID(f"01989abc-0000-7000-8000-{number:012x}").bytes


def framed_id(domain, source, fields):
    preimage = domain + b"".join(len(field).to_bytes(8, "big") + field for field in fields)
    digest = hashlib.sha256(preimage).digest()
    value = (
        source[:6]
        + bytes((0x70 | (digest[0] & 15), digest[1], 0x80 | (digest[2] & 63)))
        + digest[3:10]
    )
    return str(UUID(bytes=value)), preimage.hex()


def fixtures():
    base = json.loads((OUTPUT.parent / "native-mapping.json").read_text())
    context = json.loads(base["source_profile_utf8"])
    profile = json.dumps(
        {
            "contract_version": "engram.native-proposed-normal-location/v1",
            "status": "LOCAL_UNQUALIFIED",
            "predicate": "normal_location",
            "subject_type": "OBJECT_INSTANCE",
            "value_type": "PLACE",
            "source_role": "MODEL",
            "evidence_relation": "DERIVED_FROM",
            "world_profile_sha256": hashlib.sha256(
                (ROOT / "config/demo/world-memory-profile.json").read_bytes()
            ).hexdigest(),
            "model_binding_event_id": str(UUID(bytes=native_id(0x92))),
        },
        sort_keys=True,
        separators=(",", ":"),
    )
    quality = message(
        {
            1: [7],
            2: [
                message(
                    {
                        1: ["engram.native-proposed-normal-location"],
                        2: ["1"],
                        3: [hashlib.sha256(profile.encode()).digest()],
                    }
                )
            ],
            3: [1],
        }
    )
    vectors = []
    for name, assessment, capture, candidate, subject in (
        ("first", uuid(5), uuid(1), "hw:candidate:mug", base["native_anchor_id"]),
        (
            "second",
            native_id(0xA2),
            native_id(0xA0),
            "synthetic-candidate-second-view",
            "engram-fixture-object-b",
        ),
    ):
        wire = message(
            {
                1: [candidate],
                2: [subject],
                3: ["normal_location"],
                5: [message({1: [native_id(0xB0)]})],
                6: [message({1: [message({1: [99], 2: [122]})]})],
                7: [message({1: [capture], 2: [0]})],
                10: [quality],
                12: [100],
            }
        )
        claim, preimage = framed_id(
            b"engram.native-proposed-claim/v1\0",
            assessment,
            [
                UUID(context["tenant_id"]).bytes,
                UUID(context["site_id"]).bytes,
                context["purpose"].encode(),
                context["producer_namespace"].encode(),
                assessment,
                hashlib.sha256(wire).digest(),
            ],
        )
        edge, edge_preimage = framed_id(
            b"engram.native-proposed-evidence-edge/v1\0",
            assessment,
            [UUID(claim).bytes, capture, (0).to_bytes(4, "big")],
        )
        vectors.append(
            {
                "name": name,
                "assessment_id": str(UUID(bytes=assessment)),
                "candidate_hex": wire.hex(),
                "candidate_sha256": hashlib.sha256(wire).hexdigest(),
                "claim_id": claim,
                "claim_preimage_hex": preimage,
                "edge_id": edge,
                "edge_preimage_hex": edge_preimage,
            }
        )
    return {
        "provenance": "SYNTHETIC_UNQUALIFIED_MODEL_PROPOSALS_NOT_TEACHING_OR_DEVICE_QUALIFICATION",
        "canonical_place_id": str(UUID(bytes=native_id(0xB0))),
        "proposed_confidence_ppm": 683219,
        "proposal_profile_utf8": profile,
        "vectors": vectors,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native proposed Claim fixture drift")
    print("Unqualified canonical PLACE profile and independent Claim/Edge IDs reproduced")

"""Two exact selectors of one synthetic MCAP root; no native bytes are changed."""

import argparse
import base64
import hashlib
import json
from pathlib import Path
from uuid import UUID

from generate_fixtures import message, uuid
from generate_native_material import assertion
from generate_native_proposed_claims import fixtures as proposal, framed_id, native_id

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "specs/homewalk-demo/v1/fixtures/native-proposed-multiselector.json"
)


def fixtures():
    base_path = OUTPUT.with_name("native-mapping.json")
    base = json.loads(base_path.read_bytes())
    overlay = proposal()
    fields, selected = assertion(base["material"])
    descriptor = json.loads(base["installation"]["descriptor_utf8"])
    for field, name in ((3, "verifier_artifact"), (20, "export_policy")):
        ref = descriptor[name]
        fields[field] = [
            message(
                {1: [ref["name"]], 2: [ref["version"]], 3: [bytes.fromhex(ref["content_sha256"])]}
            )
        ]
    index = json.loads(base64.b64decode(base["material"]["documents"][2]["base64"]))
    entry = next(
        e for e in index["entries"] if e["path"] == base["material"]["member_paths"]["evidence"]
    )
    extra = native_id(0xC0)
    fields[18].append(
        message(
            {
                1: [message({1: [extra], 2: [0]})],
                2: [entry["artifact_id"]],
                3: [hashlib.sha256(selected).digest()],
                4: [len(selected)],
            }
        )
    )
    assertion_wire = message(fields)
    context = json.loads(base["source_profile_utf8"])
    profile_hash = hashlib.sha256(overlay["proposal_profile_utf8"].encode()).digest()
    candidate = message(
        {
            1: ["hw:candidate:mug"],
            2: [base["native_anchor_id"]],
            3: ["normal_location"],
            5: [message({1: [native_id(0xB0)]})],
            6: [message({1: [message({1: [99], 2: [122]})]})],
            7: [message({1: [capture], 2: [0]}) for capture in (uuid(1), extra)],
            10: [
                message(
                    {
                        1: [7],
                        2: [
                            message(
                                {
                                    1: ["engram.native-proposed-normal-location"],
                                    2: ["1"],
                                    3: [profile_hash],
                                }
                            )
                        ],
                        3: [1],
                    }
                )
            ],
            12: [100],
        }
    )
    claim, preimage = framed_id(
        b"engram.native-proposed-claim/v1\0",
        uuid(5),
        [
            UUID(context["tenant_id"]).bytes,
            UUID(context["site_id"]).bytes,
            context["purpose"].encode(),
            context["producer_namespace"].encode(),
            uuid(5),
            hashlib.sha256(candidate).digest(),
        ],
    )
    edges = []
    for capture in (uuid(1), extra):
        edge, edge_preimage = framed_id(
            b"engram.native-proposed-evidence-edge/v1\0",
            uuid(5),
            [UUID(claim).bytes, capture, (0).to_bytes(4, "big")],
        )
        edges.append(
            {
                "event_id": str(UUID(bytes=capture)),
                "ordinal": 0,
                "edge_id": edge,
                "preimage_hex": edge_preimage,
            }
        )
    terms = {
        "assertion": len(assertion_wire),
        "consent_corpus": len(base["material"]["consent_corpus_utf8"].encode()),
        "native_documents": sum(
            len(base64.b64decode(d["base64"])) for d in base["material"]["documents"]
        ),
        "native_selected_members": 2 * len(selected),
        "native_selected_mcap_catalog_reads": 2 * len(selected),
        "mapping_ancillary_document": len(base64.b64decode(base["ancillary_ar_base64"])),
        "identity_parent_mcap_read": len(selected),
        "extra_claim_mcap_read": len(selected),
    }
    return {
        "provenance": "SYNTHETIC_TWO_SELECTORS_ONE_EVIDENCE_ROOT_NOT_INDEPENDENT_QUALIFICATION",
        "source_fixture_sha256": hashlib.sha256(base_path.read_bytes()).hexdigest(),
        "assertion_hex": assertion_wire.hex(),
        "selected_frame": 0,
        "selected_frames": {str(UUID(bytes=extra)): 1},
        "vectors": [
            {
                "name": "two-selectors",
                "assessment_id": str(UUID(bytes=uuid(5))),
                "candidate_hex": candidate.hex(),
                "candidate_sha256": hashlib.sha256(candidate).hexdigest(),
                "claim_id": claim,
                "claim_preimage_hex": preimage,
                "edges": edges,
            }
        ],
        "budget_terms": terms,
        "exact_max_input_bytes": sum(terms.values()),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native multi-selector fixture drift")
    print(
        "Two exact selectors retain one original artifact/root and independent ID/read-budget vectors"
    )

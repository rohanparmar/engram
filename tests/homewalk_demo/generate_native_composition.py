"""Engram-authored synthetic composition; never native execution/authority."""

import argparse
import base64
import copy
import hashlib
import json
from pathlib import Path
import runpy

import generate_native_consent as consent
import generate_native_manifest as manifest
import generate_native_observations as observations
from generate_native_access_receipts import rehash
from generate_native_archive import archive, fixed_literals
from generate_native_index_vectors import canonical, seal
from generate_native_seal import receipts
from generate_native_tree import KINDS, PREFIXES, PROFILES, case, digest, leaf_fields, rebuild, root

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-composition.json"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def rescope(value, site):
    if isinstance(value, dict):
        return {k: rescope(v, site) for k, v in value.items()}
    if isinstance(value, list):
        return [rescope(v, site) for v in value]
    if isinstance(value, str) and value.startswith("hw:v2:"):
        parts = value.split(":")
        parts[4 if parts[2] == "site" else 3] = site
        return ":".join(parts)
    return value


def build(site="1" * 32, *, consent_inputs=None, duplicate_stream_artifact=True):
    # The receiver fixture supplies actual synthetic attestation/delegation
    # identities before the package is built and coverage is signed. Preserve
    # those inputs; default vectors retain their original historical bytes.
    original = (
        rescope(consent.vectors(), site)
        if consent_inputs is None
        else copy.deepcopy(consent_inputs)
    )
    corpus, request = original["corpus"], original["request"]
    if consent_inputs is None:
        consent.rebind(corpus)
    verdict, access = consent.oracle_decision(corpus, request)
    assert verdict == "CONSISTENT"
    session_id = request["session_id"]
    source = runpy.run_path(str(ROOT / "adapters/mcap/fixtures/generate_synthetic_fixture.py"))
    mcap, facts = source["build_fixture"]()
    expected_mcap = json.loads(
        (ROOT / "adapters/mcap/fixtures/synthetic-two-channel.expected.json").read_text()
    )
    assert sha(mcap) == expected_mcap["artifact"]["sha256"]
    value = rescope(manifest.document(), site)
    value.update(session_id=session_id, participant_ids=request["participant_ids"])
    privacy = value["privacy"]
    privacy.update(
        resource_id=session_id,
        subject_ids=request["participant_ids"],
        tenant_id=request["tenant_id"],
        privacy_label="RESTRICTED",
        allowed_purposes=["CAPTURE", "EXPORT", "RECONSTRUCTION"],
        consent={
            "state": "GRANTED",
            "receipt_sha256": corpus["consents"][0]["operation_receipt_sha256"],
            "decided_at_utc": "2026-01-01T00:00:00Z",
        },
    )
    privacy["retention"] = corpus["consents"][0]["retention"].copy()
    # This existing policy-neutral MCAP is not relabeled as an IMU payload.
    value["streams"][0]["artifact_id"] = None
    evidence = value["artifacts"][0]
    evidence.update(
        sha256=sha(mcap), size_bytes=len(mcap), privacy_label="RESTRICTED", stream_id=None
    )
    anchor = rescope(observations.anchor_document(), site)
    anchor.update(
        session_id=session_id,
        source_artifact_id=evidence["artifact_id"],
        source_content_sha256=sha(mcap),
        privacy_label="RESTRICTED",
    )
    anchor["parent_lineage_sha256"] = sorted(
        [anchor["transform_graph"]["content_sha256"], sha(mcap)]
    )
    anchor_vector = observations.vector("synthetic-composition-anchor", anchor)
    anchor_raw = anchor_vector["raw_json"].encode()
    manifest.seal(value)
    manifest_raw = (
        json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    ).encode()
    validation = manifest.receipt(value, manifest_raw.decode(), "manifest/session.json")
    exported = rehash(
        {
            "schema_version": "1.0.0",
            "label_sha256": sha(manifest.canonical(privacy)),
            "operation": "EXPORT",
            "purpose": request["purpose"],
            "tenant_id": request["tenant_id"],
            "site_id": request["site_id"],
            "evaluated_at_utc": request["commit_at_utc"],
            "authorized": True,
            "decision_code": "AUTHORIZED",
        }
    )
    tree_template = case(PROFILES[0], "RESTRICTED")
    projection = json.loads(tree_template["projection_utf8"])
    build_request = projection["build_request"]
    build_request.update(
        session_id=session_id, parent_receipt_sha256=value["parent_receipt_sha256"]
    )
    index = json.loads(tree_template["index_utf8"])
    index.update(
        session_id=session_id,
        session_manifest_sha256=sha(manifest_raw),
        parent_receipt_sha256=value["parent_receipt_sha256"],
        entries=[],
    )
    members = {}

    def member(kind, raw, artifact_id=None):
        h = sha(raw)
        path = {
            "SESSION_MANIFEST": "manifest/session.json",
            "EVIDENCE_LOG": f"evidence/streams/{h}.mcap",
            "CLOCK_MAPPING": f"clocks/{h}.json",
            "ARTIFACT": f"artifacts/sha256/{h[:2]}/{h}",
            "RECEIPT": f"receipts/{h}.json",
        }[kind]
        metadata = kind in ("SESSION_MANIFEST", "CLOCK_MAPPING", "RECEIPT")
        members[path] = raw
        index["entries"].append(
            {
                "path": path,
                "kind": kind,
                "content_sha256": h,
                "uncompressed_size_bytes": len(raw),
                "stored_size_bytes": len(fixed_literals(raw) if metadata else raw),
                "compression": "DEFLATE_FIXED_V1" if metadata else "STORE",
                "artifact_id": artifact_id,
                "media_type": "application/x-mcap"
                if kind == "EVIDENCE_LOG"
                else "application/json",
                "parent_sha256": [],
                "privacy_label": "RESTRICTED",
                "applicability": "APPLICABLE",
                "degraded_state": None,
            }
        )
        return path

    manifest_path = member("SESSION_MANIFEST", manifest_raw)
    stream_path = member("EVIDENCE_LOG", mcap)
    evidence_path = stream_path
    # Retain the original synthetic fixture's duplicate for compatibility. The
    # native-shape regression has only EVIDENCE_LOG with its required null ID.
    if duplicate_stream_artifact:
        evidence_path = member("ARTIFACT", mcap, evidence["artifact_id"])
        index["entries"][-1]["media_type"] = "application/x-mcap"
    anchor_path = member("ARTIFACT", anchor_raw, anchor["artifact_id"])
    clock_path = member("CLOCK_MAPPING", manifest.canonical(value["clocks"][0]))
    first, second = facts["messages_file_order"][:2]
    selections = [
        (stream_path, first["record_offset"] + 31, len(bytes.fromhex(first["data_hex"]))),
        (stream_path, 0, len(mcap)),
        (stream_path, second["record_offset"] + 31, len(bytes.fromhex(second["data_hex"]))),
        (anchor_path, 0, len(anchor_raw)),
        (clock_path, 0, len(members[clock_path])),
        (manifest_path, 0, len(manifest_raw)),
    ]
    leaves, bindings = [], []

    def leaf(kind, logical, selection, binds=None):
        path, offset, length = selection
        raw = members[path][offset : offset + length]
        item = {
            "kind": kind,
            "logical_id": logical,
            "content_sha256": sha(raw),
            "length_bytes": length,
            "parent_sha256": [],
            "binds_content_root_sha256": binds,
            "privacy_label": "RESTRICTED",
            "applicability": "APPLICABLE",
            "degraded_state": None,
        }
        item["leaf_sha256"] = digest("leaf", leaf_fields(item, True))
        bindings.append(
            {
                "leaf_index": len(leaves),
                "member_path": path,
                "offset_bytes": offset,
                "length_bytes": length,
            }
        )
        leaves.append(item)

    for kind, logical, selection in zip(KINDS, PREFIXES, selections, strict=False):
        leaf(kind, logical, selection)
    content_root = root(leaves, "content-root")
    final_raw = canonical({"content_root_sha256": content_root, "status": "PASS"})
    final_path = member("RECEIPT", final_raw)
    leaf(KINDS[-1], PREFIXES[-1], (final_path, 0, len(final_raw)), content_root)
    tree, verified_tree = rebuild(build_request, leaves)
    index["entries"].sort(key=lambda entry: entry["path"])
    index_raw = canonical(seal(index))
    members["index/package-index.json"] = index_raw
    compression = {entry["path"]: entry["compression"] for entry in index["entries"]}
    paths = ["index/package-index.json"] + sorted(
        p for p in members if p != "index/package-index.json"
    )
    wire = archive(
        [
            (
                p,
                members[p],
                8 if p == "index/package-index.json" or compression[p] == "DEFLATE_FIXED_V1" else 0,
            )
            for p in paths
        ]
    )
    tree_raw = canonical(tree)
    projection.update(
        archive_sha256=sha(wire),
        hash_tree_exact_sha256=sha(tree_raw),
        leaf_bindings=bindings,
        native_receipt=verified_tree,
    )
    receipt_vector = receipts(
        {
            "archive_base64": base64.b64encode(wire).decode(),
            "index_utf8": index_raw.decode(),
            "members": {p: base64.b64encode(b).decode() for p, b in members.items()},
            "expected_root": tree["root_sha256"],
        }
    )
    docs = [
        ("ARCHIVE", wire),
        ("SESSION_MANIFEST", manifest_raw),
        ("PACKAGE_INDEX", index_raw),
        ("SEAL_RECEIPT", receipt_vector["seal_utf8"].encode()),
        ("PACKAGE_VERIFICATION_RECEIPT", receipt_vector["verification_utf8"].encode()),
        ("HASH_TREE", tree_raw),
        ("TREE_VERIFICATION_RECEIPT", canonical(projection)),
        ("MANIFEST_VALIDATION_RECEIPT", manifest.canonical(validation)),
        ("CONSENT_RECEIPT", consent.canonical(access)),
        ("EXPORT_RECEIPT", consent.canonical(exported)),
    ]
    return {
        "documents": [document(role, raw) for role, raw in docs],
        "consent_corpus_utf8": consent.canonical(corpus).decode(),
        "consent_request": request,
        "member_paths": {
            "anchor": anchor_path,
            "evidence": evidence_path,
            "stream": stream_path,
            "clock": clock_path,
            "final_receipt": final_path,
        },
        "expected": {
            "native_session_id": session_id,
            "anchor_artifact_id": anchor["artifact_id"],
            "anchor_id": anchor["anchors"][0]["anchor_id"],
            "anchor_self_sha256": anchor_vector["artifact_sha256"],
            "mcap_sha256": sha(mcap),
            "manifest_self_sha256": value["manifest_sha256"],
            "tree_root_sha256": tree["root_sha256"],
            "tree_self_sha256": tree["tree_sha256"],
            "manifest_receipt_sha256": validation["receipt_sha256"],
            "seal_receipt_sha256": receipt_vector["expected_seal"],
            "consent_receipt_sha256": access["operation_receipt_sha256"],
        },
    }


def document(role, raw):
    return {
        "role": role,
        "base64": base64.b64encode(raw).decode(),
        "exact_sha256": hashlib.sha256(raw).hexdigest(),
        "byte_count": len(raw),
    }


def fixtures():
    value = build()
    value.update(
        provenance="ENGRAM_AUTHORED_SYNTHETIC_CONSUMER_COMPOSITION_NOT_NATIVE_EXECUTION",
        native_revision="fceb11b0879f276d4a7094dfaada74a9c7df1810",
        other_scope=build("2" * 32),
    )
    return value


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native composition oracle drift")
    print("Synthetic native composition fixture generated; not native execution")

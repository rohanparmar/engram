"""New Engram-authored ancillary vectors; existing original fixture bytes stay intact."""

import argparse
import base64
import copy
import io
import json
from pathlib import Path
import zipfile

from generate_fixtures import message
from generate_native_composition import build, document, sha
from generate_native_material import assertion
from generate_native_archive import archive as encode_archive, fixed_literals
from generate_native_index_vectors import canonical, seal
from generate_native_observations import vector
from generate_native_seal import receipts
from generate_native_tree import digest, leaf_fields, rebuild, root

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "specs/homewalk-demo/v1/fixtures/native-observed-binding.json"
)


def repack(original, anchor_raw, change_index=None):
    """Rebuild complete native archive/tree/receipt inputs independently of Rust."""
    bundle = copy.deepcopy(original)
    docs = [base64.b64decode(d["base64"]) for d in bundle["documents"]]
    with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
        members = {p: archive.read(p) for p in archive.namelist()}
    index, tree, projection = (json.loads(docs[i]) for i in (2, 5, 6))
    old_anchor = bundle["member_paths"]["anchor"]
    digest_ar = sha(anchor_raw)
    anchor_path = f"artifacts/sha256/{digest_ar[:2]}/{digest_ar}"
    del members[old_anchor]
    members[anchor_path] = anchor_raw
    bundle["member_paths"]["anchor"] = anchor_path
    for binding in projection["leaf_bindings"]:
        if binding["member_path"] == old_anchor:
            binding.update(member_path=anchor_path, length_bytes=len(anchor_raw))
    for leaf, binding in zip(tree["leaves"][:-1], projection["leaf_bindings"][:-1], strict=True):
        start, length = binding["offset_bytes"], binding["length_bytes"]
        leaf.update(
            content_sha256=sha(members[binding["member_path"]][start : start + length]),
            length_bytes=length,
        )
        leaf["leaf_sha256"] = digest("leaf", leaf_fields(leaf, True))
    content_root = root(tree["leaves"][:-1], "content-root")
    final_raw = canonical({"content_root_sha256": content_root, "status": "PASS"})
    final_path = f"receipts/{sha(final_raw)}.json"
    old_final = projection["leaf_bindings"][-1]["member_path"]
    del members[old_final]
    members[final_path] = final_raw
    projection["leaf_bindings"][-1].update(member_path=final_path, length_bytes=len(final_raw))
    tree["leaves"][-1].update(
        content_sha256=sha(final_raw),
        length_bytes=len(final_raw),
        binds_content_root_sha256=content_root,
    )
    tree, tree_receipt = rebuild(projection["build_request"], tree["leaves"])
    for entry in index["entries"]:
        if entry["path"] == old_anchor:
            entry["path"] = anchor_path
        elif entry["path"] == old_final:
            entry["path"] = final_path
        raw = members[entry["path"]]
        entry.update(
            content_sha256=sha(raw),
            uncompressed_size_bytes=len(raw),
            stored_size_bytes=len(
                fixed_literals(raw) if entry["compression"] == "DEFLATE_FIXED_V1" else raw
            ),
        )
    if change_index is not None:
        change_index(index, members, anchor_path)
    projection["build_request"]["privacy_label"] = index["privacy_label"]
    tree, tree_receipt = rebuild(projection["build_request"], tree["leaves"])
    index["entries"].sort(key=lambda e: e["path"])
    index_raw = canonical(seal(index))
    members["index/package-index.json"] = index_raw
    compression = {e["path"]: e["compression"] for e in index["entries"]}
    paths = ["index/package-index.json"] + sorted(
        p for p in members if p != "index/package-index.json"
    )
    archive_raw = encode_archive(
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
        archive_sha256=sha(archive_raw),
        hash_tree_exact_sha256=sha(tree_raw),
        native_receipt=tree_receipt,
    )
    pair = receipts(
        {
            "archive_base64": base64.b64encode(archive_raw).decode(),
            "index_utf8": index_raw.decode(),
            "members": {p: base64.b64encode(b).decode() for p, b in members.items()},
            "expected_root": tree["root_sha256"],
        }
    )
    for i, raw in [
        (0, archive_raw),
        (2, index_raw),
        (3, pair["seal_utf8"].encode()),
        (4, pair["verification_utf8"].encode()),
        (5, tree_raw),
        (6, canonical(projection)),
    ]:
        bundle["documents"][i] = document(bundle["documents"][i]["role"], raw)
    return bundle


def vectors():
    bundle = build()
    fields, selected = assertion(bundle)
    docs = [base64.b64decode(d["base64"]) for d in bundle["documents"]]
    with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
        anchor = archive.read(bundle["member_paths"]["anchor"])
    cases = [
        {
            "name": "original-index-only-plane",
            "anchor_utf8": anchor.decode(),
            "raw_sha256": sha(anchor),
            "anchor_id": bundle["expected"]["anchor_id"],
            "declared_kind": "OBSERVED_ANCHOR",
            "native_kind": "PLANE",
            "expected_error": None,
        }
    ]
    changed = json.loads(anchor)
    changed.pop("artifact_sha256")
    changed["source_content_sha256"] = "ff" * 32
    changed_raw = vector("wrong-parent-hash", changed)["raw_json"].encode()
    changed_bundle = repack(bundle, changed_raw)
    changed_fields, _ = assertion(changed_bundle)
    cases.append(
        cases[0]
        | {
            "name": "rehashed-wrong-parent-hash",
            "anchor_utf8": changed_raw.decode(),
            "raw_sha256": sha(changed_raw),
            "expected_error": "ParentMismatch",
            "assertion_hex": message(changed_fields).hex(),
            "document_overrides_hex": {
                str(i): base64.b64decode(d["base64"]).hex()
                for i, d in enumerate(changed_bundle["documents"])
                if d["base64"] != bundle["documents"][i]["base64"]
            },
        }
    )
    for name, changes, declared, error in [
        (
            "same-site-foreign-session",
            {"session_id": "hw:v2:session:" + "1" * 32 + ":" + "3" * 32},
            "OBSERVED_ANCHOR",
            "SessionMismatch",
        ),
        ("body-remains-observed-anchor", {"kind": "BODY"}, "OBSERVED_ANCHOR", None),
        ("body-cannot-be-object", {"kind": "BODY"}, "OBJECT", "KindMismatch"),
        (
            "artifact-privacy-downgrade",
            {"privacy_label": "CONFIDENTIAL"},
            "OBSERVED_ANCHOR",
            "PrivacyMismatch",
        ),
        (
            "indexed-privacy-downgrade",
            {"indexed_privacy": "CONFIDENTIAL"},
            "OBSERVED_ANCHOR",
            "PrivacyMismatch",
        ),
        (
            "artifact-not-applicable",
            {"applicability": "NOT_APPLICABLE"},
            "OBSERVED_ANCHOR",
            "NotApplicable",
        ),
        (
            "indexed-not-applicable",
            {"indexed_applicability": "NOT_APPLICABLE"},
            "OBSERVED_ANCHOR",
            "NotApplicable",
        ),
        (
            "wrong-parent-artifact-id",
            {"source_artifact_id": "hw:v2:artifact:" + "1" * 32 + ":" + "f" * 32},
            "OBSERVED_ANCHOR",
            "ParentMismatch",
        ),
        (
            "wrong-own-artifact-id",
            {"artifact_id": "hw:v2:artifact:" + "1" * 32 + ":" + "e" * 32},
            "OBSERVED_ANCHOR",
            "MemberMismatch",
        ),
        (
            "duplicate-index-artifact-id",
            {"duplicate_index": True},
            "OBSERVED_ANCHOR",
            "MemberMismatch",
        ),
        (
            "duplicate-native-anchor-id",
            {"duplicate_anchor": True},
            "OBSERVED_ANCHOR",
            "InvalidObservation",
        ),
        ("actual-object-supports-object", {"kind": "OBJECT"}, "OBJECT", None),
        *[
            ("preserved-kind-" + kind.lower(), {"kind": kind}, "OBSERVED_ANCHOR", None)
            for kind in ["IMAGE", "OBJECT", "WORLD_MAP", "UNKNOWN"]
        ],
    ]:
        changed = json.loads(anchor)
        changed.pop("artifact_sha256")
        if "kind" in changes:
            changed["anchors"][0]["kind"] = changes["kind"]
        elif "duplicate_anchor" in changes:
            changed["anchors"].append(copy.deepcopy(changed["anchors"][0]))
        else:
            changed.update(
                {
                    k: v
                    for k, v in changes.items()
                    if not k.startswith("indexed_") and k != "duplicate_index"
                }
            )
        raw = vector(name, changed)["raw_json"].encode()

        def change_index(index, _members, path):
            entry = next(e for e in index["entries"] if e["path"] == path)
            if "indexed_privacy" in changes:
                index["privacy_label"] = changes["indexed_privacy"]
                entry["privacy_label"] = changes["indexed_privacy"]
            if "indexed_applicability" in changes:
                entry["applicability"] = changes["indexed_applicability"]
            if "duplicate_index" in changes:
                duplicate_raw = _members[path] + b"\n"
                duplicate_sha = sha(duplicate_raw)
                duplicate_path = f"artifacts/sha256/{duplicate_sha[:2]}/{duplicate_sha}"
                _members[duplicate_path] = duplicate_raw
                index["entries"].append(
                    entry
                    | {
                        "path": duplicate_path,
                        "content_sha256": duplicate_sha,
                        "uncompressed_size_bytes": len(duplicate_raw),
                        "stored_size_bytes": len(duplicate_raw),
                    }
                )

        rebuilt = repack(bundle, raw, change_index)
        rebuilt_fields, _ = assertion(rebuilt)
        cases.append(
            cases[0]
            | {
                "name": name,
                "anchor_utf8": raw.decode(),
                "raw_sha256": sha(raw),
                "declared_kind": declared,
                "native_kind": changes.get("kind", "PLANE"),
                "expected_error": error,
                "assertion_hex": message(rebuilt_fields).hex(),
                "document_overrides_hex": {
                    str(i): base64.b64decode(d["base64"]).hex()
                    for i, d in enumerate(rebuilt["documents"])
                    if d["base64"] != bundle["documents"][i]["base64"]
                },
            }
        )
    cases.append(
        cases[0]
        | {
            "name": "same-self-hash-different-original-bytes",
            "anchor_utf8": anchor.decode() + "\n",
            "raw_sha256": sha(anchor + b"\n"),
            "expected_error": "MemberMismatch",
        }
    )
    return {
        "provenance": "ENGRAM_AUTHORED_SYNTHETIC_CONSISTENCY_NOT_CAPTURE_OR_PERMISSION",
        "native_revision": "fceb11b0879f276d4a7094dfaada74a9c7df1810",
        "assertion_hex": message(fields).hex(),
        "documents_hex": [d.hex() for d in docs],
        "selected_hex": selected.hex(),
        "corpus_utf8": bundle["consent_corpus_utf8"],
        "cases": cases,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    encoded = json.dumps(vectors(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(encoded)
    elif OUTPUT.read_text() != encoded:
        raise SystemExit("native observed binding fixture drift")
    print("Independent synthetic ancillary binding vectors match; not native acceptance")

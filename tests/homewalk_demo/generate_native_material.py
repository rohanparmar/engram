"""Independent assertion bytes for the synthetic native material consumer."""

import argparse
import base64
import copy
import io
import json
from pathlib import Path
import zipfile

from generate_fixtures import message, uuid
from generate_ingest import verification
from generate_native_composition import build, document, fixtures, sha
from generate_native_access_receipts import rehash
from generate_native_seal import receipts
from generate_native_archive import archive as encode_archive, fixed_literals
from generate_native_index_vectors import canonical, seal as seal_index
from generate_native_manifest import receipt as manifest_receipt, seal as seal_manifest
from generate_native_tree import KINDS, digest, leaf_fields, rebuild, root

OUTPUT = (
    Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/native-material.json"
)


def assertion(bundle, artifact_path=None):
    docs = {item["role"]: base64.b64decode(item["base64"]) for item in bundle["documents"]}
    with zipfile.ZipFile(io.BytesIO(docs["ARCHIVE"])) as archive:
        members = {path: archive.read(path) for path in archive.namelist()}
    index = json.loads(docs["PACKAGE_INDEX"])
    manifest = json.loads(docs["SESSION_MANIFEST"])
    tree = json.loads(docs["HASH_TREE"])
    seal = json.loads(docs["SEAL_RECEIPT"])
    verified = json.loads(docs["PACKAGE_VERIFICATION_RECEIPT"])
    path = artifact_path or bundle["member_paths"]["evidence"]
    entry = next(entry for entry in index["entries"] if entry["path"] == path)
    artifact_id = entry["artifact_id"]
    if entry["kind"] == "EVIDENCE_LOG":
        (artifact,) = (
            item
            for item in manifest["artifacts"]
            if item["role"] == "EVIDENCE_LOG"
            and item["sha256"] == entry["content_sha256"]
            and item["size_bytes"] == entry["uncompressed_size_bytes"]
        )
        artifact_id = artifact["artifact_id"]
    fields = verification() | {
        4: [manifest["session_id"]],
        6: [bytes.fromhex(sha(docs["ARCHIVE"]))],
        7: [len(docs["ARCHIVE"])],
        8: [
            message(
                {
                    1: [role],
                    2: [message({1: [uuid(10 + role)], 2: [0]})],
                    3: [bytes.fromhex(item["exact_sha256"])],
                    4: [item["byte_count"]],
                }
            )
            for role, item in enumerate(bundle["documents"], 1)
        ],
        9: [bytes.fromhex(manifest["manifest_sha256"])],
        10: [bytes.fromhex(index["index_sha256"])],
        11: [bytes.fromhex(index["content_sha256"])],
        12: [bytes.fromhex(tree["content_root_sha256"])],
        13: [bytes.fromhex(tree["root_sha256"])],
        14: [bytes.fromhex(tree["tree_sha256"])],
        15: [bytes.fromhex(seal["receipt_sha256"])],
        16: [bytes.fromhex(verified["receipt_sha256"])],
        18: [
            message(
                {
                    1: [message({1: [uuid(1)], 2: [0]})],
                    2: [artifact_id],
                    3: [bytes.fromhex(entry["content_sha256"])],
                    4: [entry["uncompressed_size_bytes"]],
                }
            )
        ],
    }
    return fields, members[path]


def vectors():
    bundle = fixtures()
    fields, member = assertion(bundle)
    return {
        "assertion_hex": message(fields).hex(),
        "selected_member_base64": base64.b64encode(member).decode(),
        "provenance": "ENGRAM_SYNTHETIC_CONSISTENCY_NOT_AUTHORITY",
        "cases": cases(bundle),
    }


def replace_document(bundle, index, raw):
    bundle["documents"][index] = document(bundle["documents"][index]["role"], raw)


def changed_privacy(bundle, path, replacement, *, indexed_artifact_privacy=None):
    """Rebuild original manifest/member/tree/container/receipts, not just outer hashes."""
    bundle = copy.deepcopy(bundle)
    docs = [base64.b64decode(item["base64"]) for item in bundle["documents"]]
    value = json.loads(docs[1])
    target = value["privacy"]
    for key in path[:-1]:
        target = target[key]
    target[path[-1]] = replacement
    return changed_manifest(bundle, value, indexed_artifact_privacy=indexed_artifact_privacy)


def changed_manifest(
    bundle, value, *, indexed_artifact_privacy=None, index_overrides=None, member_replacements=None
):
    """Rebuild a synthetic counterexample with an explicitly supplied manifest.

    Caller owns changed declarations and explicitly replaced members. All other
    members remain exact. These new Engram bytes never claim producer execution.
    """
    bundle = copy.deepcopy(bundle)
    value = copy.deepcopy(value)
    docs = [base64.b64decode(item["base64"]) for item in bundle["documents"]]
    seal_manifest(value)
    manifest_raw = (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode()
    with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
        members = {p: archive.read(p) for p in archive.namelist()}
    for old_path, (new_path, raw) in (member_replacements or {}).items():
        del members[old_path]
        members[new_path] = raw
    members["manifest/session.json"] = manifest_raw
    tree, projection, index = json.loads(docs[5]), json.loads(docs[6]), json.loads(docs[2])
    for entry in index["entries"]:
        entry.update((index_overrides or {}).get(entry["path"], {}))
    if indexed_artifact_privacy is not None:
        # A lower package default permits this entry intrinsically; only the
        # manifest-to-selected-index-member guard should reject a downgrade.
        index["privacy_label"] = "CONFIDENTIAL"
        projection["build_request"]["privacy_label"] = "CONFIDENTIAL"
        selected_entry = next(
            entry for entry in index["entries"] if entry["path"] == bundle["member_paths"]["stream"]
        )
        selected_entry["privacy_label"] = indexed_artifact_privacy
    leaves = tree["leaves"]
    manifest_leaf = next(i for i, leaf in enumerate(leaves) if leaf["kind"] == "MANIFEST")
    leaves[manifest_leaf].update(content_sha256=sha(manifest_raw), length_bytes=len(manifest_raw))
    leaves[manifest_leaf]["leaf_sha256"] = digest("leaf", leaf_fields(leaves[manifest_leaf], True))
    projection["leaf_bindings"][manifest_leaf]["length_bytes"] = len(manifest_raw)
    if member_replacements:
        for leaf, binding in zip(leaves, projection["leaf_bindings"], strict=True):
            old_path = binding["member_path"]
            if old_path in member_replacements:
                new_path, raw = member_replacements[old_path]
                binding.update(member_path=new_path, length_bytes=len(raw))
                leaf.update(
                    content_sha256=sha(raw),
                    length_bytes=len(raw),
                    logical_id=leaf["logical_id"].rsplit("/", 1)[0] + "/" + sha(raw),
                )
            if "parent_sha256" in (index_overrides or {}).get(old_path, {}):
                leaf["parent_sha256"] = index_overrides[old_path]["parent_sha256"]
            leaf["leaf_sha256"] = digest("leaf", leaf_fields(leaf, True))
        ordered = sorted(
            zip(leaves, projection["leaf_bindings"], strict=True),
            key=lambda pair: (KINDS.index(pair[0]["kind"]), pair[0]["logical_id"]),
        )
        leaves = [leaf for leaf, _ in ordered]
        projection["leaf_bindings"] = [binding for _, binding in ordered]
        for leaf_index, binding in enumerate(projection["leaf_bindings"]):
            binding["leaf_index"] = leaf_index
    content_root = root(leaves[:-1], "content-root")
    final_raw = canonical({"content_root_sha256": content_root, "status": "PASS"})
    old_final = projection["leaf_bindings"][-1]["member_path"]
    final_path = f"receipts/{sha(final_raw)}.json"
    del members[old_final]
    members[final_path] = final_raw
    projection["leaf_bindings"][-1].update(member_path=final_path, length_bytes=len(final_raw))
    leaves[-1].update(
        content_sha256=sha(final_raw),
        length_bytes=len(final_raw),
        binds_content_root_sha256=content_root,
    )
    leaves[-1]["leaf_sha256"] = digest("leaf", leaf_fields(leaves[-1], True))
    tree, verification = rebuild(projection["build_request"], leaves)
    for entry in index["entries"]:
        if entry["path"] == old_final:
            entry["path"] = final_path
        raw = members[entry["path"]]
        entry.update(
            content_sha256=sha(raw),
            uncompressed_size_bytes=len(raw),
            stored_size_bytes=len(
                fixed_literals(raw) if entry["compression"] == "DEFLATE_FIXED_V1" else raw
            ),
        )
    index["entries"].sort(key=lambda entry: entry["path"])
    index["session_manifest_sha256"] = sha(manifest_raw)
    index_raw = canonical(seal_index(index))
    members["index/package-index.json"] = index_raw
    compression = {entry["path"]: entry["compression"] for entry in index["entries"]}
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
        native_receipt=verification,
    )
    pair = receipts(
        {
            "archive_base64": base64.b64encode(archive_raw).decode(),
            "index_utf8": index_raw.decode(),
            "members": {p: base64.b64encode(v).decode() for p, v in members.items()},
            "expected_root": tree["root_sha256"],
        }
    )
    validation = manifest_receipt(value, manifest_raw.decode(), "manifest/session.json")
    exported = json.loads(docs[9])
    exported["label_sha256"] = sha(canonical(value["privacy"]))
    rehash(exported)
    for i, raw in (
        (0, archive_raw),
        (1, manifest_raw),
        (2, index_raw),
        (3, pair["seal_utf8"].encode()),
        (4, pair["verification_utf8"].encode()),
        (5, tree_raw),
        (6, canonical(projection)),
        (7, canonical(validation)),
        (9, canonical(exported)),
    ):
        replace_document(bundle, i, raw)
    return bundle


def cases(base):
    result = []

    def add(name, bundle, error=None, fields=None, selected=None, auth=None):
        original = base["other_scope"] if bundle.get("scope_name") == "other" else base
        canonical_fields, canonical_member = assertion(bundle)
        wire = message(canonical_fields if fields is None else fields)
        selected = [canonical_member] if selected is None else selected
        overrides = {
            str(i): item["base64"]
            for i, item in enumerate(bundle["documents"])
            if item["base64"] != original["documents"][i]["base64"]
        }
        result.append(
            {
                "name": name,
                "scope": bundle.get("scope_name", "base"),
                "assertion_hex": wire.hex(),
                "assertion_sha256": sha(wire),
                "document_overrides": overrides,
                "corpus_utf8": bundle["consent_corpus_utf8"],
                "selected_members_base64": [base64.b64encode(v).decode() for v in selected],
                "authentication": auth,
                "expected_error": error,
            }
        )

    fields, member = assertion(base)
    add("base", base)
    add("native-evidence-log-without-artifact-duplicate", build(duplicate_stream_artifact=False))
    other = copy.deepcopy(base["other_scope"])
    other["scope_name"] = "other"
    add("independent-other-scope", other)
    for tag in range(9, 17):
        add(f"asserted-digest-{tag}", base, "DigestMismatch", fields=fields | {tag: [b"\x99" * 32]})
    changed_archive = copy.deepcopy(fields)
    changed_archive[6] = [b"\x99" * 32]
    changed_archive[8][0] = message(
        {1: [1], 2: [message({1: [uuid(11)], 2: [0]})], 3: [b"\x99" * 32], 4: fields[7]}
    )
    add("asserted-archive-raw-digest", base, "DocumentMismatch", fields=changed_archive)
    add(
        "asserted-session",
        base,
        "ManifestMismatch",
        fields=fields | {4: [other["expected"]["native_session_id"]]},
    )
    for index, error in enumerate(
        (
            "DocumentMismatch",
            "DocumentMismatch",
            "DocumentMismatch",
            "ReceiptMismatch",
            "ReceiptMismatch",
            "InvalidDocument",
            "InvalidDocument",
            "ReceiptMismatch",
            "ConsentMismatch",
            "ExportMismatch",
        )
    ):
        bundle = copy.deepcopy(base)
        bundle["documents"][index] = other["documents"][index]
        actual, _ = assertion(bundle)
        # Preserve every source assertion except the exact replaced document identity.
        replacement = copy.deepcopy(fields)
        replacement[8][index] = actual[8][index]
        if index == 0:
            replacement[6], replacement[7] = actual[6], actual[7]
        add(f"foreign-document-{index + 1}", bundle, error, fields=replacement)
    imported, anchor = assertion(base, base["member_paths"]["anchor"])
    add(
        "indexed-anchor-not-manifest-artifact",
        base,
        "NotManifestArtifact",
        fields=imported,
        selected=[anchor],
    )
    absent = copy.deepcopy(fields)
    artifact_id = "hw:v2:artifact:" + "1" * 32 + ":" + "f" * 32
    absent[18] = [
        message(
            {
                1: [message({1: [uuid(1)], 2: [0]})],
                2: [artifact_id],
                3: [bytes.fromhex(sha(member))],
                4: [len(member)],
            }
        )
    ]
    add("nonexistent-manifest-artifact", base, "NotManifestArtifact", fields=absent)
    add("wrong-selected-original-bytes", base, "MemberMismatch", selected=[member[:-1] + b"x"])
    for count in (2, 256):
        repeated = copy.deepcopy(fields)
        manifest = json.loads(base64.b64decode(base["documents"][1]["base64"]))
        artifact_id = manifest["artifacts"][0]["artifact_id"]
        repeated[18] = [
            message(
                {
                    1: [message({1: [uuid(i + 100)], 2: [0]})],
                    2: [artifact_id],
                    3: [bytes.fromhex(sha(member))],
                    4: [len(member)],
                }
            )
            for i in range(count)
        ]
        add(f"repeated-original-member-{count}", base, fields=repeated, selected=[member] * count)
    for index, changes in (
        (8, {"participant_aliases": ["person-changed"]}),
        (8, {"consent_record_sha256": ["9" * 64]}),
        (8, {"zone_id": "zone:not-granted"}),
        (8, {"purpose": "SUPPORT"}),
        (8, {"commit_at_utc": "2026-06-01T00:00:00Z"}),
        (9, {"label_sha256": "9" * 64}),
        (9, {"purpose": "RECONSTRUCTION"}),
        (9, {"evaluated_at_utc": "2026-05-31T23:59:58Z"}),
        (9, {"tenant_id": "tenant:other"}),
        (9, {"site_id": "hw:v2:site:" + "0" * 32 + ":" + "2" * 32}),
    ):
        bundle = copy.deepcopy(base)
        receipt = json.loads(base64.b64decode(bundle["documents"][index]["base64"]))
        receipt.update(changes)
        replace_document(
            bundle,
            index,
            json.dumps(rehash(receipt), sort_keys=True, separators=(",", ":")).encode(),
        )
        add(
            f"rehashed-access-{index + 1}-{next(iter(changes))}",
            bundle,
            "ConsentMismatch" if index == 8 else "ExportMismatch",
        )
    corpus = copy.deepcopy(base)
    corpus["consent_corpus_utf8"] = other["consent_corpus_utf8"]
    add("foreign-corpus", corpus, "ConsentMismatch")
    signed = copy.deepcopy(base)
    docs = {item["role"]: base64.b64decode(item["base64"]) for item in signed["documents"]}
    with zipfile.ZipFile(io.BytesIO(docs["ARCHIVE"])) as archive:
        members = {p: base64.b64encode(archive.read(p)).decode() for p in archive.namelist()}
    key = bytes(range(32))
    pair = receipts(
        {
            "archive_base64": signed["documents"][0]["base64"],
            "index_utf8": docs["PACKAGE_INDEX"].decode(),
            "members": members,
            "expected_root": signed["expected"]["tree_root_sha256"],
        },
        key=key,
    )
    replace_document(signed, 3, pair["seal_utf8"].encode())
    replace_document(signed, 4, pair["verification_utf8"].encode())
    signed_fields, _ = assertion(signed)
    signed_fields[17] = [2]
    auth = {"key_id": pair["expected_key_id"], "key_hex": key.hex()}
    add("hmac-consistent-not-authority", signed, fields=signed_fields, auth=auth)
    add(
        "asserted-authentication-overclaim",
        base,
        "AuthenticationMismatch",
        fields=fields | {17: [2]},
    )
    add(
        "asserted-authentication-underclaim",
        signed,
        "AuthenticationMismatch",
        fields=signed_fields | {17: [1]},
        auth=auth,
    )
    add(
        "wrong-hmac-key",
        signed,
        "ReceiptMismatch",
        fields=signed_fields,
        auth=auth | {"key_hex": "ff" * 32},
    )
    add("missing-hmac-key", signed, "ReceiptMismatch", fields=signed_fields)
    for name, path, replacement in (
        ("privacy-denied", ["consent", "state"], "DENIED"),
        ("privacy-withdrawn", ["consent", "state"], "WITHDRAWN"),
        ("privacy-purpose-not-allowed", ["allowed_purposes"], ["CAPTURE", "RECONSTRUCTION"]),
        (
            "privacy-exclusive-expiry",
            ["retention", "expires_at_utc"],
            base["consent_request"]["commit_at_utc"],
        ),
    ):
        add(name, changed_privacy(base, path, replacement), "ExportMismatch")
    for name, classification, error in (
        ("member-privacy-preserved", "RESTRICTED", None),
        ("member-privacy-downgraded", "CONFIDENTIAL", "MemberMismatch"),
    ):
        add(
            name,
            changed_privacy(
                base,
                ["consent", "state"],
                "GRANTED",
                indexed_artifact_privacy=classification,
            ),
            error,
        )
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(vectors(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native material fixture drift")
    print("Native material assertion fixture agrees")

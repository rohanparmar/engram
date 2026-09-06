"""Engram-authored full-tree oracle from pinned native recipes, not native execution.

Source: Homewalk fceb11b0879f276d4a7094dfaada74a9c7df1810
crates/homewalk-package/src/hash_tree.rs:350-767,796-851.
No Homewalk implementation/fixture payload is copied. The input archive identity
is synthetic: these vectors test tree/member consistency, not ZIP verification.
"""

import argparse
import base64
import hashlib
import json
import struct
from pathlib import Path

from generate_native_index_vectors import canonical, seal

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-tree.json"
SESSION = "hw:v2:session:00112233445566778899aabbccddeeff:20000000000000000000000000000001"
KINDS = [
    "LOGICAL_RECORD",
    "STREAM_CHUNK",
    "MEDIA_RANGE",
    "ARTIFACT",
    "INDEX",
    "MANIFEST",
    "FINAL_PACKAGE_RECEIPT",
]
PREFIXES = [
    "logical/record",
    "stream/chunk",
    "media/range",
    "artifact/item",
    "index/clock",
    "manifest/session",
    "receipt/final-package",
]
PROFILES = [
    "engram.homewalk-final-package-receipt-json/v1",
    "engram.homewalk-final-package-receipt-golden-v2-json/v1",
    "engram.homewalk-final-package-receipt-test-text/v1",
]


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def digest(domain, fields):
    raw = bytearray(f"homewalk-hash-tree-{domain}\0v1\0".encode())
    for key, value in fields:
        key = key.encode()
        if value is None:
            value = b""
        elif isinstance(value, int):
            value = struct.pack(">Q", value)
        elif isinstance(value, str):
            value = value.encode()
        raw.extend(struct.pack(">Q", len(key)) + key + struct.pack(">Q", len(value)) + value)
    return sha(raw)


def leaf_fields(leaf, with_length=False):
    result = [(k, leaf[k]) for k in ("kind", "logical_id", "content_sha256")]
    if with_length:
        result.append(("length_bytes", leaf["length_bytes"]))
    result += [("parent_sha256", parent) for parent in leaf["parent_sha256"]]
    return result + [
        (k, leaf[k])
        for k in ("binds_content_root_sha256", "privacy_label", "applicability", "degraded_state")
    ]


def levels(leaves):
    result = [
        [
            dict(
                level=0,
                index=i,
                start_leaf=i,
                end_leaf_exclusive=i + 1,
                node_sha256=leaf["leaf_sha256"],
            )
            for i, leaf in enumerate(leaves)
        ]
    ]
    while len(result[-1]) > 1:
        previous = result[-1]
        row = []
        for i in range(0, len(previous), 2):
            left, right = previous[i], previous[min(i + 1, len(previous) - 1)]
            row.append(
                dict(
                    level=len(result),
                    index=i // 2,
                    start_leaf=left["start_leaf"],
                    end_leaf_exclusive=right["end_leaf_exclusive"],
                    node_sha256=digest(
                        "node", [("left", left["node_sha256"]), ("right", right["node_sha256"])]
                    ),
                )
            )
        result.append(row)
    return result


def root(leaves, domain):
    return digest(
        domain, [("leaf_count", len(leaves)), ("top_sha256", levels(leaves)[-1][0]["node_sha256"])]
    )


def rebuild(request, leaves):
    """Independent exact numeric/string framing; no calls into Rust."""
    for leaf in leaves:
        leaf["leaf_sha256"] = digest("leaf", leaf_fields(leaf, True))
    content = root(leaves[:-1], "content-root")
    final = root(leaves, "final-root")
    rows = levels(leaves)
    tree_hash = digest(
        "identity",
        [(k, request[k]) for k in ("algorithm", "canonicalization", "session_id")]
        + [("content_root_sha256", content), ("root_sha256", final)]
        + [("leaf_sha256", leaf["leaf_sha256"]) for leaf in leaves]
        + [("node_sha256", node["node_sha256"]) for row in rows for node in row],
    )
    input_fields = [
        (k, request[k]) for k in ("schema_version", "algorithm", "canonicalization", "session_id")
    ]
    for leaf in leaves:
        input_fields += leaf_fields(leaf)
    input_fields += [
        (k, request[k])
        for k in ("parent_receipt_sha256", "privacy_label", "applicability", "degraded_state")
    ]
    input_hash = digest("identity", input_fields)
    privacy = max(
        (leaf["privacy_label"] for leaf in leaves),
        key=["PUBLIC", "INTERNAL", "CONFIDENTIAL", "RESTRICTED"].index,
    )
    metadata = dict(
        parent_receipt_sha256=request["parent_receipt_sha256"],
        privacy_label=privacy,
        applicability=request["applicability"],
        degraded_state=request["degraded_state"],
    )
    build_hash = digest(
        "receipt",
        [
            ("operation", "build"),
            ("input_sha256", input_hash),
            ("content_root_sha256", content),
            ("root_sha256", final),
            ("tree_sha256", tree_hash),
            ("parent_receipt_sha256", request["parent_receipt_sha256"]),
        ],
    )
    receipt = dict(
        operation_id="hash-tree-build-" + build_hash[:24],
        status="PASS",
        input_sha256=input_hash,
        content_root_sha256=content,
        root_sha256=final,
        tree_sha256=tree_hash,
        receipt_sha256=build_hash,
        leaf_count=len(leaves),
        **metadata,
    )
    tree = {
        k: request[k] for k in ("schema_version", "algorithm", "canonicalization", "session_id")
    }
    tree.update(
        content_root_sha256=content,
        root_sha256=final,
        tree_sha256=tree_hash,
        leaves=leaves,
        levels=rows,
        receipt=receipt,
        leaf_count=len(leaves),
        limits=dict(max_leaf_bytes=1073741824, max_leaves=1000000),
        **metadata,
    )
    verification_hash = digest(
        "receipt",
        [
            ("operation", "verify"),
            ("input_sha256", input_hash),
            ("expected_root_sha256", final),
            ("actual_root_sha256", final),
        ],
    )
    verification = dict(
        operation_id="hash-tree-verify-" + verification_hash[:24],
        status="PASS",
        input_sha256=input_hash,
        expected_root_sha256=final,
        actual_root_sha256=final,
        failing_subtree=None,
        receipt_sha256=verification_hash,
        **metadata,
    )
    return tree, verification


def case(
    profile, original_privacy="INTERNAL", parent_count=1, payload_fault=None, extra_logical=False
):
    request = dict(
        schema_version="1.0.0",
        algorithm="SHA256_MERKLE_V1",
        canonicalization="HOMEWALK_HASH_TREE_V1",
        session_id=SESSION,
        parent_receipt_sha256="a" * 64,
        privacy_label=original_privacy,
        applicability="APPLICABLE",
        degraded_state=None,
    )
    metadata = dict(privacy_label="CONFIDENTIAL", applicability="APPLICABLE", degraded_state=None)
    members = {}
    entries = []

    def member(kind, raw):
        h = sha(raw)
        path = {
            "SESSION_MANIFEST": "manifest/session.json",
            "EVIDENCE_LOG": f"evidence/streams/{h}.mcap",
            "CLOCK_MAPPING": f"clocks/{h}.json",
            "ARTIFACT": f"artifacts/sha256/{h[:2]}/{h}",
            "RECEIPT": f"receipts/{h}.json",
        }[kind]
        members[path] = raw
        metadata_member = kind in ("SESSION_MANIFEST", "CLOCK_MAPPING", "RECEIPT")
        entries.append(
            dict(
                path=path,
                kind=kind,
                content_sha256=h,
                uncompressed_size_bytes=len(raw),
                stored_size_bytes=len(raw) + (2 if metadata_member else 0),
                compression="DEFLATE_FIXED_V1" if metadata_member else "STORE",
                media_type="application/json"
                if metadata_member
                else (
                    "application/x-mcap" if kind == "EVIDENCE_LOG" else "application/octet-stream"
                ),
                artifact_id=(
                    SESSION.replace(":session:", ":artifact:") if kind == "ARTIFACT" else None
                ),
                parent_sha256=[],
                **metadata,
            )
        )
        return path

    artifact = member("ARTIFACT", b"Engram synthetic logical and artifact bytes")
    stream = member("EVIDENCE_LOG", b"not captured MCAP; tree-only synthetic byte range")
    clock = member("CLOCK_MAPPING", b"Engram synthetic clock bytes")
    manifest = member("SESSION_MANIFEST", b"Engram synthetic manifest bytes")
    paths = [artifact, stream, stream, artifact, clock, manifest]
    leaves, bindings = [], []
    for i, path in enumerate(paths):
        offset = 3 if i == 2 else 0
        raw = members[path][offset:12] if i == 2 else members[path]
        leaves.append(
            dict(
                kind=KINDS[i],
                logical_id=PREFIXES[i],
                content_sha256=sha(raw),
                length_bytes=len(raw),
                parent_sha256=["b" * 64],
                binds_content_root_sha256=None,
                **metadata,
            )
        )
        bindings.append(
            dict(leaf_index=i, member_path=path, offset_bytes=offset, length_bytes=len(raw))
        )
    if extra_logical:
        extra = leaves[0] | {"logical_id": "logical/record-z"}
        leaves.insert(1, extra)
        bindings.insert(1, bindings[0].copy())
        for i, binding in enumerate(bindings):
            binding["leaf_index"] = i
    for leaf in leaves:
        leaf["leaf_sha256"] = digest("leaf", leaf_fields(leaf, True))
    leaves[0]["parent_sha256"] = [f"{i:064x}" for i in range(parent_count)]
    leaves[0]["leaf_sha256"] = digest("leaf", leaf_fields(leaves[0], True))
    content = root(leaves, "content-root")
    payload_root = "f" * 64 if payload_fault == "root" else content
    payload = dict(
        content_root_sha256=payload_root, status="FAIL" if payload_fault == "status" else "PASS"
    )
    if profile == PROFILES[1]:
        payload["fixture_id"] = "homewalk-golden-v2"
    if payload_fault == "extra":
        payload["extra"] = "unsupported"
    raw = (
        f"final-package-receipt\ncontent_root_sha256={payload_root}\n".encode()
        if profile == PROFILES[2]
        else canonical(payload)
    )
    if payload_fault == "duplicate":
        raw = b'{"status":"PASS",' + raw[1:]
    if payload_fault == "trailing":
        raw += b"\n"
    final_path = member("RECEIPT", raw)
    leaves.append(
        dict(
            kind=KINDS[6],
            logical_id=PREFIXES[6],
            content_sha256=sha(raw),
            length_bytes=len(raw),
            parent_sha256=["b" * 64],
            binds_content_root_sha256=content,
            **metadata,
        )
    )
    bindings.append(
        dict(
            leaf_index=len(bindings), member_path=final_path, offset_bytes=0, length_bytes=len(raw)
        )
    )
    tree, verification = rebuild(request, leaves)
    index = dict(
        schema_version="1.0.0",
        package_format_version="1.0.0",
        archive_format="ZIP64",
        canonicalization="UTF8_ASCII_PATHS_SORTED_KEYS_NO_INSIGNIFICANT_WHITESPACE",
        compression_profile="HOMEWALK_ZIP_V1",
        session_id=SESSION,
        session_manifest_sha256=sha(members[manifest]),
        parent_receipt_sha256=request["parent_receipt_sha256"],
        privacy_label=request["privacy_label"],
        applicability=request["applicability"],
        degraded_state=None,
        entries=sorted(entries, key=lambda e: e["path"]),
        extensions={},
        limits=dict(
            max_compression_ratio=100,
            max_entries=65536,
            max_entry_uncompressed_bytes=68719476736,
            max_path_utf8_bytes=240,
            max_total_stored_bytes=549755813888,
            max_total_uncompressed_bytes=549755813888,
        ),
    )
    index_wire = canonical(seal(index))
    members["index/package-index.json"] = index_wire
    tree_wire = canonical(tree)
    archive = sha(b"Engram synthetic archive identity " + profile.encode())
    document = dict(
        contract_version="engram.homewalk-tree-verification-document/v1",
        archive_sha256=archive,
        hash_tree_exact_sha256=sha(tree_wire),
        build_request=request,
        leaf_bindings=bindings,
        final_receipt_payload_profile=profile,
        native_receipt=verification,
    )
    return dict(
        name=profile,
        archive_sha256=archive,
        index_utf8=index_wire.decode(),
        tree_utf8=tree_wire.decode(),
        projection_utf8=canonical(document).decode(),
        members={k: base64.b64encode(v).decode() for k, v in sorted(members.items())},
        expected_root=tree["root_sha256"],
        expected_tree=tree["tree_sha256"],
        expected_input=verification["input_sha256"],
        expected_receipt=verification["receipt_sha256"],
        selected_bytes=sum(leaf["length_bytes"] for leaf in leaves),
        member_bytes=sum(map(len, members.values())),
        tree_nodes=sum(map(len, tree["levels"])),
    )


def vectors():
    bad = [case(p, payload_fault="root") for p in PROFILES]
    bad += [
        case(p, payload_fault=fault)
        for p in PROFILES[:2]
        for fault in ("status", "extra", "duplicate")
    ]
    bad.append(case(PROFILES[2], payload_fault="trailing"))
    return dict(
        provenance="ENGRAM_AUTHORED_SYNTHETIC_TREE_CONSISTENCY_NOT_NATIVE_EXECUTION",
        native_revision="fceb11b0879f276d4a7094dfaada74a9c7df1810",
        cases=[case(profile) for profile in PROFILES]
        + [
            case(PROFILES[0], "CONFIDENTIAL"),
            case(PROFILES[0], parent_count=1024),
            case(PROFILES[0], extra_logical=True),
        ],
        invalid_final_payload_cases=bad,
        invalid_collection_cases=[case(PROFILES[0], parent_count=1025)],
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(vectors(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native tree oracle vector drift")
    print(
        "Six independent tree/member vectors and eleven counterexamples verified; not native execution"
    )

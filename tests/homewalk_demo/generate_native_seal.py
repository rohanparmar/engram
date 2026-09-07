"""Independent Engram Python receipt oracle, not Homewalk/native execution.

Recipes inspected at Homewalk fceb11b0879f276d4a7094dfaada74a9c7df1810:
crates/homewalk-package/src/seal.rs and verify.rs. No implementation copied.
"""

import argparse
import base64
import hashlib
import hmac
import json
import struct
import sys

from generate_native_archive import archive, fixed_literals
from generate_native_index_vectors import FIXTURES, canonical, seal
from generate_native_tree import PROFILES, case

OUTPUT = FIXTURES / "native-seal.json"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def frames(domain, fields):
    result = bytearray(f"homewalk-package-{domain}\0v1\0".encode())
    for label, value in fields:
        label, value = label.encode(), str(value).encode()
        result += struct.pack(">Q", len(label)) + label + struct.pack(">Q", len(value)) + value
    return bytes(result)


def receipts(
    vector,
    key=None,
    differences=(),
    disposition="PUBLISHED",
    seal_changes=None,
    auth_changes=None,
    verification_changes=None,
):
    raw = base64.b64decode(vector["archive_base64"])
    index = json.loads(vector["index_utf8"])
    members = {p: base64.b64decode(b) for p, b in vector["members"].items()}
    metadata = {
        k: index[k]
        for k in (
            "session_id",
            "privacy_label",
            "applicability",
            "degraded_state",
            "parent_receipt_sha256",
        )
    }
    doc = dict(
        schema_version="1.0.0",
        archive_profile="HOMEWALK_ZIP_V1",
        status="PASS",
        destination_path="exports/synthetic.homewalk",
        logical_root_sha256=index["content_sha256"],
        hash_tree_root_sha256=vector["expected_root"],
        index_sha256=index["index_sha256"],
        archive_sha256=sha(raw),
        archive_size_bytes=len(raw),
        working_directory_sha256=sha(b"synthetic original pre-finalization working directory"),
        required_space_bytes=2
        * sum(len(b) for p, b in members.items() if p != "index/package-index.json")
        + 1024 * (len(members) - 1)
        + 1048576,
        container_metadata_differences=list(differences),
        publish_disposition=disposition,
        **metadata,
    )
    doc.update(seal_changes or {})
    unsigned_fields = (
        "schema_version",
        "archive_profile",
        "session_id",
        "destination_path",
        "working_directory_sha256",
        "logical_root_sha256",
        "hash_tree_root_sha256",
        "index_sha256",
        "archive_sha256",
        "archive_size_bytes",
    )
    doc["unsigned_receipt_sha256"] = sha(
        frames("seal-receipt", [(k, doc[k]) for k in unsigned_fields])
    )
    auth = None
    if key is not None:
        auth = dict(
            algorithm="HMAC_SHA256_V1",
            key_id="synthetic-receiver-key",
            signed_receipt_sha256=doc["unsigned_receipt_sha256"],
            signature_hex=hmac.new(
                key,
                frames(
                    "seal-authentication",
                    [("signed_receipt_sha256", doc["unsigned_receipt_sha256"])],
                ),
                hashlib.sha256,
            ).hexdigest(),
        )
        auth.update(auth_changes or {})
    doc["authentication"] = auth
    fields = [(k, doc[k]) for k in ("unsigned_receipt_sha256", "archive_sha256")]
    fields += [
        ("authentication_algorithm", auth["algorithm"] if auth else ""),
        ("authentication_key_id", auth["key_id"] if auth else ""),
        ("signature_hex", auth["signature_hex"] if auth else ""),
        ("publish_disposition", disposition),
    ]
    fields += [("container_metadata_difference", v) for v in differences]
    doc["receipt_sha256"] = sha(frames("seal-receipt", fields))
    doc["operation_id"] = "package-seal-" + doc["receipt_sha256"][:24]
    verification = {
        k: doc[k]
        for k in (
            "schema_version",
            "status",
            "archive_sha256",
            "archive_size_bytes",
            "index_sha256",
            "logical_root_sha256",
            "hash_tree_root_sha256",
        )
    }
    verification.update(
        metadata,
        seal_receipt_sha256=doc["receipt_sha256"],
        member_count=len(members),
        total_uncompressed_bytes=sum(map(len, members.values())),
        authentication_status="VERIFIED" if auth else "NOT_CONFIGURED",
    )
    verification.update(verification_changes or {})
    verification["receipt_sha256"] = sha(
        frames(
            "verification-receipt",
            [("operation", "verify")]
            + [
                (k, verification[k])
                for k in (
                    "archive_sha256",
                    "seal_receipt_sha256",
                    "member_count",
                    "authentication_status",
                )
            ],
        )
    )
    verification["operation_id"] = "package-verify-" + verification["receipt_sha256"][:24]
    return dict(
        seal_utf8=canonical(doc).decode(),
        verification_utf8=canonical(verification).decode(),
        key_hex=key.hex() if key else None,
        expected_key_id=auth["key_id"] if auth else None,
        expected_unsigned=doc["unsigned_receipt_sha256"],
        expected_seal=doc["receipt_sha256"],
        expected_verification=verification["receipt_sha256"],
    )


def composition(extra_members=0, payload_bytes=0):
    vector = case(PROFILES[0])
    members = {p: base64.b64decode(b) for p, b in vector["members"].items()}
    index = json.loads(vector["index_utf8"])
    template = next(entry for entry in index["entries"] if entry["kind"] == "ARTIFACT")
    payloads = [i.to_bytes(4, "big") for i in range(extra_members)]
    if payload_bytes:
        payloads.append(b"x" * payload_bytes)
    for payload in payloads:
        h = sha(payload)
        path = f"artifacts/sha256/{h[:2]}/{h}"
        members[path] = payload
        index["entries"].append(
            template
            | dict(
                path=path,
                content_sha256=h,
                stored_size_bytes=len(payload),
                uncompressed_size_bytes=len(payload),
            )
        )
    index["entries"].sort(key=lambda entry: entry["path"])
    for entry in index["entries"]:
        raw = members[entry["path"]]
        entry["stored_size_bytes"] = len(
            raw if entry["compression"] == "STORE" else fixed_literals(raw)
        )
    members["index/package-index.json"] = canonical(seal(index))
    compression = {e["path"]: e["compression"] for e in index["entries"]}
    wire = archive(
        [
            (
                p,
                members[p],
                8 if p == "index/package-index.json" or compression[p] == "DEFLATE_FIXED_V1" else 0,
            )
            for p in ["index/package-index.json"]
            + sorted(p for p in members if p != "index/package-index.json")
        ]
    )
    projection = json.loads(vector["projection_utf8"])
    projection["archive_sha256"] = sha(wire)
    vector.update(
        index_utf8=members["index/package-index.json"].decode(),
        archive_base64=base64.b64encode(wire).decode(),
        archive_sha256=sha(wire),
        members={p: base64.b64encode(b).decode() for p, b in members.items()},
        projection_utf8=canonical(projection).decode(),
    )
    vector["receipts"] = [receipts(vector)]
    if extra_members or payload_bytes:
        return vector
    vector["receipts"] += [receipts(vector, bytes(range(length))) for length in (32, 64, 65, 128)]
    vector["receipts"] += [
        receipts(vector, bytes(range(32)), auth_changes={"key_id": key_id})
        for key_id in ("a", "a" * 128)
    ]
    vector["receipts"] += [
        receipts(vector, differences=differences, disposition="ALREADY_PUBLISHED")
        for differences in (
            ("FILESYSTEM_ALLOCATION",),
            ("FILESYSTEM_ALLOCATION", "PUBLISH_TIMESTAMP"),
            ("FILESYSTEM_ALLOCATION", "PUBLISH_TIMESTAMP", "STAGING_VOLUME"),
        )
    ]
    vector["receipts"] += [
        receipts(vector, seal_changes={"destination_path": destination})
        for destination in ("a.homewalk", "a" * 231 + ".homewalk")
    ]
    vector["invalid_receipts"] = [
        receipts(vector, bytes(i % 256 for i in range(length))) for length in (31, 129)
    ]
    vector["invalid_receipts"] += [
        receipts(vector, bytes(range(32)), auth_changes={field: value})
        for field, value in (
            ("key_id", ""),
            ("key_id", "a" * 129),
            ("key_id", "A"),
            ("key_id", "a/b"),
            ("algorithm", "HMAC_SHA256_V2"),
            ("signature_hex", "f" * 64),
            ("signed_receipt_sha256", "f" * 64),
        )
    ]
    vector["invalid_receipts"] += [
        receipts(vector, seal_changes={"destination_path": p})
        for p in (
            ".homewalk",
            "a" * 232 + ".homewalk",
            "../a.homewalk",
            "/a.homewalk",
            "a//b.homewalk",
            "A.homewalk",
            "a\\b.homewalk",
        )
    ]
    vector["invalid_receipts"] += [
        receipts(vector, differences=d)
        for d in (
            ("STAGING_VOLUME", "FILESYSTEM_ALLOCATION"),
            ("PUBLISH_TIMESTAMP", "PUBLISH_TIMESTAMP"),
            ("FILESYSTEM_ALLOCATION", "PUBLISH_TIMESTAMP", "STAGING_VOLUME", "UNKNOWN"),
        )
    ]
    vector["invalid_receipts"] += [receipts(vector, seal_changes={"publish_disposition": "FAILED"})]
    vector["invalid_receipts"] += [
        receipts(vector, verification_changes={"member_count": n}) for n in (0, 65536, 65537)
    ]
    return vector


def boundary(name):
    if name in {"members", "members-over-limit"}:
        target = 65536 if name == "members" else 65537
        vector = composition(extra_members=target - 6)
        assert len(vector["members"]) == target
    else:
        length = 67100000
        for _ in range(3):
            vector = composition(payload_bytes=length)
            difference = 67108864 - len(base64.b64decode(vector["archive_base64"]))
            if difference == 0:
                break
            length += difference
        else:
            raise AssertionError("archive endpoint did not converge")
    return {
        k: vector[k]
        for k in ("archive_base64", "archive_sha256", "tree_utf8", "projection_utf8", "receipts")
    }


def cross_index_substitution(original):
    """Two individually consistent inputs with different actual final members."""
    other = case(PROFILES[1])
    projection = json.loads(other["projection_utf8"])
    projection["archive_sha256"] = original["archive_sha256"]
    other["projection_utf8"] = canonical(projection).decode()
    other["archive_sha256"] = original["archive_sha256"]
    receipt = receipts(original, seal_changes={"hash_tree_root_sha256": other["expected_root"]})
    return dict(other_tree=other, receipt=receipt)


def vectors():
    original = composition()
    return dict(
        provenance="ENGRAM_SYNTHETIC_CONSISTENCY_NOT_NATIVE_EXECUTION",
        native_revision="fceb11b0879f276d4a7094dfaada74a9c7df1810",
        composition=original,
        cross_index_substitution=cross_index_substitution(original),
        empty_basename_receipt=receipts(original, seal_changes={"destination_path": "a/.homewalk"}),
        basename_positive_receipts=[
            receipts(original, seal_changes={"destination_path": p})
            for p in ("a/a.homewalk", "a/..homewalk", "a/.b.homewalk")
        ],
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--boundary", choices=["members", "members-over-limit", "archive"])
    args = parser.parse_args()
    if args.boundary:
        json.dump(boundary(args.boundary), sys.stdout)
        raise SystemExit(0)
    expected = json.dumps(vectors(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native seal oracle drift")
    print("Independent seal/archive/tree receipt oracle verified; not native execution")

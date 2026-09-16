"""Independent test-only v2 projection of a pinned small personal capture.

Unchanged original MCAP/source bodies remain exact. All v2 declarations,
padding sources, groups, containers and receipts are Engram-authored synthetic
cases, never a producer publication, qualification or authorization grant.
The grouped-lineage recipe is the pinned ba715806 personal-bounded contract.
"""

import base64
import copy
import io
import json
import sys
import zipfile
from pathlib import Path

from app_source_material_counterexample import artifact_path
from generate_fixtures import message, uuid
from generate_native_composition import document, sha
from generate_native_archive import archive as encode_archive, fixed_literals
from generate_native_index_vectors import canonical, seal as seal_index
from generate_native_manifest import seal as seal_manifest
from generate_native_material import assertion
from generate_native_seal import receipts
from generate_native_tree import KINDS, digest, leaf_fields, rebuild, root
from personal_app_counterexample import joined, personal_receipts

PROFILE = "homewalk.stopped-capture-sensor-views/v2"
PRODUCER = "22ba9d8782713267f78d9e222faa77fe8a51889e"
ROOT = Path(__file__).resolve().parents[2]


def build_case(bundle, count, mutation):
    originals = [base64.b64decode(row["base64"]) for row in bundle["documents"]]
    manifest = json.loads(originals[1])
    with zipfile.ZipFile(io.BytesIO(originals[0])) as archive:
        members = {p: archive.read(p) for p in archive.namelist()}
    inventory_row = next(r for r in manifest["artifacts"] if r["role"] == "STREAM_INDEX")
    inventory = json.loads(members[artifact_path(inventory_row["sha256"])])
    common = json.loads(members[artifact_path(inventory_row["artifact_manifest_sha256"])])
    common["build"].update(
        vcsRevision=PRODUCER,
        sourceCommitSHA256=joined(["homewalk-source-commit-v1", PRODUCER]),
    )
    common["runtime_manifest"]["profile"] = PROFILE
    common["runtime_manifest_sha256"] = sha(canonical(common["runtime_manifest"]))
    manifest["schema_version"] = "1.2.0"
    manifest["extensions"]["x-homewalk-source-profile"] = PROFILE
    inventory.update(
        schema_version="2.0.0",
        inventory_contract="homewalk.complete-mcap-source-inventory/v2",
        profile=PROFILE,
        lineage_contract="homewalk.source-lineage-group/v1",
    )
    attachments, identities = [], {}

    def attach(row, raw, metadata):
        row, metadata = copy.deepcopy(row), copy.deepcopy(metadata)
        old_id = row["artifact_id"]
        content = sha(raw)
        row.update(
            artifact_id=old_id.rsplit(":", 1)[0]
            + ":"
            + joined([PROFILE, manifest["session_id"], row["role"], "", content])[:32],
            sha256=content,
            size_bytes=len(raw),
        )
        metadata.update(
            artifact_id=row["artifact_id"],
            sha256=content,
            size_bytes=len(raw),
            build=copy.deepcopy(common["build"]),
            runtime_manifest=copy.deepcopy(common["runtime_manifest"]),
            runtime_manifest_sha256=common["runtime_manifest_sha256"],
        )
        sidecar = canonical(metadata)
        row["artifact_manifest_sha256"] = sha(sidecar)
        identities[old_id] = row["artifact_id"]
        attachments.append([row, raw, metadata])
        return row

    for row in manifest["artifacts"]:
        if row is inventory_row:
            continue
        path = (
            bundle["member_paths"]["evidence"]
            if row["role"] == "EVIDENCE_LOG"
            else artifact_path(row["sha256"])
        )
        attach(
            row, members[path], json.loads(members[artifact_path(row["artifact_manifest_sha256"])])
        )
    for row in inventory["original_files"]:
        row["artifact_id"] = identities[row["artifact_id"]]
    inventory["mcap_artifact_id"] = identities[inventory["mcap_artifact_id"]]
    current = len({r["original_sha256"] for r in inventory["original_files"]})
    assert current <= count
    template, _, source_metadata = next(
        a
        for a in attachments
        if a[2]["derivation"] == "IMMUTABLE_SOURCE_ATTACHMENT"
        and a[0]["role"] == "CAPTURE_DIAGNOSTIC"
    )
    for ordinal in range(count - current):
        raw = f"ENGRAM_SYNTHETIC_LINEAGE_SOURCE_{ordinal:05d}\n".encode()
        metadata = copy.deepcopy(source_metadata)
        metadata.update(input_sha256=[sha(raw)], parent_lineage_sha256=[])
        row = attach(template, raw, metadata)
        row["parent_artifact_sha256"] = []
        inventory["original_files"].append(
            dict(
                relative_path=f"synthetic-lineage/{ordinal:05d}.txt",
                original_sha256=sha(raw),
                stored_sha256=sha(raw),
                original_size_bytes=len(raw),
                artifact_id=row["artifact_id"],
                encoding="IDENTITY",
            )
        )
    inventory["original_files"].sort(key=lambda r: r["relative_path"])
    hashes = sorted({r["original_sha256"] for r in inventory["original_files"]})
    assert len(hashes) == count
    groups, level = [], 0
    while len(hashes) > 128:
        next_hashes = []
        for offset in range(0, len(hashes), 128):
            inputs = hashes[offset : offset + 128]
            value = dict(
                schema_version="homewalk.source-lineage-group/v1",
                source_profile=PROFILE,
                session_id=manifest["session_id"],
                level=level,
                input_sha256=inputs,
                independent_evidence_root=False,
            )
            if not groups and mutation == "independent-root":
                value["independent_evidence_root"] = True
            if not groups and mutation == "wrong-level":
                value["level"] = 1
            raw = canonical(value)
            metadata = copy.deepcopy(common)
            metadata.update(
                derivation="COMPLETE_SOURCE_LINEAGE_GROUP",
                input_sha256=inputs,
                parent_lineage_sha256=inputs,
            )
            row = attach(template, raw, metadata)
            row["parent_artifact_sha256"] = inputs
            groups.append(attachments[-1])
            next_hashes.append(sha(raw))
        hashes = sorted(set(next_hashes))
        level += 1
    if mutation == "missing-group":
        attachments.remove(groups[0])
    elif mutation == "extra-group":
        row, raw, metadata = copy.deepcopy(groups[0])
        value = json.loads(raw)
        value["level"] = 99
        attach(row, canonical(value), metadata)
    elif mutation in {"group-parent", "group-runtime", "group-size"}:
        row, _, metadata = groups[0]
        if mutation == "group-parent":
            metadata["parent_lineage_sha256"] = []
        elif mutation == "group-runtime":
            metadata["runtime_manifest"]["bundle_identifier"] += ".different"
            metadata["runtime_manifest_sha256"] = sha(canonical(metadata["runtime_manifest"]))
        else:
            metadata["size_bytes"] += 1
    elif mutation == "inventory-root":
        hashes = ["1" * 64]
    elif mutation not in {"control", "independent-root", "wrong-level"}:
        raise ValueError(mutation)
    inventory["source_lineage_sha256"] = hashes
    common.update(input_sha256=hashes, parent_lineage_sha256=hashes)
    inventory_row = attach(inventory_row, canonical(inventory), common)
    inventory_row["parent_artifact_sha256"] = hashes
    manifest["artifacts"] = sorted((a[0] for a in attachments), key=lambda r: r["artifact_id"])
    manifest["extensions"]["x-homewalk-source-inventory-sha256"] = inventory_row["sha256"]
    # Stream selectors reference the new explicit profile's artifact identities.
    for stream in manifest["streams"]:
        if stream.get("artifact_id") in identities:
            stream["artifact_id"] = identities[stream["artifact_id"]]
    return seal_case(bundle, originals, manifest, attachments)


def seal_case(bundle, originals, manifest, attachments):
    index = json.loads(originals[2])
    projection = json.loads(originals[6])
    index["entries"] = []
    leaves, bindings, members, compression = [], [], {}, {}

    def member(
        path,
        raw,
        kind,
        leaf_kind,
        parents,
        identity=None,
        media="application/octet-stream",
        degraded=False,
    ):
        metadata = kind in {"SESSION_MANIFEST", "RECEIPT"}
        members[path], compression[path] = raw, 8 if metadata else 0
        state = dict(
            privacy_label="RESTRICTED",
            applicability="DEGRADED" if degraded else "APPLICABLE",
            degraded_state=manifest["degraded_state"] if degraded else None,
        )
        index["entries"].append(
            dict(
                path=path,
                kind=kind,
                content_sha256=sha(raw),
                uncompressed_size_bytes=len(raw),
                stored_size_bytes=len(fixed_literals(raw)) if metadata else len(raw),
                compression="DEFLATE_FIXED_V1" if metadata else "STORE",
                artifact_id=identity,
                media_type=media,
                parent_sha256=parents,
                **state,
            )
        )
        prefix = {
            "LOGICAL_RECORD": "logical",
            "STREAM_CHUNK": "stream",
            "MEDIA_RANGE": "media",
            "ARTIFACT": "artifact",
            "INDEX": "index",
            "MANIFEST": "manifest",
            "FINAL_PACKAGE_RECEIPT": "receipt",
        }[leaf_kind]
        leaf = dict(
            kind=leaf_kind,
            logical_id=prefix + "/" + sha(raw),
            content_sha256=sha(raw),
            length_bytes=len(raw),
            parent_sha256=parents,
            binds_content_root_sha256=None,
            **state,
        )
        leaf["leaf_sha256"] = digest("leaf", leaf_fields(leaf, True))
        leaves.append(leaf)
        bindings.append(dict(leaf_index=0, member_path=path, offset_bytes=0, length_bytes=len(raw)))

    for row, raw, metadata in attachments:
        sidecar = canonical(metadata)
        row["artifact_manifest_sha256"] = sha(sidecar)
        evidence = row["role"] == "EVIDENCE_LOG"
        path = bundle["member_paths"]["evidence"] if evidence else artifact_path(row["sha256"])
        leaf_kind = {
            "EXACT_FIRST_APPLICABLE_RGB_PROTOBUF": "LOGICAL_RECORD",
            "EXACT_RGB_PAYLOAD_FIELD_7": "MEDIA_RANGE",
            "VERIFIED_COMPLETE_SOURCE_INVENTORY": "INDEX",
        }.get(metadata["derivation"], "STREAM_CHUNK" if evidence else "ARTIFACT")
        member(
            path,
            raw,
            "EVIDENCE_LOG" if evidence else "ARTIFACT",
            leaf_kind,
            row["parent_artifact_sha256"],
            None if evidence else row["artifact_id"],
            "application/x-mcap" if evidence else "application/octet-stream",
        )
        sidecar_id = (
            row["artifact_id"].rsplit(":", 1)[0]
            + ":"
            + joined(["attachment-manifest", sha(sidecar)])[:32]
        )
        member(
            artifact_path(sha(sidecar)),
            sidecar,
            "ARTIFACT",
            "ARTIFACT",
            [row["sha256"]],
            sidecar_id,
            "application/json",
        )
    seal_manifest(manifest)
    raw_manifest = canonical(manifest)
    member(
        "manifest/session.json",
        raw_manifest,
        "SESSION_MANIFEST",
        "MANIFEST",
        [manifest["extensions"]["x-homewalk-source-inventory-sha256"]],
        media="application/json",
        degraded=True,
    )
    pairs = sorted(
        zip(leaves, bindings, strict=True),
        key=lambda p: (KINDS.index(p[0]["kind"]), p[0]["logical_id"]),
    )
    leaves, bindings = map(list, zip(*pairs, strict=True))
    content_root = root(leaves, "content-root")
    final = canonical(dict(content_root_sha256=content_root, status="PASS"))
    member(
        f"receipts/{sha(final)}.json",
        final,
        "RECEIPT",
        "FINAL_PACKAGE_RECEIPT",
        [manifest["parent_receipt_sha256"]],
        media="application/json",
        degraded=True,
    )
    leaves[-1].update(logical_id="receipt/final-package", binds_content_root_sha256=content_root)
    for ordinal, binding in enumerate(bindings):
        binding["leaf_index"] = ordinal
    tree, verification = rebuild(projection["build_request"], leaves)
    index.update(session_manifest_sha256=sha(raw_manifest))
    index["entries"].sort(key=lambda r: r["path"])
    index_raw = canonical(seal_index(index))
    members["index/package-index.json"] = index_raw
    raw_archive = encode_archive(
        [
            (p, members[p], 8 if p == "index/package-index.json" else compression[p])
            for p in ["index/package-index.json"] + sorted(compression)
        ]
    )
    tree_raw = canonical(tree)
    projection.update(
        archive_sha256=sha(raw_archive),
        hash_tree_exact_sha256=sha(tree_raw),
        leaf_bindings=bindings,
        native_receipt=verification,
    )
    pair = receipts(
        dict(
            archive_base64=base64.b64encode(raw_archive).decode(),
            index_utf8=index_raw.decode(),
            members={p: base64.b64encode(v).decode() for p, v in members.items()},
            expected_root=tree["root_sha256"],
        ),
        seal_changes={"schema_version": "1.1.0"},
    )
    docs = [
        raw_archive,
        raw_manifest,
        index_raw,
        pair["seal_utf8"].encode(),
        pair["verification_utf8"].encode(),
        tree_raw,
        canonical(projection),
        *originals[7:],
    ]
    result = dict(
        documents=[
            document(old["role"], raw) for old, raw in zip(bundle["documents"], docs, strict=True)
        ],
        member_paths=bundle["member_paths"],
    )
    personal_receipts(result, originals)
    validation = json.loads(base64.b64decode(result["documents"][7]["base64"]))
    pins = json.loads(
        (
            ROOT / "specs/homewalk-demo/v1/native-manifest-inputs-personal-bounded-ba715806.json"
        ).read_text()
    )["files"]
    validation.update(
        schema_version="1.2.0",
        contract_version="1.2.0",
        validation_profile="PERSONAL_DEVICE_BOUNDED_1_2",
        artifact_count=len(manifest["artifacts"]),
        input_sha256=pins | {validation["manifest_path"]: sha(raw_manifest)},
    )
    validation["operation_id"] = (
        "session-manifest-"
        + sha(
            canonical(
                dict(
                    version="1.2.0",
                    manifest_sha256=manifest["manifest_sha256"],
                    inputs=validation["input_sha256"],
                )
            )
        )[:24]
    )
    validation.pop("receipt_sha256")
    validation["receipt_sha256"] = sha(canonical(validation))
    result["documents"][7] = document(result["documents"][7]["role"], canonical(validation))
    fields, selected = assertion(result)
    fields[1] = ["engram.homewalk-source-verification/v7"]
    fields[2] = ["homewalk-22ba9d8-personal-bounded-verification/v1"]
    fields[17] = [1]
    fields[8] = [
        message(
            {
                1: [role],
                2: [message({1: [uuid(10 + role)], 2: [0]})],
                3: [bytes.fromhex(row["exact_sha256"])],
                4: [row["byte_count"]],
            }
        )
        for role, row in zip([1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13], result["documents"], strict=True)
    ]
    return dict(
        assertion_hex=message(fields).hex(),
        documents=result["documents"],
        selected_base64=base64.b64encode(selected).decode(),
    )


if __name__ == "__main__":
    print(
        json.dumps(
            build_case(json.load(sys.stdin), int(sys.argv[1]), sys.argv[2]), separators=(",", ":")
        )
    )

"""Rebuilt Engram counterexamples starting from retained original 8f members.

No original input file is changed. Explicitly changed declarations/members and
rebuilt container/tree/receipt bytes are synthetic tests, never publications or
consent grants. Unchanged source bytes, including the MCAP, remain exact.
"""

import base64
import io
import json
import sys
import zipfile
from pathlib import Path

from generate_fixtures import message
from generate_native_composition import document, sha
from generate_native_material import assertion, changed_manifest
from generate_native_index_vectors import canonical

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "specs/homewalk-demo/v1/fixtures/app-source-8f16d1b"
DOCUMENTS = [
    ("ARCHIVE", "capture.homewalk"),
    ("SESSION_MANIFEST", "session-manifest.json"),
    ("PACKAGE_INDEX", "package-index.json"),
    ("SEAL_RECEIPT", "package-seal.json"),
    ("PACKAGE_VERIFICATION_RECEIPT", "package-verification.json"),
    ("HASH_TREE", "hash-tree.json"),
    ("TREE_VERIFICATION_RECEIPT", "tree-verification.json"),
    ("MANIFEST_VALIDATION_RECEIPT", "manifest-validation.json"),
    ("CONSENT_RECEIPT", "consent-export-receipt.json"),
    ("EXPORT_RECEIPT", "privacy-export-receipt.json"),
]


def artifact_path(digest):
    return f"artifacts/sha256/{digest[:2]}/{digest}"


def replace_attachment(manifest, members, replacements, overrides, row, raw, inputs, parents):
    """Rebuild the exact native ID, primary and sidecar dependency closure."""
    old_hash, old_sidecar = row["sha256"], row["artifact_manifest_sha256"]
    metadata = json.loads(members[artifact_path(old_sidecar)])
    digest = sha(raw)
    prefix = row["artifact_id"].rsplit(":", 1)[0] + ":"
    primary = sha(
        "\x1f".join(
            [
                "homewalk.stopped-capture-sensor-views/v1",
                manifest["session_id"],
                row["role"],
                "",
                digest,
            ]
        ).encode()
    )
    row.update(
        artifact_id=prefix + primary[:32],
        sha256=digest,
        size_bytes=len(raw),
        parent_artifact_sha256=parents,
    )
    metadata.update(
        artifact_id=row["artifact_id"],
        sha256=digest,
        size_bytes=len(raw),
        input_sha256=inputs,
        parent_lineage_sha256=parents,
    )
    sidecar_raw = canonical(metadata)
    sidecar_hash = sha(sidecar_raw)
    row["artifact_manifest_sha256"] = sidecar_hash
    sidecar_id = prefix + sha(("attachment-manifest\x1f" + sidecar_hash).encode())[:32]
    for old, new, body, identity, lineage in [
        (old_hash, digest, raw, row["artifact_id"], parents),
        (old_sidecar, sidecar_hash, sidecar_raw, sidecar_id, [digest]),
    ]:
        replacements[artifact_path(old)] = (artifact_path(new), body)
        overrides[artifact_path(old)] = {
            "path": artifact_path(new),
            "artifact_id": identity,
            "parent_sha256": lineage,
        }


def changed_source(case, bundle, manifest):
    with zipfile.ZipFile(io.BytesIO(base64.b64decode(bundle["documents"][0]["base64"]))) as archive:
        members = {path: archive.read(path) for path in archive.namelist()}
    inventory_row = next(row for row in manifest["artifacts"] if row["role"] == "STREAM_INDEX")
    inventory = json.loads(members[artifact_path(inventory_row["sha256"])])
    replacements, overrides = {}, {}
    if case.startswith("backpressure-"):
        original = next(
            row
            for row in inventory["original_files"]
            if row["relative_path"] == "capture.terminal.json"
        )
        row = next(
            row for row in manifest["artifacts"] if row["artifact_id"] == original["artifact_id"]
        )
        terminal = json.loads(members[artifact_path(row["sha256"])])
        field = {
            "backpressure-operation": "operationCount",
            "backpressure-durable": "durableControlEvidenceReceiptCount",
        }[case]
        receipt = terminal["backpressureFinalizationReceipt"]
        # UInt64 4 and JSON string "4" have the same U+001F receipt preimage.
        receipt[field] = str(receipt[field])
        raw = canonical(terminal)
        replace_attachment(manifest, members, replacements, overrides, row, raw, [sha(raw)], [])
        original.update(
            artifact_id=row["artifact_id"],
            original_sha256=row["sha256"],
            stored_sha256=row["sha256"],
            original_size_bytes=row["size_bytes"],
        )
    elif case == "inventory-clock-segment":
        inventory["clock_segments"][0]["segment_id_decimal"] = "2"
    elif case == "inventory-clock-rate":
        inventory["clock_segments"][0]["ticks_per_second_decimal"] = "999999999"
    elif case.startswith("inventory-") and case != "inventory-control":
        field, value = {
            "inventory-count": ("message_count_decimal", "2"),
            "inventory-applicable": ("applicable_message_count_decimal", "0"),
            "inventory-source-uncertainty": (
                "maximum_source_uncertainty_ns_decimal",
                "18446744073709551614",
            ),
            "inventory-session-uncertainty": (
                "maximum_session_uncertainty_ns_decimal",
                "18446744073709551614",
            ),
            "inventory-first-time": ("first_session_time_ns_decimal", "0"),
            "inventory-last-time": ("last_session_time_ns_decimal", "2"),
        }[case]
        next(row for row in inventory["channels"] if row["topic"] == "/homewalk/v2/health")[
            field
        ] = value
    elif case != "inventory-control":
        raise ValueError("unsupported changed source")
    hashes = sorted({row["original_sha256"] for row in inventory["original_files"]})
    replace_attachment(
        manifest,
        members,
        replacements,
        overrides,
        inventory_row,
        canonical(inventory),
        hashes,
        hashes,
    )
    manifest["extensions"]["x-homewalk-source-inventory-sha256"] = inventory_row["sha256"]
    overrides["manifest/session.json"] = {"parent_sha256": [inventory_row["sha256"]]}
    manifest["artifacts"].sort(key=lambda row: row["artifact_id"])
    return changed_manifest(
        bundle, manifest, index_overrides=overrides, member_replacements=replacements
    )


def changed_declaration(case):
    bundle = {
        "documents": [document(role, (FIXTURE / name).read_bytes()) for role, name in DOCUMENTS],
        "member_paths": {
            "evidence": "evidence/streams/fd19269eb698bc6df47447069efdde1f555de1e79634962c9bc738a492000655.mcap"
        },
    }
    manifest = json.loads((FIXTURE / "session-manifest.json").read_bytes())
    index_overrides = {}
    if case.startswith(("backpressure-", "inventory-")):
        bundle = changed_source(case, bundle, manifest)
    elif case == "device":
        manifest["device"]["model_family"] = "Unrelated Synthetic Device"
    elif case == "privacy":
        manifest["privacy"]["created_at_utc"] = "2026-08-18T10:00:09.000Z"
    elif case == "closed-time":
        manifest["closed_at_utc"] = "2026-08-18T10:00:13.000Z"
    elif case in {"primary-media", "sidecar-media"}:
        artifact = next(row for row in manifest["artifacts"] if row["role"] == "STREAM_INDEX")
        sidecar = case == "sidecar-media"
        digest = artifact["artifact_manifest_sha256" if sidecar else "sha256"]
        index_overrides[f"artifacts/sha256/{digest[:2]}/{digest}"] = {
            "media_type": "application/octet-stream" if sidecar else "application/json"
        }
    else:
        raise ValueError("unsupported counterexample")
    if not case.startswith(("backpressure-", "inventory-")):
        bundle = changed_manifest(bundle, manifest, index_overrides=index_overrides)
    fields, selected = assertion(bundle)
    fields[1] = ["engram.homewalk-source-verification/v3"]
    fields[2] = ["homewalk-8f16d1b-app-verification/v1"]
    fields[17] = [1]  # canonical NOT_CONFIGURED, not native authentication.
    return {
        "assertion_hex": message(fields).hex(),
        "documents": bundle["documents"],
        "selected_base64": base64.b64encode(selected).decode(),
    }


if __name__ == "__main__":
    print(json.dumps(changed_declaration(sys.argv[1]), separators=(",", ":")))

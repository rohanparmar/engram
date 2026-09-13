"""Rebuilt Engram counterexample retaining original 8f source members.

No original input file is changed. New manifest/container/tree/receipt bytes are
synthetic test inputs, never an actual Homewalk publication or consent grant.
"""

import base64
import json
import sys
from pathlib import Path

from generate_fixtures import message
from generate_native_composition import document
from generate_native_material import assertion, changed_manifest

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


def changed_declaration(case):
    bundle = {
        "documents": [document(role, (FIXTURE / name).read_bytes()) for role, name in DOCUMENTS],
        "member_paths": {
            "evidence": "evidence/streams/fd19269eb698bc6df47447069efdde1f555de1e79634962c9bc738a492000655.mcap"
        },
    }
    manifest = json.loads((FIXTURE / "session-manifest.json").read_bytes())
    index_overrides = {}
    if case == "device":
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

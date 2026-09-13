"""Rebuild test-only personal packages from original bytes supplied on stdin.

No original file is changed. New declarations, containers and receipts are
Engram-authored counterexamples, never producer exports or current authority.
"""

import base64
import io
import json
import sys
import zipfile

from app_source_material_counterexample import artifact_path, replace_attachment
from generate_fixtures import message, uuid
from generate_native_access_receipts import rehash
from generate_native_composition import sha
from generate_native_index_vectors import canonical
from generate_native_material import assertion, changed_manifest, replace_document


def joined(values):
    return sha("\x1f".join(values).encode())


def authorization_hash(authorization, policy_hash):
    return joined(
        [
            "homewalk-capture-consent-authorization-v1",
            authorization["schemaVersion"],
            authorization["status"],
            authorization["sessionID"],
            ",".join(authorization["authorizedModalities"]),
            ",".join(authorization["participantRecordSHA256"]),
            ",".join(authorization["consentRecordSHA256"]),
            authorization["purpose"],
            authorization["zoneID"],
            "UNTIL_MANUAL_DELETION",
            authorization["privacyLabel"],
            authorization["applicability"],
            "NONE",
            authorization["source"],
            authorization["sourceConsentReceiptSHA256"],
            "FULL_PRIVACY_RECORD_V1",
            authorization["sessionPrivacyRecord"]["recordSHA256"],
            "homewalk.personal-device-policy/v1",
            policy_hash,
        ]
    )


def rebuild(case, bundle):
    original_docs = [base64.b64decode(row["base64"]) for row in bundle["documents"]]
    manifest = json.loads(original_docs[1])
    with zipfile.ZipFile(io.BytesIO(original_docs[0])) as archive:
        members = {path: archive.read(path) for path in archive.namelist()}
    inventory_row = next(row for row in manifest["artifacts"] if row["role"] == "STREAM_INDEX")
    inventory = json.loads(members[artifact_path(inventory_row["sha256"])])
    replacements, overrides = {}, {}
    original = next(
        row
        for row in inventory["original_files"]
        if row["relative_path"] == "capture.source-context.json"
    )
    row = next(
        row for row in manifest["artifacts"] if row["artifact_id"] == original["artifact_id"]
    )
    old_context_hash = row["sha256"]
    context = json.loads(members[artifact_path(old_context_hash)])
    authorization = context["consentAuthorization"]
    if case == "expiry-null":
        authorization["expiresAtUTC"] = None
    elif case == "legacy-source":
        authorization["source"] = "REPOSITORY_VALIDATED"
    elif case == "phantom-participant":
        authorization["participantRecordSHA256"] = ["4" * 64]
    elif case == "policy-operator":
        authorization["personalDevicePolicy"]["operatorID"] = (
            authorization["personalDevicePolicy"]["operatorID"].rsplit(":", 1)[0] + ":" + "5" * 32
        )
    elif case == "wrapper-schema":
        authorization["sessionPrivacyRecord"]["schemaVersion"] = (
            "homewalk.capture-session-privacy-record/v1"
        )
    elif case == "acquisition-binding":
        authorization["authorizedModalities"] = ["RGB"]
    elif case == "policy-base64":
        authorization["sessionPrivacyRecord"]["consentSourceJSON"] += "="
    elif case == "context-session":
        context["sessionID"] = context["sessionID"].rsplit(":", 1)[0] + ":" + "5" * 32
    elif case == "inventory-count":
        rgb = next(row for row in inventory["channels"] if row["topic"] == "/homewalk/v2/rgb")
        rgb["message_count_decimal"] = "8"
    elif case not in {"control", "policy-attachment"}:
        raise ValueError("unsupported counterexample")
    # Recompute the native authorization preimage independently. Mutations are
    # not rejected merely because the context's outer hash was left stale.
    authorization["receiptSHA256"] = authorization_hash(authorization, sha(original_docs[8]))
    raw = canonical(context)
    replace_attachment(manifest, members, replacements, overrides, row, raw, [sha(raw)], [])
    original.update(
        artifact_id=row["artifact_id"],
        original_sha256=row["sha256"],
        stored_sha256=row["sha256"],
        original_size_bytes=row["size_bytes"],
    )
    for attachment in manifest["artifacts"]:
        if attachment["parent_artifact_sha256"] != [old_context_hash]:
            continue
        path = artifact_path(attachment["sha256"])
        sidecar_path = artifact_path(attachment["artifact_manifest_sha256"])
        metadata = json.loads(members[sidecar_path])
        if (
            case == "policy-attachment"
            and metadata["derivation"] == "ORIGINAL_PERSONAL_DEVICE_POLICY_JSON"
        ):
            metadata["derivation"] = "ORIGINAL_EMBEDDED_CONSENT_JSON"
            members[sidecar_path] = canonical(metadata)
        replace_attachment(
            manifest,
            members,
            replacements,
            overrides,
            attachment,
            members[path],
            sorted({sha(raw), attachment["sha256"]}),
            [sha(raw)],
        )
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
    rebuilt = changed_manifest(
        bundle, manifest, index_overrides=overrides, member_replacements=replacements
    )
    personal_receipts(rebuilt, original_docs)
    fields, selected = assertion(rebuilt)
    fields[1] = ["engram.homewalk-source-verification/v5"]
    fields[2] = ["homewalk-3def75f-personal-verification/v1"]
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
        for role, row in zip(
            [1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13], rebuilt["documents"], strict=True
        )
    ]
    return {
        "assertion_hex": message(fields).hex(),
        "documents": rebuilt["documents"],
        "selected_base64": base64.b64encode(selected).decode(),
    }


def personal_receipts(bundle, originals):
    archive = base64.b64decode(bundle["documents"][0]["base64"])
    manifest_wire = base64.b64decode(bundle["documents"][1]["base64"])
    manifest = json.loads(manifest_wire)
    validation = json.loads(originals[7])
    validation["input_sha256"][validation["manifest_path"]] = sha(manifest_wire)
    validation["manifest_sha256"] = manifest["manifest_sha256"]
    validation["operation_id"] = (
        "session-manifest-"
        + sha(
            canonical(
                {
                    "version": "1.1.0",
                    "manifest_sha256": manifest["manifest_sha256"],
                    "inputs": validation["input_sha256"],
                }
            )
        )[:24]
    )
    validation.pop("receipt_sha256")
    validation["receipt_sha256"] = sha(canonical(validation))
    replace_document(bundle, 7, canonical(validation))
    source = json.loads(originals[9])
    source["artifact_sha256"] = [sha(archive)]
    source["access_receipt_sha256"] = joined(
        [
            "homewalk.personal-device-evidence-access/v1",
            sha(originals[8]),
            "EXPORT",
            manifest["session_id"],
            "zone:personal-device",
            source["evaluated_at_utc"],
            sha(archive),
        ]
    )
    replace_document(bundle, 9, canonical(rehash(source)))
    privacy = json.loads(originals[10])
    privacy["label_sha256"] = sha(canonical(manifest["privacy"]))
    replace_document(bundle, 10, canonical(rehash(privacy)))


if __name__ == "__main__":
    print(json.dumps(rebuild(sys.argv[1], json.load(sys.stdin)), separators=(",", ":")))

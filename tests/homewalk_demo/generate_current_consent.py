#!/usr/bin/env python3
"""Independent synthetic authority input. No real enrollment or native execution."""

import argparse
import base64
import copy
import hashlib
import json
from pathlib import Path

import generate_native_consent as native
import generate_native_manifest as manifest

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/current-consent-profile.json"
VECTORS = OUTPUT.with_name("current-consent.json")
NEGATIVES = OUTPUT.with_name("current-consent-negatives.json")
LIFECYCLE = OUTPUT.with_name("current-consent-lifecycle.json")
EMPTY_BASELINE = OUTPUT.with_name("current-consent-empty-baseline.json")
COMMAND_DOMAIN = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0"
HEAD_DOMAIN = b"ENGRAM\0CURRENT_CONSENT_HEAD\0V1\0"
ENROLLMENT = "01989abc-0000-7000-8000-000000000030"


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def sha(value):
    return hashlib.sha256(value).hexdigest()


def source(number, wire):
    return {
        "event_id": f"01989abc-0000-7000-8000-{number:012x}",
        "evidence_id": f"01989abc-0000-7000-8000-{number + 256:012x}",
        "bytes_base64": base64.b64encode(wire).decode(),
    }


def seed(number):
    return bytes.fromhex(
        [
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
        ][number]
    )


def sign(profile_wire, wire, key_seed):
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    preimage = (
        COMMAND_DOMAIN + bytes.fromhex(sha(profile_wire)) + len(wire).to_bytes(8, "big") + wire
    )
    return Ed25519PrivateKey.from_private_bytes(key_seed).sign(preimage)


def head(profile_wire, revision, prior, wire, signature):
    import uuid

    return sha(
        HEAD_DOMAIN
        + bytes.fromhex(sha(profile_wire))
        + uuid.UUID(ENROLLMENT).bytes
        + revision.to_bytes(8, "big")
        + bytes.fromhex(prior)
        + len(wire).to_bytes(8, "big")
        + wire
        + signature
    )


def vectors(profile_wire, material_builder=None):
    """Build signed synthetic inputs, optionally using a composed exact manifest.

    material_builder receives a deep-copied {'corpus': dict, 'request': dict}
    after actual attestation/delegation hashes are fixed. It must return the
    exact full native session-manifest bytes. The callback may retain its own
    material bundle; neither the corpus nor historical request is rewritten.
    """
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    installed = json.loads(profile_wire)
    authority_seed = hashlib.sha256(b"ENGRAM PUBLIC SYNTHETIC CONSENT AUTHORITY").digest()
    public_key = (
        Ed25519PrivateKey.from_private_bytes(authority_seed).public_key().public_bytes_raw().hex()
    )
    person = native.participant()
    attestation = b"ENGRAM SYNTHETIC EXPLICIT SELF ATTESTATION; NOT A REAL PARTICIPANT"
    delegation = {
        "contract_version": "engram.current-consent-delegation/v1",
        "enrollment_id": ENROLLMENT,
        "native_tenant_id": person["tenant_id"],
        "native_site_id": person["site_id"],
        "native_session_id": person["session_id"],
        "participant_id": person["participant_id"],
        "authority_id": person["participant_id"],
        "basis": "SELF",
        "attestation_method": "IN_APP_CONFIRMATION",
        "attestation_sha256": sha(attestation),
        "signer_actor_id": "01989abc-0000-7000-8000-000000000024",
        "signer_public_key_hex": public_key,
        "assertions": ["EXPLICIT_CONSENT", "EXPLICIT_REVOCATION"],
    }
    delegation_wire = canonical(delegation)
    grant = native.consent(person)
    grant["authority"]["evidence_sha256"] = sha(attestation)
    grant["authority"]["verification_receipt_sha256"] = sha(delegation_wire)
    native.rehash_consent(grant)
    corpus = {
        "contract_version": "engram.homewalk-consent-corpus/v1",
        "participants": [person],
        "consents": [grant],
        "revocations": [],
    }
    corpus_wire = native.canonical(corpus)
    actual_manifest = json.loads(
        json.dumps(manifest.document())
        .replace(manifest.SITE, native.SITE)
        .replace(f"hw:v2:session:{native.SITE}:{1:032x}", person["session_id"])
        .replace(f"hw:v2:participant:{native.SITE}:{2:032x}", person["participant_id"])
    )
    actual_manifest["privacy"]["tenant_id"] = person["tenant_id"]
    manifest.seal(actual_manifest)
    manifest_wire = manifest.canonical(actual_manifest)
    if material_builder is not None:
        manifest_wire = material_builder(
            copy.deepcopy(
                {
                    "corpus": corpus,
                    "request": native.request(person),
                }
            )
        )
        if not isinstance(manifest_wire, bytes):
            raise TypeError("material_builder must return exact manifest bytes")
        actual_manifest = json.loads(manifest_wire)
    mappings = [
        {
            "engram_purpose": purpose,
            "operation": "PROCESSING",
            "native_purpose": "RECONSTRUCTION",
            "zone_id": "zone:synthetic",
        }
        for purpose in ["fixture", "second-purpose"]
    ]
    coverage = {
        "contract_version": "engram.current-consent-coverage/v1",
        "coverage_protocol": "engram.current-consent-owner/v1",
        "enrollment_id": ENROLLMENT,
        "tenant_id": installed["tenant_id"],
        "site_id": installed["site_id"],
        "receiver_actor_id": installed["receiver_actor_id"],
        "enrollment_actor_id": installed["enrollment_key"]["actor_id"],
        "native_tenant_id": person["tenant_id"],
        "native_site_id": person["site_id"],
        "native_session_id": person["session_id"],
        "imported_revision": 1,
        "manifest_sha256": sha(manifest_wire),
        "baseline_corpus_sha256": sha(corpus_wire),
        "participant_ids": [person["participant_id"]],
        "use_mappings": mappings,
        "retention_policy_id": "synthetic",
        "deletion_policy_sha256": sha(b"SYNTHETIC QUEUE ONLY; NO ERASURE CLAIM"),
        "training_permission": "DENIED",
    }
    enrollment = {
        "contract_version": "engram.current-consent-enrollment/v1",
        "enrollment_id": ENROLLMENT,
        "native_tenant_id": person["tenant_id"],
        "native_site_id": person["site_id"],
        "native_session_id": person["session_id"],
        "imported_revision": 1,
        "manifest_sha256": sha(manifest_wire),
        "corpus": source(0x41, corpus_wire),
        "coverage": source(0x42, canonical(coverage)),
        "participant_authorities": [
            {
                "participant_id": person["participant_id"],
                "authority_id": person["participant_id"],
                "basis": "SELF",
                "attestation_method": "IN_APP_CONFIRMATION",
                "key": {
                    "actor_id": delegation["signer_actor_id"],
                    "public_key_hex": public_key,
                    "not_before_utc": "2026-01-01T00:00:00Z",
                    "not_after_utc": "2027-01-01T00:00:00Z",
                },
                "attestation": source(0x43, attestation),
                "verification": source(0x44, delegation_wire),
            }
        ],
        "use_mappings": mappings,
        "retention_policy_id": "synthetic",
        "deletion_policy_sha256": coverage["deletion_policy_sha256"],
    }
    enrollment_wire = canonical(enrollment)
    enrollment_signature = sign(profile_wire, enrollment_wire, seed(0))
    initial_head = head(profile_wire, 1, "0" * 64, enrollment_wire, enrollment_signature)
    second_manifest = copy.deepcopy(actual_manifest)
    second_manifest["extensions"]["x-revision"] = 2
    manifest.seal(second_manifest)
    second_manifest_wire = manifest.canonical(second_manifest)
    binding = {
        "contract_version": "engram.current-consent-manifest-binding/v1",
        "enrollment_id": ENROLLMENT,
        "request_id": "manifest-revision-2",
        "expected_revision": 1,
        "expected_head_sha256": initial_head,
        "imported_revision": 2,
        "manifest_sha256": sha(second_manifest_wire),
        "historical_corpus": enrollment["corpus"],
    }
    binding_wire = canonical(binding)
    binding_signature = sign(profile_wire, binding_wire, seed(0))
    binding_head = head(profile_wire, 2, initial_head, binding_wire, binding_signature)
    revocation = native.revocation(person, grant)
    revocation["authority"]["evidence_sha256"] = sha(attestation)
    revocation["authority"]["verification_receipt_sha256"] = sha(delegation_wire)
    native.rehash_revocation(revocation)
    current = copy.deepcopy(corpus)
    current["revocations"].append(revocation)
    update = {
        "contract_version": "engram.current-consent-append/v1",
        "enrollment_id": ENROLLMENT,
        "request_id": "withdrawal-1",
        "expected_revision": 1,
        "expected_head_sha256": initial_head,
        "signer_actor_id": delegation["signer_actor_id"],
        "corpus": source(0x45, native.canonical(current)),
    }
    update_wire = canonical(update)
    update_signature = sign(profile_wire, update_wire, authority_seed)
    after_binding = update | {"expected_revision": 2, "expected_head_sha256": binding_head}
    after_binding_wire = canonical(after_binding)
    after_binding_signature = sign(profile_wire, after_binding_wire, authority_seed)
    return {
        "provenance": "ENGRAM_SYNTHETIC_LOCAL_AUTHORITY_NOT_NATIVE_OR_LEGAL_QUALIFICATION",
        "enrollment_utf8": enrollment_wire.decode(),
        "enrollment_signature_hex": enrollment_signature.hex(),
        "enrollment_head_sha256": initial_head,
        "append_utf8": update_wire.decode(),
        "append_signature_hex": update_signature.hex(),
        "append_head_sha256": head(profile_wire, 2, initial_head, update_wire, update_signature),
        "manifest_utf8": manifest_wire.decode(),
        "manifest_sha256": sha(manifest_wire),
        "second_manifest_utf8": second_manifest_wire.decode(),
        "second_manifest_sha256": sha(second_manifest_wire),
        "binding_utf8": binding_wire.decode(),
        "binding_signature_hex": binding_signature.hex(),
        "binding_head_sha256": binding_head,
        "append_after_binding_utf8": after_binding_wire.decode(),
        "append_after_binding_signature_hex": after_binding_signature.hex(),
        "append_after_binding_head_sha256": head(
            profile_wire, 3, binding_head, after_binding_wire, after_binding_signature
        ),
        "public_test_seeds_hex": {
            "enrollment": seed(0).hex(),
            "verifier": seed(1).hex(),
            "participant": authority_seed.hex(),
        },
        "native_deletion_request_id": revocation["deletion_workflow"]["deletion_request_id"],
    }


def profile():
    # RFC8032 public test key; private test material is never deployment setup.
    key = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
    return {
        "contract_version": "engram.current-consent-authority/v1",
        "native_revision": "fceb11b0879f276d4a7094dfaada74a9c7df1810",
        "tenant_id": "01989abc-0000-7000-8000-000000000002",
        "site_id": "01989abc-0000-7000-8000-000000000003",
        "receiver_actor_id": "01989abc-0000-7000-8000-000000000021",
        "source_purpose": "consent-authority",
        "maximum_corpus_bytes": 1048576,
        "enrollment_key": {
            "actor_id": "01989abc-0000-7000-8000-000000000022",
            "public_key_hex": key,
            "not_before_utc": "2026-01-01T00:00:00Z",
            "not_after_utc": "2027-01-01T00:00:00Z",
        },
        "verifier_key": {
            "actor_id": "01989abc-0000-7000-8000-000000000023",
            "public_key_hex": "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "not_before_utc": "2026-01-01T00:00:00Z",
            "not_after_utc": "2027-01-01T00:00:00Z",
        },
    }


def negative_vectors(profile_wire):
    original = vectors(profile_wire)

    def other_manifest_tenant(_inputs):
        value = json.loads(original["manifest_utf8"])
        value["privacy"]["tenant_id"] = "tenant:other"
        manifest.seal(value)
        return manifest.canonical(value)

    return {"wrong_manifest_tenant": vectors(profile_wire, other_manifest_tenant)}


def empty_baseline_vectors(profile_wire):
    """Re-sign complete original inputs, not a malformed checksum/signature shortcut."""
    original = vectors(profile_wire)
    cases = {}
    for name, changes in [
        ("valid", {}),
        ("unknown_basis", {"basis": "UNKNOWN"}),
        ("unknown_method", {"attestation_method": "UNKNOWN"}),
        ("malformed_authority", {"authority_id": "not-a-native-participant"}),
    ]:
        body = json.loads(original["enrollment_utf8"])
        corpus = json.loads(base64.b64decode(body["corpus"]["bytes_base64"]))
        corpus["consents"] = []
        corpus["revocations"] = []
        corpus_wire = native.canonical(corpus)
        body["corpus"] = source(0x41, corpus_wire)
        coverage = json.loads(base64.b64decode(body["coverage"]["bytes_base64"]))
        coverage["baseline_corpus_sha256"] = sha(corpus_wire)
        body["coverage"] = source(0x42, canonical(coverage))
        authority = body["participant_authorities"][0]
        authority.update(changes)
        delegation = json.loads(base64.b64decode(authority["verification"]["bytes_base64"]))
        delegation.update(changes)
        authority["verification"] = source(0x44, canonical(delegation))
        wire = canonical(body)
        signature = sign(profile_wire, wire, seed(0))
        cases[name] = {
            "enrollment_utf8": wire.decode(),
            "enrollment_signature_hex": signature.hex(),
            "enrollment_head_sha256": head(profile_wire, 1, "0" * 64, wire, signature),
            "manifest_sha256": original["manifest_sha256"],
            "public_test_seeds_hex": original["public_test_seeds_hex"],
        }
    return {"provenance": original["provenance"], "cases": cases}


def lifecycle_vectors(profile_wire):
    original = vectors(profile_wire)
    suspension = {
        "contract_version": "engram.current-consent-suspension/v1",
        "enrollment_id": ENROLLMENT,
        "request_id": "coverage-interrupted-1",
        "expected_revision": 1,
        "expected_head_sha256": original["enrollment_head_sha256"],
        "reason": "COVERAGE_INTERRUPTED",
    }
    cases = {}
    for name, changes, key in [
        ("valid", {}, seed(0)),
        ("wrong_signer", {}, seed(1)),
        ("unknown_reason", {"reason": "RESUME"}, seed(0)),
        ("unknown_field", {"complete": True}, seed(0)),
        ("changed_retry", {"reason": "AUTHORITY_WITHDRAWN"}, seed(0)),
    ]:
        wire = canonical(suspension | changes)
        signature = sign(profile_wire, wire, key)
        cases[name] = {
            "command_utf8": wire.decode(),
            "signature_hex": signature.hex(),
            "head_sha256": head(
                profile_wire, 2, original["enrollment_head_sha256"], wire, signature
            ),
        }
    return {
        "provenance": original["provenance"],
        "suspension": cases,
        "append": append_history_vectors(profile_wire, original),
        "resource_boundary": resource_vectors(profile_wire, original),
    }


def resource_vectors(profile_wire, original):
    maximum = json.loads(profile_wire)["maximum_corpus_bytes"]
    body = json.loads(original["enrollment_utf8"])
    corpus = base64.b64decode(body["corpus"]["bytes_base64"])
    corpus += b" " * (maximum - len(corpus))
    body["corpus"]["bytes_base64"] = base64.b64encode(corpus).decode()
    coverage = json.loads(base64.b64decode(body["coverage"]["bytes_base64"]))
    coverage["baseline_corpus_sha256"] = sha(corpus)
    coverage_wire = canonical(coverage)
    body["coverage"]["bytes_base64"] = base64.b64encode(coverage_wire).decode()
    wire = canonical(body)
    signature = sign(profile_wire, wire, seed(0))
    return {
        "exact_corpus_bytes": maximum,
        "corpus_sha256": sha(corpus),
        "coverage_sha256": sha(coverage_wire),
        "enrollment_sha256": sha(wire),
        "enrollment_signature_hex": signature.hex(),
        "enrollment_head_sha256": head(profile_wire, 1, "0" * 64, wire, signature),
    }


def append_history_vectors(profile_wire, original):
    update = json.loads(original["append_after_binding_utf8"])
    prior = json.loads(base64.b64decode(update["corpus"]["bytes_base64"]))
    later = copy.deepcopy(prior["consents"][0])
    later["consent_id"] = "consent:grant-0002"
    later["created_at_utc"] = "2026-07-01T00:00:00Z"
    later["effective_at_utc"] = "2026-07-01T00:00:00Z"
    native.rehash_consent(later)
    next_corpus = copy.deepcopy(prior)
    next_corpus["consents"].append(later)
    removed = copy.deepcopy(next_corpus)
    removed["revocations"] = []
    altered = copy.deepcopy(next_corpus)
    altered["consents"][0]["allowed_purposes"] = ["RECONSTRUCTION"]
    native.rehash_consent(altered["consents"][0])
    altered["revocations"][0]["consent_record_sha256"] = altered["consents"][0][
        "consent_record_sha256"
    ]
    native.rehash_revocation(altered["revocations"][0])
    cases = {}
    key = bytes.fromhex(original["public_test_seeds_hex"]["participant"])
    for number, (name, corpus) in enumerate(
        [("later_grant", next_corpus), ("removed_revocation", removed), ("altered_prior", altered)]
    ):
        command = update | {
            "request_id": name,
            "expected_revision": 3,
            "expected_head_sha256": original["append_after_binding_head_sha256"],
            "corpus": source(0x46 + number, native.canonical(corpus)),
        }
        wire = canonical(command)
        signature = sign(profile_wire, wire, key)
        cases[name] = {
            "command_utf8": wire.decode(),
            "signature_hex": signature.hex(),
            "head_sha256": head(
                profile_wire, 4, original["append_after_binding_head_sha256"], wire, signature
            ),
        }
    changed = canonical(update | {"expected_revision": 4})
    cases["changed_retry"] = {
        "command_utf8": changed.decode(),
        "signature_hex": sign(profile_wire, changed, key).hex(),
    }
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    wire = (json.dumps(profile(), indent=2, sort_keys=True) + "\n").encode()
    for path, content in [
        (OUTPUT, wire),
        (VECTORS, (json.dumps(vectors(wire), indent=2, sort_keys=True) + "\n").encode()),
        (NEGATIVES, (json.dumps(negative_vectors(wire), indent=2, sort_keys=True) + "\n").encode()),
        (
            EMPTY_BASELINE,
            (json.dumps(empty_baseline_vectors(wire), indent=2, sort_keys=True) + "\n").encode(),
        ),
        (
            LIFECYCLE,
            (json.dumps(lifecycle_vectors(wire), indent=2, sort_keys=True) + "\n").encode(),
        ),
    ]:
        if args.check:
            if path.read_bytes() != content:
                raise SystemExit(f"current consent fixture drift: {path.name}")
        else:
            path.write_bytes(content)
    print(f"synthetic startup keys only sha256={hashlib.sha256(wire).hexdigest()}")


if __name__ == "__main__":
    main()

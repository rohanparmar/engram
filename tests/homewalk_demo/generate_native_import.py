"""Join actual synthetic consent authority bytes to the native import package.

This is an independent test recipe, never a real participant or native build.
"""

import argparse
import base64
import hashlib
import json
from pathlib import Path
import uuid

import generate_current_consent as receiver
import generate_native_composition as composition
import generate_native_installation as installation
from generate_fixtures import message
from generate_native_material import assertion

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/native-import.json"


def source_profile_identity(profile):
    preimage = bytearray(b"ENGRAM\0HOMEWALK_LOCAL_SCOPE\0V1\0")
    for field in ("tenant_id", "site_id", "operator_actor_id"):
        preimage.extend(uuid.UUID(profile[field]).bytes)
    for field in ("purpose", "producer_namespace"):
        raw = profile[field].encode()
        preimage.extend(len(raw).to_bytes(8, "big"))
        preimage.extend(raw)
    # Canonical SensitivePersonal enum, no simulated robot identities.
    preimage.extend((4).to_bytes(4, "big"))
    preimage.extend((0).to_bytes(8, "big"))
    return hashlib.sha256(preimage).hexdigest()


def fixtures():
    authority = receiver.profile() | {"source_purpose": "fixture"}
    authority_wire = (json.dumps(authority, indent=2, sort_keys=True) + "\n").encode()
    material = {}

    def compose(inputs):
        material.update(composition.build(consent_inputs=inputs))
        return base64.b64decode(material["documents"][1]["base64"], validate=True)

    consent_vectors = receiver.vectors(authority_wire, material_builder=compose)
    source_profile = {
        "contract_version": "engram.homewalk-source-profile/v1",
        "admission_scope": "local-development-only",
        "execution_mode": "SIMULATION_ONLY",
        "tenant_id": authority["tenant_id"],
        "site_id": authority["site_id"],
        "operator_actor_id": authority["receiver_actor_id"],
        "purpose": "fixture",
        "producer_namespace": "homewalk-native-import-synthetic",
        "privacy_class": "PRIVACY_CLASS_SENSITIVE_PERSONAL",
        "simulated_robot_ids": [],
    }
    source_actors = {
        role: f"01989abc-0000-7000-8000-{number:012x}"
        for role, number in (("capture", 0x51), ("model", 0x52), ("bridge", 0x53), ("human", 0x54))
    }
    retained = installation.fixtures()
    descriptor = json.loads(retained["descriptor_utf8"])
    descriptor.update(
        engram_tenant_id=source_profile["tenant_id"],
        engram_site_id=source_profile["site_id"],
        engram_purpose=source_profile["purpose"],
        producer_namespace=source_profile["producer_namespace"],
        source_profile_sha256=source_profile_identity(source_profile),
        verification_actor_ids=[source_actors["bridge"]],
        native_tenant_id=material["consent_request"]["tenant_id"],
        native_site_id=material["consent_request"]["site_id"],
        native_export_purpose=material["consent_request"]["purpose"],
    )
    fields, selected = assertion(material)
    for number, name in ((3, "verifier_artifact"), (20, "export_policy")):
        reference = descriptor[name]
        fields[number] = [
            message(
                {
                    1: [reference["name"]],
                    2: [reference["version"]],
                    3: [bytes.fromhex(reference["content_sha256"])],
                }
            )
        ]
    descriptor_wire = (json.dumps(descriptor, indent=2) + "\n").encode()
    return {
        "provenance": "ENGRAM_SYNTHETIC_RECEIVER_AND_IMPORT_INPUTS_NOT_NATIVE_EXECUTION",
        "authority_profile_utf8": authority_wire.decode(),
        "consent": consent_vectors,
        "material": material,
        "assertion_hex": message(fields).hex(),
        "selected_member_base64": base64.b64encode(selected).decode(),
        "source_profile_utf8": json.dumps(source_profile, indent=2) + "\n",
        "source_actors": source_actors,
        "installation": {
            "descriptor_utf8": descriptor_wire.decode(),
            "descriptor_reference": installation.reference(descriptor["name"], descriptor_wire),
            "verifier_hex": retained["verifier_hex"],
            "export_policy_hex": retained["export_policy_hex"],
        },
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native import fixture drift")
    print("Synthetic consent/package/install inputs agree; native execution not claimed")

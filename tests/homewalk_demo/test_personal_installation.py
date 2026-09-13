"""Closed personal configuration schemas, not approved scope or current authority."""

import copy
import json
import unittest

import jsonschema

from generate_native_installation import ROOT, fixtures


def configuration():
    descriptor = json.loads(fixtures()["descriptor_utf8"])
    descriptor.update(
        contract_version="engram.homewalk-native-installation/v5",
        homewalk_revision="3def75fba38da3eb7006c2d34ff1dc32da73018e",
        native_profile="homewalk-3def75f-personal-verification/v1",
        personal_policy={
            "name": "synthetic-personal-policy",
            "version": "1",
            "content_sha256": "5" * 64,
        },
    )
    policy = {
        "contract_version": "engram.homewalk-personal-device-policy/v1",
        "name": "synthetic-personal-policy",
        "version": "1",
        "approval_proposal_sha256": "8f9df0182ce68b25167fa00bff0097f1c20a48121165b6c13875c9d3fe91114d",
        "capture_scope": "LOCAL_IPHONE_PERSONAL_OBJECT_PLACE",
        "participant_consent": "NOT_REQUIRED",
        "privacy_label": "RESTRICTED",
        "retention": "UNTIL_MANUAL_DELETION",
        "transfer": "MANUAL_EXPORT_ONLY",
        "teaching": "HUMAN_CONFIRMATION_REQUIRED",
        "controller_actor_id": "01900000-0000-7000-8000-000000000004",
        "native_operator_id": "hw:v2:participant:" + "1" * 32 + ":" + "b" * 32,
    }
    for field in (
        "engram_tenant_id",
        "engram_site_id",
        "engram_purpose",
        "producer_namespace",
        "source_profile_sha256",
        "native_tenant_id",
        "native_site_id",
    ):
        policy[field] = descriptor[field]
    return descriptor, policy


def validator(name):
    schema = json.loads((ROOT / "config/schema" / name).read_text())
    jsonschema.Draft202012Validator.check_schema(schema)
    return jsonschema.Draft202012Validator(schema)


class PersonalInstallationContract(unittest.TestCase):
    def test_both_closed_schemas_refuse_missing_null_and_unknown_fields(self):
        for name, body in zip(
            (
                "homewalk-native-installation-v5.schema.json",
                "homewalk-personal-device-policy-v1.schema.json",
            ),
            configuration(),
            strict=True,
        ):
            checked = validator(name)
            checked.validate(body)
            for key in body:
                with self.subTest(schema=name, field=key):
                    missing = copy.deepcopy(body)
                    del missing[key]
                    self.assertFalse(checked.is_valid(missing))
                    self.assertFalse(checked.is_valid(body | {key: None}))
            self.assertFalse(checked.is_valid(body | {"allow": True}))

    def test_personal_fields_do_not_relax_any_old_installation(self):
        original = json.loads(fixtures()["descriptor_utf8"])
        for version, revision, profile in (
            (
                1,
                "fceb11b0879f276d4a7094dfaada74a9c7df1810",
                "homewalk-fceb11b-native-verification/v1",
            ),
            (
                2,
                "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f",
                "homewalk-aa9aad6-native-verification/v1",
            ),
            (3, "8f16d1ba6fe126491ec7607e3101cafb6a4f423d", "homewalk-8f16d1b-app-verification/v1"),
            (4, "2271d4846bd3dd2ddcad544d68ef7118fefadfe2", "homewalk-2271d48-app-verification/v1"),
        ):
            checked = validator(f"homewalk-native-installation-v{version}.schema.json")
            body = original | {
                "contract_version": f"engram.homewalk-native-installation/v{version}",
                "homewalk_revision": revision,
                "native_profile": profile,
            }
            checked.validate(body)
            for field in (None, configuration()[0]["personal_policy"]):
                with self.subTest(version=version, personal_policy=field):
                    self.assertFalse(checked.is_valid(body | {"personal_policy": field}))


if __name__ == "__main__":
    unittest.main()

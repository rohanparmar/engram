"""Startup shape only: no credentials, installation, qualification or permission."""

import copy
import json
from pathlib import Path
import unittest

import jsonschema
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[2]


def configuration():
    def pin(name):
        return {"path": f"/run/engram/synthetic/{name}", "sha256": "0" * 64}

    def artifact(name):
        return pin(name) | {"name": name, "version": "synthetic-v1"}

    return {
        "contract_version": "engram.local-homewalk-receiving/v1",
        "human_teaching_assertions": False,
        "native_import": {
            "document_manifest": pin("documents.json"),
            "document_root": "/run/engram/synthetic/documents",
            "evidence_access": [
                {
                    "evidence_id": "01989abc-0000-7000-8000-000000000001",
                    "root_id": "synthetic",
                    "relative_path": "original.json",
                    "privacy_class": "SENSITIVE_PERSONAL",
                }
            ],
            "world_profile": pin("world.json"),
            "installation": {
                "descriptor": artifact("descriptor.json"),
                "verifier": artifact("verifier.bin"),
                "export_policy": artifact("export.bin"),
                "hmac_secret": None,
                "maximum_artifact_bytes": 1_048_576,
            },
            "consent_authority": pin("authority.json"),
            "receiver_connection": pin("receiver.private"),
            "limits": {
                "max_input_bytes": 1_073_741_824,
                "max_document_bytes": 268_435_456,
                "max_corpus_bytes": 67_108_864,
                "archive": {
                    "max_archive_bytes": 67_108_864,
                    "max_decoded_bytes": 67_108_864,
                    "max_members": 65_536,
                },
                "tree": {
                    "max_document_bytes": 268_435_456,
                    "max_json_nodes": 4_000_000,
                    "max_json_depth": 64,
                    "max_leaves": 1_000_000,
                    "max_tree_nodes": 2_000_001,
                    "max_parent_digests": 1024,
                    "max_member_bytes": 1_073_741_824,
                    "max_selected_bytes": 1_073_741_824,
                    "max_leaf_bytes": 1_073_741_824,
                },
            },
        },
    }


def objects(value, path=()):
    if isinstance(value, dict):
        yield path, value
        for key, child in value.items():
            yield from objects(child, (*path, key))
    elif isinstance(value, list):
        for index, child in enumerate(value):
            yield from objects(child, (*path, index))


def at(value, path):
    for key in path:
        value = value[key]
    return value


class LocalReceivingSchema(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v1.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        cls.validator = jsonschema.Draft202012Validator(schema)
        aa9_schema = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v2.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(aa9_schema)
        registry = Registry().with_resource(schema["$id"], Resource.from_contents(schema))
        cls.aa9_validator = jsonschema.Draft202012Validator(aa9_schema, registry=registry)

    def test_image_teaching_requires_explicit_native_owner_and_entity_privacy_scope(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v5.schema.json").read_text()
        )
        original = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v1.schema.json").read_text()
        )
        registry = Registry().with_resource(original["$id"], Resource.from_contents(original))
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema, registry=registry)
        value = configuration() | {
            "contract_version": "engram.local-homewalk-receiving/v5",
            "aa9_source_verification": False,
            "app_source_verification": False,
            "app_2271d48_source_verification": True,
            "image_teaching": {"entity_privacy_scope": ["captured-human-teaching"]},
        }
        validator.validate(value)
        for key in value:
            with self.subTest(missing=key):
                self.assertFalse(validator.is_valid({k: v for k, v in value.items() if k != key}))
        for invalid in (
            None,
            {},
            {"entity_privacy_scope": []},
            {"entity_privacy_scope": ["x", "x"]},
            {"entity_privacy_scope": ["with space"]},
            {"entity_privacy_scope": ["é"]},
            {"entity_privacy_scope": ["x" * 257]},
            value["image_teaching"] | {"unknown": True},
        ):
            with self.subTest(image_teaching=invalid):
                self.assertFalse(validator.is_valid(value | {"image_teaching": invalid}))
        self.assertFalse(validator.is_valid(value | {"native_import": None}))
        self.assertFalse(self.validator.is_valid(value))
        self.assertFalse(self.aa9_validator.is_valid(value))

    def test_aa9_profile_is_explicit_and_retains_the_native_shape(self):
        aa9 = {
            "contract_version": "engram.local-homewalk-receiving/v2",
            "human_teaching_assertions": False,
            "aa9_source_verification": True,
        }
        for additions in ({}, {"native_import": None}, {"human_teaching_assertions": True}):
            self.aa9_validator.validate(aa9 | additions)
        self.aa9_validator.validate(configuration() | aa9 | {"aa9_source_verification": False})
        for invalid in (
            aa9 | {"aa9_source_verification": False},
            aa9 | {"contract_version": "engram.local-homewalk-receiving/v1"},
            aa9 | {"aa9_source_verification": 1},
            aa9 | {"unknown_critical_field": False},
            {key: value for key, value in aa9.items() if key != "aa9_source_verification"},
        ):
            with self.subTest(invalid=invalid):
                self.assertFalse(self.aa9_validator.is_valid(invalid))

        for enabled in (False, True):
            self.assertFalse(
                self.validator.is_valid(configuration() | {"aa9_source_verification": enabled})
            )
        for field in ("world_profile", "receiver_connection", "consent_authority"):
            invalid = configuration() | aa9
            del invalid["native_import"][field]
            with self.subTest(missing_native_field=field):
                self.assertFalse(self.aa9_validator.is_valid(invalid))

    def test_personal_profile_requires_policy_and_rejects_participant_plumbing(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v6.schema.json").read_text()
        )
        original = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v1.schema.json").read_text()
        )
        registry = Registry().with_resource(original["$id"], Resource.from_contents(original))
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema, registry=registry)
        value = configuration() | {
            "contract_version": "engram.local-homewalk-receiving/v6",
            "personal_source_verification": True,
            "image_teaching": {"entity_privacy_scope": ["captured-human-teaching"]},
        }
        native = value["native_import"]
        authority = native.pop("consent_authority")
        receiver = native.pop("receiver_connection")
        native["installation"].pop("hmac_secret")
        native["installation"]["personal_policy"] = {
            "path": "/run/engram/synthetic/personal-policy.json",
            "sha256": "0" * 64,
            "name": "personal-policy",
            "version": "synthetic-v1",
        }
        native["limits"]["max_corpus_bytes"] = 0
        validator.validate(value)
        self.assertFalse(self.validator.is_valid(value))
        for path, item in objects(value):
            for key in (None, *item):
                changed = copy.deepcopy(value)
                if key is None:
                    at(changed, path)["unknown_critical_field"] = True
                else:
                    del at(changed, path)[key]
                with self.subTest(path=path, missing=key):
                    self.assertFalse(validator.is_valid(changed))
        for field, pin in (("consent_authority", authority), ("receiver_connection", receiver)):
            changed = copy.deepcopy(value)
            changed["native_import"][field] = pin
            self.assertFalse(validator.is_valid(changed))
        for invalid in (1, -1, True, 0.5, "0", None):
            changed = copy.deepcopy(value)
            changed["native_import"]["limits"]["max_corpus_bytes"] = invalid
            self.assertFalse(validator.is_valid(changed))
        changed = copy.deepcopy(value)
        changed["native_import"]["installation"]["hmac_secret"] = None
        self.assertFalse(validator.is_valid(changed))

    def test_native_human_and_combined_are_explicit_separate_shapes(self):
        self.validator.validate(configuration())
        self.validator.validate(configuration() | {"human_teaching_assertions": True})
        human = {
            "contract_version": "engram.local-homewalk-receiving/v1",
            "human_teaching_assertions": True,
        }
        self.validator.validate(human)
        self.validator.validate(human | {"native_import": None})
        self.assertFalse(self.validator.is_valid(human | {"human_teaching_assertions": False}))

    def test_every_nested_object_is_closed_and_required_fields_are_not_defaulted(self):
        original = configuration()
        for path, value in objects(original):
            changed = copy.deepcopy(original)
            at(changed, path)["unknown_critical_field"] = "deny"
            with self.subTest(path=path):
                self.assertFalse(self.validator.is_valid(changed))
            for key in value:
                if key in {"native_import", "hmac_secret"}:
                    continue
                changed = copy.deepcopy(original)
                del at(changed, path)[key]
                with self.subTest(path=path, missing=key):
                    self.assertFalse(self.validator.is_valid(changed))

    def test_all_fifteen_material_limits_have_exact_positive_integer_ceilings(self):
        original = configuration()
        count = 0
        for path, value in objects(original["native_import"]["limits"]):
            for key, maximum in value.items():
                if not isinstance(maximum, int):
                    continue
                for invalid in (0, -1, True, maximum + 1, 1.5):
                    changed = copy.deepcopy(original)
                    at(changed["native_import"]["limits"], path)[key] = invalid
                    with self.subTest(path=path, key=key, invalid=invalid):
                        self.assertFalse(self.validator.is_valid(changed))
                count += 1
        self.assertEqual(count, 15)

    def test_pins_and_allowlist_have_no_wildcards_or_relative_file_escape(self):
        original = configuration()
        for field, values in (
            ("path", ["relative.json", "/run/bad\npath", "x" * 4097]),
            ("sha256", ["A" * 64, "0" * 63, "*", None]),
        ):
            for value in values:
                changed = copy.deepcopy(original)
                changed["native_import"]["receiver_connection"][field] = value
                with self.subTest(field=field, value=value):
                    self.assertFalse(self.validator.is_valid(changed))
        for value in ([], [{}] * 4097):
            changed = copy.deepcopy(original)
            changed["native_import"]["evidence_access"] = value
            self.assertFalse(self.validator.is_valid(changed))


if __name__ == "__main__":
    unittest.main()

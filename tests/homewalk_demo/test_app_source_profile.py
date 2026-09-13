"""Explicit app assertion isolation; synthetic wire is not producer acceptance."""

import hashlib
import json
import sys
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import ContractError
from engram.homewalk_ingest import (
    decode_aa9_source_verification,
    decode_app_source_verification,
    decode_source_verification,
)
from generate_fixtures import message
from generate_ingest import verification


class AppSourceProfileTest(unittest.TestCase):
    def test_retained_publication_and_auxiliary_inputs_keep_exact_provenance_bytes(self):
        directory = ROOT / "specs/homewalk-demo/v1/fixtures/app-source-8f16d1b"
        provenance = json.loads((directory / "provenance.json").read_text())
        self.assertEqual(len(provenance["files"]), 12)
        for row in provenance["files"]:
            with self.subTest(path=row["path"], origin=row["origin"]):
                raw = (directory / row["path"]).read_bytes()
                self.assertEqual(len(raw), row["bytes"])
                self.assertEqual(hashlib.sha256(raw).hexdigest(), row["sha256"])

    def test_startup_schemas_require_explicit_app_profiles_and_unsigned_native_mode(self):
        schemas = {}
        registry = Registry()
        for path in (ROOT / "config/schema").glob("homewalk-*.schema.json"):
            schema = json.loads(path.read_text())
            schemas[path.name] = schema
            registry = registry.with_resource(schema["$id"], Resource.from_contents(schema))

        def validator(name):
            schema = schemas[name]
            Draft202012Validator.check_schema(schema)
            return Draft202012Validator(schema, registry=registry)

        receiving = validator("homewalk-local-receiving-v3.schema.json")
        body = {
            "contract_version": "engram.local-homewalk-receiving/v3",
            "human_teaching_assertions": False,
            "aa9_source_verification": False,
            "app_source_verification": True,
        }
        receiving.validate(body)
        for invalid in (
            body | {"app_source_verification": False},
            body | {"app_source_verification": 1},
            body | {"grant_consent": True},
            {key: value for key, value in body.items() if key != "aa9_source_verification"},
        ):
            self.assertFalse(receiving.is_valid(invalid))
        for version in (1, 2):
            self.assertFalse(
                validator(f"homewalk-local-receiving-v{version}.schema.json").is_valid(body)
            )

        fixture = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/native-installation.json").read_text()
        )
        descriptor = json.loads(fixture["descriptor_utf8"]) | {
            "contract_version": "engram.homewalk-native-installation/v3",
            "homewalk_revision": "8f16d1ba6fe126491ec7607e3101cafb6a4f423d",
            "native_profile": "homewalk-8f16d1b-app-verification/v1",
        }
        installation = validator("homewalk-native-installation-v3.schema.json")
        installation.validate(descriptor)
        for authentication in (
            {"mode": "HMAC_SHA256_V1", "key_id": "synthetic-key"},
            descriptor["authentication"] | {"key_id": "synthetic-key"},
        ):
            self.assertFalse(installation.is_valid(descriptor | {"authentication": authentication}))
        authority = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/current-consent-profile.json").read_text()
        ) | {
            "contract_version": "engram.current-consent-authority/v3",
            "native_revision": "8f16d1ba6fe126491ec7607e3101cafb6a4f423d",
        }
        current = validator("homewalk-current-consent-authority-v3.schema.json")
        current.validate(authority)
        for body, schema, key in (
            (descriptor, installation, "homewalk_revision"),
            (authority, current, "native_revision"),
        ):
            self.assertFalse(
                schema.is_valid(body | {key: "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f"})
            )

    def test_explicit_unsigned_app_pair_preserves_previous_decoders(self):
        original = verification()
        aa9 = original | {
            1: ["engram.homewalk-source-verification/v2"],
            2: ["homewalk-aa9aad6-native-verification/v1"],
        }
        app = original | {
            1: ["engram.homewalk-source-verification/v3"],
            2: ["homewalk-8f16d1b-app-verification/v1"],
            17: [1],
        }
        value = decode_app_source_verification(message(app))
        self.assertEqual(value.native_profile, "homewalk-8f16d1b-app-verification/v1")
        self.assertEqual(value.authentication, 1)  # Canonical NOT_CONFIGURED.
        decode_source_verification(message(original))
        decode_aa9_source_verification(message(aa9))
        for decoder, fields in (
            (decode_source_verification, app),
            (decode_aa9_source_verification, app),
            (decode_app_source_verification, original),
            (decode_app_source_verification, aa9),
            (decode_app_source_verification, app | {1: aa9[1]}),
            (decode_app_source_verification, app | {2: aa9[2]}),
            (decode_app_source_verification, app | {17: [2]}),
            (decode_app_source_verification, app | {8: app[8][:-1]}),
            (decode_app_source_verification, app | {7: [0]}),
            (decode_app_source_verification, app | {19: [bytes([1, 2, 3])]}),
        ):
            with self.subTest(decoder=decoder.__name__, fields=fields):
                with self.assertRaises(ContractError):
                    decoder(message(fields))
        with self.assertRaises(ContractError):
            decode_app_source_verification(message(app) + b"\xa2\x06\x00")


if __name__ == "__main__":
    unittest.main()

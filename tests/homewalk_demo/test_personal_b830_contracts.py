"""Closed successor configuration and source correlation, without current authority."""

import copy
import json
from pathlib import Path
import unittest

import jsonschema
from referencing import Registry, Resource
from engram.homewalk_demo import ContractError
from engram.homewalk_source_import import (
    decode_personal_b830c82_source_import_verification,
    decode_personal_source_import_request,
    decode_personal_source_import_verification,
    decode_source_import_request,
)
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification
from engram.v1.homewalk_source_import_pb2 import HomewalkSourceImportRequest
from generate_personal_source_import import fixtures
from test_personal_installation import configuration, validator
from test_local_receiving import ROOT as BASE_ROOT, configuration as receiving_configuration

ROOT = Path(__file__).resolve().parents[2]


class PersonalB830Contracts(unittest.TestCase):
    def test_receiving_requires_explicit_history_and_refuses_participant_fields(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-local-receiving-v8.schema.json").read_text()
        )
        original = json.loads(
            (BASE_ROOT / "config/schema/homewalk-local-receiving-v1.schema.json").read_text()
        )
        registry = Registry().with_resource(original["$id"], Resource.from_contents(original))
        jsonschema.Draft202012Validator.check_schema(schema)
        checked = jsonschema.Draft202012Validator(schema, registry=registry)
        body = receiving_configuration() | {
            "contract_version": "engram.local-homewalk-receiving/v8",
            "personal_source_verification": True,
            "image_teaching": {"entity_privacy_scope": ["captured-human-teaching"]},
            "image_history_contract": "engram.homewalk-image-teaching-history/v1",
        }
        native = body["native_import"]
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
        checked.validate(body)
        for key in body:
            self.assertFalse(checked.is_valid({k: v for k, v in body.items() if k != key}))
            self.assertFalse(checked.is_valid(body | {key: None}))
        for field, value in [("consent_authority", authority), ("receiver_connection", receiver)]:
            changed = copy.deepcopy(body)
            changed["native_import"][field] = value
            self.assertFalse(checked.is_valid(changed))
        self.assertFalse(
            checked.is_valid(body | {"contract_version": "engram.local-homewalk-receiving/v7"})
        )

    def test_descriptor_is_separate_and_preserves_required_policy(self):
        old, _ = configuration()
        current = old | {
            "contract_version": "engram.homewalk-native-installation/v6",
            "homewalk_revision": "b830c82f0c329e7ca0c84efc737ae5a42aad641d",
            "native_profile": "homewalk-b830c82-personal-verification/v1",
        }
        schema = json.loads(
            (ROOT / "config/schema/homewalk-native-installation-v6.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        checked = jsonschema.Draft202012Validator(schema)
        checked.validate(current)
        self.assertFalse(checked.is_valid(old))
        self.assertFalse(validator("homewalk-native-installation-v5.schema.json").is_valid(current))
        for key in current:
            with self.subTest(field=key):
                missing = copy.deepcopy(current)
                del missing[key]
                self.assertFalse(checked.is_valid(missing))
                self.assertFalse(checked.is_valid(current | {key: None}))
        self.assertFalse(checked.is_valid(current | {"allow": True}))

    def test_b830_assertion_correlates_only_the_exact_personal_source_closure(self):
        corpus = fixtures()
        request_wire = bytes.fromhex(corpus["request_hex"])
        expected = decode_personal_source_import_request(request_wire)
        old_wire = bytes.fromhex(corpus["assertion_hex"])
        assertion = HomewalkSourceVerification.FromString(old_wire)
        assertion.contract_version = "engram.homewalk-source-verification/v6"
        assertion.native_profile = "homewalk-b830c82-personal-verification/v1"
        wire = assertion.SerializeToString(deterministic=True)
        self.assertEqual(
            decode_personal_b830c82_source_import_verification(wire, expected), assertion
        )
        self.assertEqual(expected.original_wire, request_wire)
        for decoder, payload in [
            (decode_personal_source_import_verification, wire),
            (decode_personal_b830c82_source_import_verification, old_wire),
        ]:
            with self.assertRaises(ContractError):
                decoder(payload, expected)
        request = HomewalkSourceImportRequest.FromString(request_wire)
        request.contract_version = "engram.homewalk-source-import/v1"
        with self.assertRaises(ContractError):
            decode_personal_b830c82_source_import_verification(
                wire, decode_source_import_request(request.SerializeToString())
            )
        assertion.documents[1].exact_sha256 = b"x" * 32
        with self.assertRaises(ContractError):
            decode_personal_b830c82_source_import_verification(
                assertion.SerializeToString(), expected
            )


if __name__ == "__main__":
    unittest.main()

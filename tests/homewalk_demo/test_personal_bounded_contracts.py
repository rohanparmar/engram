"""Explicit bounded assertion correlation; synthetic contracts, no current authority."""

import copy
import json
from pathlib import Path
import unittest

import jsonschema

from engram.homewalk_demo import ContractError
from engram.homewalk_source_import import (
    decode_personal_b830c82_source_import_verification,
    decode_personal_bounded_source_import_verification,
    decode_personal_source_import_request,
    decode_personal_source_import_verification,
    decode_source_import_request,
)
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification
from engram.v1.homewalk_source_import_pb2 import HomewalkSourceImportRequest
from generate_personal_source_import import fixtures
from test_personal_installation import configuration, validator

ROOT = Path(__file__).resolve().parents[2]


class PersonalBoundedContracts(unittest.TestCase):
    def test_bounded_assertion_correlates_only_with_its_exact_personal_command(self):
        corpus = fixtures()
        request_wire = bytes.fromhex(corpus["request_hex"])
        expected = decode_personal_source_import_request(request_wire)
        original = bytes.fromhex(corpus["assertion_hex"])
        assertion = HomewalkSourceVerification.FromString(original)
        assertion.contract_version = "engram.homewalk-source-verification/v7"
        assertion.native_profile = "homewalk-22ba9d8-personal-bounded-verification/v1"
        wire = assertion.SerializeToString(deterministic=True)
        self.assertEqual(
            decode_personal_bounded_source_import_verification(wire, expected), assertion
        )
        self.assertEqual(expected.original_wire, request_wire)
        for decoder, payload in (
            (decode_personal_source_import_verification, wire),
            (decode_personal_b830c82_source_import_verification, wire),
            (decode_personal_bounded_source_import_verification, original),
        ):
            with self.subTest(decoder=decoder.__name__):
                with self.assertRaises(ContractError) as caught:
                    decoder(payload, expected)
                self.assertEqual(caught.exception.code, "unsupported_contract")
        request = HomewalkSourceImportRequest.FromString(request_wire)
        request.contract_version = "engram.homewalk-source-import/v1"
        participant = decode_source_import_request(request.SerializeToString(deterministic=True))
        with self.assertRaises(ContractError) as caught:
            decode_personal_bounded_source_import_verification(wire, participant)
        self.assertEqual(caught.exception.code, "unsupported_contract")
        assertion.documents[1].exact_sha256 = b"x" * 32
        with self.assertRaises(ContractError) as caught:
            decode_personal_bounded_source_import_verification(
                assertion.SerializeToString(), expected
            )
        self.assertEqual(caught.exception.code, "digest_conflict")
        request = expected.request
        request.imported_revision += 1
        different = decode_personal_source_import_request(request.SerializeToString())
        with self.assertRaises(ContractError) as caught:
            decode_personal_bounded_source_import_verification(wire, different)
        self.assertEqual(caught.exception.code, "digest_conflict")

    def test_bounded_descriptor_requires_every_personal_field_and_rejects_older_pairs(self):
        original, _ = configuration()
        current = original | {
            "contract_version": "engram.homewalk-native-installation/v7",
            "homewalk_revision": "22ba9d8782713267f78d9e222faa77fe8a51889e",
            "native_profile": "homewalk-22ba9d8-personal-bounded-verification/v1",
        }
        schema = json.loads(
            (ROOT / "config/schema/homewalk-native-installation-v7.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        checked = jsonschema.Draft202012Validator(schema)
        checked.validate(current)
        self.assertFalse(checked.is_valid(original))
        for previous in [
            "homewalk-native-installation-v5.schema.json",
            "homewalk-native-installation-v6.schema.json",
        ]:
            self.assertFalse(validator(previous).is_valid(current))
        for field in current:
            with self.subTest(field=field):
                missing = copy.deepcopy(current)
                del missing[field]
                self.assertFalse(checked.is_valid(missing))
                self.assertFalse(checked.is_valid(current | {field: None}))
        self.assertFalse(checked.is_valid(current | {"allow": True}))
        for field, wrong in [
            ("contract_version", "engram.homewalk-native-installation/v6"),
            ("homewalk_revision", "b830c82f0c329e7ca0c84efc737ae5a42aad641d"),
            ("native_profile", "homewalk-b830c82-personal-verification/v1"),
        ]:
            self.assertFalse(checked.is_valid(current | {field: wrong}))


if __name__ == "__main__":
    unittest.main()

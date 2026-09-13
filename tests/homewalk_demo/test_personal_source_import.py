"""Independent personal wire contracts; no source authority or capture qualification."""

import json
import hashlib
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import ContractError  # noqa: E402
from engram.homewalk_source_import import (  # noqa: E402
    decode_personal_source_import_request,
    decode_personal_source_import_receipt,
    decode_personal_source_import_verification,
    decode_source_import_request,
    decode_source_import_receipt,
    decode_source_import_verification,
    decode_app_source_import_verification,
    decode_app_2271d48_source_import_verification,
)
from engram.v1.common_pb2 import Scope  # noqa: E402
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification  # noqa: E402
from engram.v1.homewalk_source_import_pb2 import (  # noqa: E402
    HomewalkSourceImportRequest,
    HomewalkSourceImportReceipt,
)
from generate_personal_source_import import fixtures  # noqa: E402


class PersonalSourceImportContract(unittest.TestCase):
    def test_explicit_personal_contract_preserves_independent_exact_wire(self):
        corpus = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/personal-source-import.json").read_text()
        )
        self.assertEqual(corpus, fixtures())
        wire = bytes.fromhex(corpus["request_hex"])
        expected = decode_personal_source_import_request(wire)
        self.assertEqual(expected.original_wire, wire)
        self.assertEqual(expected.request_sha256.hex(), corpus["request_sha256"])
        source = decode_personal_source_import_verification(
            bytes.fromhex(corpus["assertion_hex"]), expected
        )
        self.assertEqual(
            [item.role for item in source.documents], [1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13]
        )
        scope = Scope.FromString(bytes.fromhex(corpus["scope_hex"]))
        receipt_wire = bytes.fromhex(corpus["receipt_hex"])
        receipt = decode_personal_source_import_receipt(receipt_wire, expected, scope)
        self.assertEqual(receipt.phase, 3)
        self.assertEqual(receipt.contract_version, "engram.homewalk-source-import/v2")
        with self.assertRaises(ContractError):
            decode_source_import_request(wire)
        with self.assertRaises(ContractError):
            decode_source_import_receipt(receipt_wire, expected, scope)

    def test_old_assertions_cannot_match_a_personal_command_with_identical_source_closure(self):
        corpus = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/source-import.json").read_text()
        )
        command = HomewalkSourceImportRequest.FromString(bytes.fromhex(corpus["request_hex"]))
        original = decode_source_import_request(command.SerializeToString())
        command.contract_version = "engram.homewalk-source-import/v2"
        personal = decode_personal_source_import_request(command.SerializeToString())
        for version, profile, decoder in (
            (2, "aa9aad6-native", decode_source_import_verification),
            (3, "8f16d1b-app", decode_app_source_import_verification),
            (4, "2271d48-app", decode_app_2271d48_source_import_verification),
        ):
            assertion = HomewalkSourceVerification.FromString(
                bytes.fromhex(corpus["assertions"][0]["wire_hex"])
            )
            assertion.contract_version = f"engram.homewalk-source-verification/v{version}"
            assertion.native_profile = f"homewalk-{profile}-verification/v1"
            assertion.authentication = 1
            wire = assertion.SerializeToString()
            decoder(wire, original)
            with self.assertRaises(ContractError) as error:
                decoder(wire, personal)
            self.assertEqual(error.exception.code, "unsupported_contract")

    def test_personal_rejects_participant_roles_authentication_and_receipt_domains(self):
        corpus = fixtures()
        expected = decode_personal_source_import_request(bytes.fromhex(corpus["request_hex"]))
        for index, role in ((8, 9), (9, 10), (10, 0)):
            assertion = HomewalkSourceVerification.FromString(
                bytes.fromhex(corpus["assertion_hex"])
            )
            assertion.documents[index].role = role
            with self.assertRaises(ContractError):
                decode_personal_source_import_verification(assertion.SerializeToString(), expected)
        assertion = HomewalkSourceVerification.FromString(bytes.fromhex(corpus["assertion_hex"]))
        assertion.authentication = 2
        with self.assertRaises(ContractError):
            decode_personal_source_import_verification(assertion.SerializeToString(), expected)
        scope = Scope.FromString(bytes.fromhex(corpus["scope_hex"]))
        receipt = HomewalkSourceImportReceipt.FromString(bytes.fromhex(corpus["receipt_hex"]))
        receipt.ClearField("receipt_sha256")
        receipt.receipt_sha256 = hashlib.sha256(
            b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V1\0"
            + receipt.SerializeToString(deterministic=True)
        ).digest()
        with self.assertRaises(ContractError) as error:
            decode_personal_source_import_receipt(receipt.SerializeToString(), expected, scope)
        self.assertEqual(error.exception.code, "digest_conflict")


if __name__ == "__main__":
    unittest.main()

"""Pure source-import boundaries, not admitted source or empirical evidence."""

import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import ContractError  # noqa: E402
from engram.homewalk_source_import import (  # noqa: E402
    decode_app_2271d48_source_import_verification,
    decode_app_source_import_verification,
    decode_source_import_request,
    decode_source_import_receipt,
    decode_source_import_verification,
)
from engram.v1.common_pb2 import Scope  # noqa: E402
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification  # noqa: E402
from generate_source_import import fixtures  # noqa: E402


class SourceImportContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.corpus = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/source-import.json").read_text()
        )

    def test_shared_independent_request_vectors(self):
        self.assertEqual(self.corpus, fixtures())
        for case in self.corpus["requests"]:
            with self.subTest(name=case["name"]):
                wire = bytes.fromhex(case["wire_hex"])
                try:
                    decoded = decode_source_import_request(wire)
                except ContractError as error:
                    self.assertEqual(error.code, case["error"])
                else:
                    self.assertIsNone(case["error"])
                    self.assertEqual(decoded.original_wire, wire)
                    self.assertEqual(decoded.request_sha256.hex(), case["request_sha256"])
                    decoded.request.source_session_id = "does-not-rewrite-validated-intent"
                    self.assertEqual(decoded.original_wire, wire)

    def test_app_profile_preserves_exact_source_closure_and_unsigned_mode(self):
        for version, profile, decoder, previous in (
            (
                "engram.homewalk-source-verification/v3",
                "homewalk-8f16d1b-app-verification/v1",
                decode_app_source_import_verification,
                decode_app_2271d48_source_import_verification,
            ),
            (
                "engram.homewalk-source-verification/v4",
                "homewalk-2271d48-app-verification/v1",
                decode_app_2271d48_source_import_verification,
                decode_app_source_import_verification,
            ),
        ):
            for case in self.corpus["assertions"]:
                with self.subTest(name=case["name"]):
                    request = decode_source_import_request(bytes.fromhex(case["request_hex"]))
                    original = bytes.fromhex(case["wire_hex"])
                    with self.assertRaises(ContractError):
                        decoder(original, request)
                    if case["name"] == "old_profile":
                        continue
                    assertion = HomewalkSourceVerification.FromString(original)
                    assertion.contract_version = version
                    assertion.native_profile = profile
                    assertion.authentication = 1
                    wire = assertion.SerializeToString(deterministic=True)
                    with self.assertRaises(ContractError):
                        previous(wire, request)
                    with self.assertRaises(ContractError):
                        decode_source_import_verification(wire, request)
                    try:
                        value = decoder(wire, request)
                    except ContractError as error:
                        self.assertEqual(error.code, case["error"])
                    else:
                        self.assertIsNone(case["error"])
                        self.assertEqual(value, assertion)
                    assertion.authentication = 2
                    with self.assertRaises(ContractError):
                        decoder(assertion.SerializeToString(deterministic=True), request)

    def test_assertion_requires_exact_source_closure_without_model_inputs(self):
        for case in self.corpus["assertions"]:
            with self.subTest(name=case["name"]):
                request = decode_source_import_request(bytes.fromhex(case["request_hex"]))
                try:
                    decode_source_import_verification(bytes.fromhex(case["wire_hex"]), request)
                except ContractError as error:
                    self.assertEqual(error.code, case["error"])
                else:
                    self.assertIsNone(case["error"])

    def test_receipt_owns_source_phases_and_cannot_advertise_semantic_effects(self):
        request = decode_source_import_request(bytes.fromhex(self.corpus["request_hex"]))
        scope = Scope.FromString(bytes.fromhex(self.corpus["scope_hex"]))
        for case in self.corpus["receipts"]:
            with self.subTest(name=case["name"]):
                try:
                    decode_source_import_receipt(bytes.fromhex(case["wire_hex"]), request, scope)
                except ContractError as error:
                    self.assertEqual(error.code, case["error"])
                else:
                    self.assertIsNone(case["error"])


if __name__ == "__main__":
    unittest.main()

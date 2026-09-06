"""V2 receipt correlation never widens the v1 consumer."""

import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import ContractError, decode_import_receipt, decode_import_request  # noqa: E402
from engram.homewalk_ingest import decode_verified_import_receipt, decode_verified_import_request  # noqa: E402
from engram.v1.common_pb2 import Scope  # noqa: E402


class VerifiedResponseTests(unittest.TestCase):
    def test_independent_v2_receipt_bindings_and_v1_rejection(self):
        corpus = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/verified-responses.json").read_text()
        )
        for case in corpus["cases"]:
            with self.subTest(case=case["name"]):
                expected = decode_verified_import_request(
                    bytes.fromhex(case.get("request_wire_hex", corpus["request_wire_hex"]))
                )
                scope = Scope.FromString(
                    bytes.fromhex(case.get("scope_wire_hex", corpus["scope_wire_hex"]))
                )
                wire = bytes.fromhex(case["wire_hex"])
                if case["error"]:
                    with self.assertRaisesRegex(ContractError, "^" + case["error"] + "$"):
                        decode_verified_import_receipt(wire, expected, scope)
                else:
                    decode_verified_import_receipt(wire, expected, scope)
                    inner = decode_import_request(
                        expected.request.import_request.SerializeToString(deterministic=True)
                    )
                    with self.assertRaisesRegex(ContractError, "^unsupported_contract$"):
                        decode_import_receipt(wire, inner, scope)

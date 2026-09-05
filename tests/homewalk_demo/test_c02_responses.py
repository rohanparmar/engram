"""Consumer response integrity is distinct from durable server-stage acceptance."""

from pathlib import Path
import hashlib
import json
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import decode_import_receipt, decode_import_request, ContractError  # noqa: E402
from engram.v1.common_pb2 import Scope, PRIVACY_CLASS_SITE_INTERNAL  # noqa: E402
from engram.v1.homewalk_demo_pb2 import HomewalkImportReceipt, HOMEWALK_IMPORT_PHASE_STARTED  # noqa: E402
from test_c02_contract import request, uuid  # noqa: E402


class ResponseContractTest(unittest.TestCase):
    def test_shared_receipt_wires_check_complete_stage_invariants(self):
        corpus = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/responses.json").read_text())
        expected = decode_import_request(bytes.fromhex(corpus["request_wire_hex"]))
        scope = Scope.FromString(bytes.fromhex(corpus["scope_wire_hex"]))
        for case in corpus["cases"]:
            with self.subTest(case=case["name"]):
                case_scope = (
                    Scope.FromString(bytes.fromhex(case["scope_wire_hex"]))
                    if "scope_wire_hex" in case
                    else scope
                )
                if case["error"]:
                    with self.assertRaisesRegex(ContractError, "^" + case["error"] + "$"):
                        decode_import_receipt(bytes.fromhex(case["wire_hex"]), expected, case_scope)
                else:
                    decode_import_receipt(bytes.fromhex(case["wire_hex"]), expected, case_scope)

    def test_started_receipt_binds_hash_request_and_scope(self):
        expected = decode_import_request(request().SerializeToString(deterministic=True))
        scope = Scope(
            tenant_id=uuid(10),
            site_id=uuid(11),
            purpose="fixture-contract",
            privacy_class=PRIVACY_CLASS_SITE_INTERNAL,
        )
        receipt = HomewalkImportReceipt(
            contract_version="engram.homewalk-import/v1",
            import_id=uuid(12),
            phase=HOMEWALK_IMPORT_PHASE_STARTED,
            source_package_sha256=b"\x11" * 32,
            request_sha256=expected.request_sha256,
            scope=scope,
            receipt_revision=1,
        )
        receipt.receipt_sha256 = hashlib.sha256(
            b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V1\0" + receipt.SerializeToString(deterministic=True)
        ).digest()
        wire = receipt.SerializeToString(deterministic=True)
        self.assertEqual(
            decode_import_receipt(wire, expected, scope).phase, HOMEWALK_IMPORT_PHASE_STARTED
        )
        receipt.receipt_sha256 = b"\x00" * 32
        with self.assertRaisesRegex(ContractError, "digest_conflict"):
            decode_import_receipt(receipt.SerializeToString(deterministic=True), expected, scope)


if __name__ == "__main__":
    unittest.main()

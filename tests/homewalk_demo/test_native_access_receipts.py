"""Independent checks of the historical access-receipt oracle, not authority."""

import copy
import hashlib
import json
import unittest
from pathlib import Path

from generate_native_access_receipts import OUTPUT, digest, fixtures, rehash

try:
    import jsonschema
except ImportError:
    jsonschema = None

ROOT = Path(__file__).resolve().parents[2]


class NativeAccessReceiptOracle(unittest.TestCase):
    def test_exact_oracle_and_separate_native_hashes(self):
        expected = fixtures()
        self.assertEqual(json.loads(OUTPUT.read_text()), expected)
        for case in expected["cases"]:
            wire = case["wire"].encode()
            self.assertEqual(hashlib.sha256(wire).hexdigest(), case["exact_sha256"])
            receipt = json.loads(wire)
            self.assertEqual(rehash(copy.deepcopy(receipt)), receipt)
            self.assertNotEqual(case["exact_sha256"], case["operation_receipt_sha256"])

    def test_semantic_negatives_are_not_disguised_hash_failures(self):
        for case in fixtures()["negative_cases"]:
            if case["expected_error"] != "HashMismatch":
                receipt = json.loads(case["wire"])
                self.assertEqual(rehash(copy.deepcopy(receipt)), receipt)

    def test_operation_identity_is_separately_bound(self):
        case = next(
            case
            for case in fixtures()["negative_cases"]
            if case["name"] == "wrong-identity-valid-outer-hash"
        )
        receipt = json.loads(case["wire"])
        expected = receipt.pop("operation_receipt_sha256")
        self.assertEqual(digest(receipt), expected)
        self.assertNotEqual(rehash(copy.deepcopy(receipt))["operation_id"], receipt["operation_id"])

    @unittest.skipIf(jsonschema is None, "jsonschema unavailable: machine-schema check not run")
    def test_closed_machine_schemas_cover_both_original_families(self):
        for family in ("consent", "export"):
            schema = json.loads(
                (
                    ROOT / f"config/schema/homewalk-native-{family}-receipt-v1.schema.json"
                ).read_text()
            )
            jsonschema.Draft202012Validator.check_schema(schema)
            validator = jsonschema.Draft202012Validator(
                schema, format_checker=jsonschema.FormatChecker()
            )
            for case in fixtures()["cases"]:
                if case["family"] != family:
                    continue
                receipt = json.loads(case["wire"])
                validator.validate(receipt)
                for field in receipt:
                    changed = copy.deepcopy(receipt)
                    del changed[field]
                    self.assertFalse(validator.is_valid(changed), field)
                changed = receipt | {"current_authorization": True}
                self.assertFalse(validator.is_valid(changed))


if __name__ == "__main__":
    unittest.main()

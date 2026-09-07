"""Independent Python hash/timestamp and retained source-pin fixture checks."""

import hashlib
import json
import unittest

from generate_native_manifest import OUTPUT, ROOT, canonical, expected


class NativeManifestOracle(unittest.TestCase):
    def test_fixture_matches_independent_python_oracle(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), expected())

    def test_hash_valid_invalid_vectors_exercise_intrinsics_not_bad_checksums(self):
        fixtures = json.loads(OUTPUT.read_text())
        for vector in fixtures["vectors"] + fixtures["invalid"]:
            with self.subTest(name=vector["name"]):
                document = json.loads(vector["raw_json"])
                digest = document.pop("manifest_sha256")
                self.assertEqual(hashlib.sha256(canonical(document)).hexdigest(), digest)
                label = document["privacy"]
                label_id = label.pop("label_id")
                self.assertEqual(
                    "privacy:" + hashlib.sha256(canonical(label)).hexdigest(), label_id
                )
        for vector in fixtures["invalid_receipts"]:
            with self.subTest(receipt=vector["name"]):
                receipt = json.loads(vector["raw_json"])
                digest = receipt.pop("receipt_sha256")
                self.assertEqual(hashlib.sha256(canonical(receipt)).hexdigest(), digest)

    def test_installed_input_pin_contract_is_closed_and_exact(self):
        pins = json.loads((ROOT / "specs/homewalk-demo/v1/native-manifest-inputs.json").read_text())
        self.assertEqual(set(pins), {"contract_version", "source_revision", "files"})
        self.assertEqual(pins["source_revision"], "fceb11b0879f276d4a7094dfaada74a9c7df1810")
        self.assertEqual(
            pins["files"],
            {
                "docs/contracts/session-manifest.md": "b56bdd2dbc674f3ae6896146d5fc186ab512f0e90f1b8af762438873d4fc0cf0",
                "examples/session-manifest.json": "5551dc29cff399f01d229043938f06cbe5425b5cde1d7529be1b083ad887b32a",
                "proto/homewalk/v2/session.proto": "3186b6955a2197b5b60f44d7c61deaeeae420f0ac8ba7b7fb9f625c626baff26",
                "schemas/privacy-label.schema.json": "f6321b64cea577c463ad4f0a613fd055792abecbfe51fe2e03f53816e6156c4f",
                "schemas/session-manifest.schema.json": "83804eced27472409e89d759e1551c46698271f5b82adb8db63c9ab654406ee1",
            },
        )

    def test_receipt_schema_matches_actual_output_fields(self):
        schema = json.loads(
            (ROOT / "specs/homewalk-demo/v1/manifest-validation-receipt-v1.schema.json").read_text()
        )
        self.assertFalse(schema["additionalProperties"])
        for vector in json.loads(OUTPUT.read_text())["vectors"]:
            receipt = json.loads(vector["receipt_json"])
            self.assertEqual(set(receipt), set(schema["required"]))
            self.assertEqual(set(receipt), set(schema["properties"]))


if __name__ == "__main__":
    unittest.main()

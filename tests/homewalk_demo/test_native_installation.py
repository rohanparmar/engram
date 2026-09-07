"""Independent installation shape/hash oracle, not native execution or authority."""

import hashlib
import json
import unittest

from generate_native_installation import OUTPUT, ROOT, fixtures

try:
    import jsonschema
except ImportError:
    jsonschema = None


class NativeInstallationOracle(unittest.TestCase):
    def test_fixture_has_exact_independent_bytes(self):
        expected = fixtures()
        self.assertEqual(json.loads(OUTPUT.read_text()), expected)
        self.assertGreater(len(expected["cases"]), 100)
        for case in expected["cases"]:
            with self.subTest(case=case["name"]):
                self.assertEqual(
                    hashlib.sha256(case["descriptor_utf8"].encode()).hexdigest(),
                    case["descriptor_reference"]["content_sha256"],
                )
        for field in ("verifier_hex", "export_policy_hex"):
            with self.assertRaises(UnicodeDecodeError):
                bytes.fromhex(expected[field]).decode()

    def test_fixture_names_unique_and_distinct_claims(self):
        cases = fixtures()["cases"]
        self.assertEqual(len(cases), len({case["name"] for case in cases}))
        self.assertTrue(any(case["schema_valid"] and not case["accepted"] for case in cases))
        self.assertTrue(any(case["accepted"] and case["secret_bytes"] for case in cases))

    @unittest.skipIf(jsonschema is None, "jsonschema unavailable: machine schema not run")
    def test_closed_machine_schema(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-native-installation-v1.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        for case in fixtures()["cases"]:
            with self.subTest(case=case["name"]):
                self.assertEqual(
                    validator.is_valid(json.loads(case["descriptor_utf8"])), case["schema_valid"]
                )


if __name__ == "__main__":
    unittest.main()

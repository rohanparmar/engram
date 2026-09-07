"""Synthetic Python hash/schema evidence; never native or current-authority proof."""

import copy
import json
import unittest

from generate_native_consent import (
    OUTPUT,
    SCHEMA,
    canonical,
    digest,
    endpoint_corpus,
    endpoint_vectors,
    evaluation_vectors,
    integrity_vectors,
    numeric_vectors,
    rebind,
    schema,
    vectors,
    version_corpus,
    version_vectors,
)

try:
    import jsonschema
except ImportError:
    jsonschema = None


class NativeConsentOracle(unittest.TestCase):
    def test_exact_oracle_fixture_and_schema_regeneration(self):
        expected = vectors() | {
            "evaluation_cases": evaluation_vectors(),
            "endpoint_cases": endpoint_vectors(),
            "numeric_cases": numeric_vectors(),
            "integrity_cases": integrity_vectors(),
            "version_cases": version_vectors(),
        }
        self.assertEqual(json.loads(OUTPUT.read_text()), expected)
        self.assertEqual(json.loads(SCHEMA.read_text()), schema())

    def test_every_actual_endpoint_matches_its_independent_raw_hash(self):
        for case in endpoint_vectors():
            raw = canonical(endpoint_corpus(case["kind"], case["count"]))
            self.assertEqual(len(raw), case["bytes"])
            self.assertEqual(digest(raw), case["raw_sha256"])

    def test_literal_decisions_capture_native_temporal_and_revocation_nuances(self):
        cases = {c["name"]: c["expected"] for c in evaluation_vectors()}
        self.assertEqual(cases["optional participant still needs grant"], "AbsentConsent")
        self.assertEqual(cases["old revocation still blocks newer grant"], "ConsentRevoked")
        self.assertEqual(cases["revocation at commit is a race"], "RevocationRace")
        self.assertEqual(cases["revocation at plan is not a race"], "ConsentRevoked")
        self.assertEqual(cases["same effective time uses greatest identifier"], "ConsentDenied")
        self.assertEqual(cases["exclusive retention expiry"], "ConsentExpired")
        self.assertEqual(cases["exclusive consent expiry"], "ConsentExpired")
        self.assertEqual(cases["pre-epoch submicrosecond comparison"], "CONSISTENT")

    def test_hash_chain_detects_authority_and_audit_mutations(self):
        original = vectors()["corpus"]
        for category, field in (
            ("participants", "privacy_label"),
            ("consents", "state"),
            ("revocations", "reason"),
        ):
            changed = copy.deepcopy(original)
            changed[category][0][field] = "synthetic mutation"
            rebind(changed)
            self.assertNotEqual(changed[category][0], original[category][0])
            self.assertNotEqual(
                changed["revocations"][0]["operation_receipt_sha256"],
                original["revocations"][0]["operation_receipt_sha256"],
            )

    def test_version_recipes_bind_complete_rehashed_corpora(self):
        cases = version_vectors()
        self.assertEqual(len(cases), 63)
        self.assertEqual(sum(c["expected"] == "CONSISTENT" for c in cases), 7)
        self.assertEqual(sum(c["expected"] == "UnsupportedVersion" for c in cases), 14)
        self.assertEqual(sum(c["expected"] == "InvalidRecord" for c in cases), 42)
        original = vectors()["corpus"]
        for case in cases:
            with self.subTest(case=case["name"]):
                corpus = version_corpus(case)
                raw = canonical(corpus)
                self.assertEqual(digest(raw), case["raw_sha256"])
                self.assertEqual(len(raw), case["bytes"])
                self.assertEqual(
                    corpus["consents"][0]["participant_record_sha256"],
                    corpus["participants"][0]["participant_record_sha256"],
                )
                self.assertEqual(
                    corpus["revocations"][0]["consent_record_sha256"],
                    corpus["consents"][0]["consent_record_sha256"],
                )
                if case["path"] != "/contract_version" and case["expected"] != "CONSISTENT":
                    self.assertNotEqual(
                        corpus["revocations"][0]["operation_receipt_sha256"],
                        original["revocations"][0]["operation_receipt_sha256"],
                    )

    @unittest.skipIf(
        jsonschema is None, "jsonschema unavailable: native consent machine-schema check NOT_RUN"
    )
    def test_machine_schema_all_valid_corpora_and_numeric_endpoints(self):
        document = schema()
        jsonschema.Draft202012Validator.check_schema(document)
        validator = jsonschema.Draft202012Validator(
            document, format_checker=jsonschema.FormatChecker()
        )
        for case in evaluation_vectors():
            validator.validate(json.loads(case["corpus_utf8"]))
        for case in numeric_vectors():
            self.assertEqual(
                validator.is_valid(json.loads(case["corpus_utf8"])), case["accepted"], case["name"]
            )
        for case in endpoint_vectors():
            self.assertEqual(
                validator.is_valid(endpoint_corpus(case["kind"], case["count"])),
                case["accepted"],
                case,
            )
        for case in version_vectors():
            self.assertEqual(
                validator.is_valid(version_corpus(case)),
                case["expected"] == "CONSISTENT",
                case["name"],
            )
        unknown = copy.deepcopy(vectors()["corpus"])
        unknown["current_authorized"] = True
        self.assertFalse(validator.is_valid(unknown))
        missing = copy.deepcopy(vectors()["corpus"])
        del missing["consents"][0]["degraded_state"]
        self.assertFalse(validator.is_valid(missing))


if __name__ == "__main__":
    unittest.main()

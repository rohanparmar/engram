"""Independent consumer checks; synthetic inputs are not qualified inference."""

from pathlib import Path
import json
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from generate_fixtures import message, uuid
from engram.homewalk_demo import ContractError
from engram.homewalk_ingest import (
    decode_candidate_assessment,
    decode_source_verification,
    decode_verified_import_request,
    decode_import_verification,
)

from generate_ingest import assessment, fixtures, verification, verified_import


class AssessmentContractTests(unittest.TestCase):
    def test_shared_independent_corpus(self):
        document = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/ingest.json").read_text())
        self.assertEqual(document, fixtures())
        decoders = {
            "assessment": decode_candidate_assessment,
            "verification": decode_source_verification,
            "import": decode_verified_import_request,
        }
        for case in document["cases"]:
            with self.subTest(kind=case["kind"], name=case["name"]):
                try:
                    value = decoders[case["kind"]](bytes.fromhex(case["wire_hex"]))
                except ContractError as error:
                    self.assertEqual(error.code, case["error"])
                else:
                    self.assertIsNone(case["error"])
                    if case["kind"] == "import":
                        self.assertEqual(value.request_sha256.hex(), case["request_sha256"])

    def test_explicit_zero_confidence_is_not_missing_or_calibrated(self):
        result = decode_candidate_assessment(message(assessment()))
        self.assertTrue(result.HasField("initial_confidence_ppm"))
        self.assertEqual(result.initial_confidence_ppm, 0)
        self.assertEqual(result.calibration_status, 1)

    def test_missing_confidence_cannot_be_filled_from_review_or_uncertainty(self):
        with self.assertRaisesRegex(ContractError, "invalid_argument"):
            decode_candidate_assessment(message(assessment() | {9: []}))

    def test_identity_keeps_new_entity_and_does_not_normalize_bad_mass(self):
        alternatives = [
            message({2: [1], 3: [200_000]}),
            message({1: [uuid(9)], 3: [800_000]}),
        ]
        result = decode_candidate_assessment(message(assessment() | {14: alternatives}))
        self.assertTrue(result.identity_distribution[0].new_entity)
        self.assertEqual(result.identity_distribution[1].probability_ppm, 800_000)
        for values in (
            alternatives[1:],
            alternatives[::-1],
            alternatives + alternatives[1:],
            [message({2: [1], 3: [999_998]})],
            [message({2: [1]})],
            [message({2: [0], 3: [1_000_000]})],
        ):
            with self.subTest(values=values):
                with self.assertRaisesRegex(ContractError, "invalid_argument"):
                    decode_candidate_assessment(message(assessment() | {14: values}))

    def test_calibration_claim_requires_exact_profile_and_evaluation_reference(self):
        profile = message({1: ["synthetic-calibration"], 2: ["v1"], 3: [b"\x33" * 32]})
        source = message({1: [uuid(4)], 2: [0]})
        calibrated = assessment() | {10: [2], 11: ["synthetic-only"], 12: [profile], 13: [source]}
        result = decode_candidate_assessment(message(calibrated))
        self.assertEqual(result.calibration_evaluation_receipt.evidence_ref_ordinal, 0)
        for fields in (
            assessment() | {10: [2]},
            assessment() | {12: [profile]},
            calibrated | {11: []},
            calibrated | {12: []},
            calibrated | {13: []},
            calibrated | {10: [99]},
        ):
            with self.subTest(fields=fields):
                with self.assertRaisesRegex(ContractError, "invalid_argument"):
                    decode_candidate_assessment(message(fields))


class SourceVerificationTests(unittest.TestCase):
    def test_shared_import_pair_correlations(self):
        document = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/ingest.json").read_text())
        for case in document["pairs"]:
            with self.subTest(name=case["name"]):
                request = decode_verified_import_request(bytes.fromhex(case["request_hex"]))
                wire = bytes.fromhex(case["verification_hex"])
                decode_source_verification(wire)  # Every assertion is independently shape-valid.
                try:
                    decode_import_verification(wire, request)
                except ContractError as error:
                    self.assertEqual(error.code, case["error"])
                else:
                    self.assertIsNone(case["error"])

    def test_native_digest_domains_are_preserved_not_reinterpreted(self):
        result = decode_source_verification(message(verification()))
        self.assertNotEqual(result.manifest_self_sha256, result.documents[1].exact_sha256)
        self.assertNotEqual(result.logical_root_sha256, result.content_merkle_root_sha256)
        self.assertEqual(result.authentication, 1)

    def test_package_pass_does_not_stand_in_for_full_tree_or_retained_documents(self):
        for fields in (
            verification() | {19: [bytes([1, 2, 3])]},
            verification() | {8: verification()[8][:-1]},
            verification() | {6: [b"\x99" * 32]},
            verification() | {7: [102]},
            verification() | {17: []},
            verification() | {18: []},
            verification() | {12: [b"short"]},
            verification() | {3: []},
            verification() | {20: []},
        ):
            with self.subTest(tags=[tag for tag in fields if fields[tag] != verification()[tag]]):
                with self.assertRaisesRegex(ContractError, "invalid_argument"):
                    decode_source_verification(message(fields))

    def test_verified_import_requires_explicit_source_and_assessment_events(self):
        wire = message(verified_import())
        result = decode_verified_import_request(wire)
        self.assertEqual(result.original_wire, wire)
        self.assertEqual(result.request.source_verification_event_id, uuid(3))
        for fields in (
            verified_import() | {3: []},
            verified_import() | {4: [uuid(3)]},
            verified_import() | {5: []},
            verified_import() | {5: [uuid(99)]},
        ):
            with self.assertRaisesRegex(ContractError, "invalid_argument"):
                decode_verified_import_request(message(fields))

    def test_import_binds_native_exact_hashes_revision_and_membership(self):
        request = decode_verified_import_request(message(verified_import()))
        result = decode_import_verification(message(verification()), request)
        self.assertEqual(result.archive_sha256, b"\x01" * 32)
        for change in (
            {4: ["another-session"]},
            {5: [2]},
            {
                18: [
                    message(
                        {
                            1: [message({1: [uuid(99)], 2: [0]})],
                            2: ["hw:v2:artifact:synthetic-mcap"],
                            3: [b"\x41" * 32],
                            4: [512],
                        }
                    )
                ]
            },
        ):
            with self.assertRaisesRegex(ContractError, "digest_conflict"):
                decode_import_verification(message(verification() | change), request)


if __name__ == "__main__":
    unittest.main()

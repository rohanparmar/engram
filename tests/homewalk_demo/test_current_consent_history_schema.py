"""Closed v2 consent shapes; schema validity is not source or current authority."""

import base64
import copy
import hashlib
import json
import unittest

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

from test_current_consent_schema import ROOT, at, documents, objects


def shapes():
    old = documents()
    historical = (
        ROOT / "specs/homewalk-demo/v1/fixtures/app-source-2271d48/historical-corpus.json"
    ).read_bytes()
    grant = json.loads(historical)["consents"][0]
    enrollment = old["enrollment"] | {
        "contract_version": "engram.current-consent-enrollment/v2",
        "historical_corpus": old["enrollment"]["corpus"]
        | {"bytes_base64": base64.b64encode(historical).decode()},
    }
    coverage = old["coverage"] | {
        "contract_version": "engram.current-consent-coverage/v2",
        "coverage_protocol": "engram.current-consent-owner/v2",
        "authority_profile_sha256": "ab" * 32,
        "historical_corpus_sha256": hashlib.sha256(historical).hexdigest(),
        "current_grants": [
            {
                "participant_id": grant["participant_id"],
                "consent_id": grant["consent_id"],
                "consent_record_sha256": grant["consent_record_sha256"],
                "attestation_sha256": "cd" * 32,
                "delegation_sha256": "ef" * 32,
            }
        ],
    }
    intent = copy.deepcopy(grant)
    for field in ("consent_record_sha256", "operation_receipt_sha256"):
        del intent[field]
    for field in ("evidence_sha256", "verification_receipt_sha256"):
        del intent["authority"][field]
    attestation = {
        "contract_version": "engram.current-consent-attestation/v2",
        "authority_profile_sha256": coverage["authority_profile_sha256"],
        "enrollment_id": enrollment["enrollment_id"],
        "imported_revision": enrollment["imported_revision"],
        "manifest_sha256": enrollment["manifest_sha256"],
        "historical_corpus_sha256": coverage["historical_corpus_sha256"],
        "controller_key": enrollment["participant_authorities"][0]["key"],
        "use_mappings": enrollment["use_mappings"],
        "deletion_policy_sha256": enrollment["deletion_policy_sha256"],
        "training_permission": "DENIED",
        "assertions": ["EXPLICIT_CONSENT", "EXPLICIT_REVOCATION"],
        "current_grant_intent": intent,
    }
    return {"enrollment": enrollment, "coverage": coverage, "attestation": attestation}


class HistoricalConsentSchema(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        schemas = [
            json.loads(
                (
                    ROOT / f"config/schema/homewalk-current-consent-v{version}.schema.json"
                ).read_bytes()
            )
            for version in (1, 2)
        ]
        for schema in schemas:
            Draft202012Validator.check_schema(schema)
        registry = Registry().with_resources(
            (schema["$id"], Resource.from_contents(schema)) for schema in schemas
        )
        cls.validators = [
            Draft202012Validator(
                schema, registry=registry, format_checker=Draft202012Validator.FORMAT_CHECKER
            )
            for schema in schemas
        ]

    def test_three_shapes_select_v2_without_widening_v1(self):
        for document in shapes().values():
            self.validators[1].validate(document)
            self.assertFalse(self.validators[0].is_valid(document))
        for document in documents().values():
            self.validators[0].validate(document)
            self.assertFalse(self.validators[1].is_valid(document))

    def test_all_nested_fields_are_closed_required_and_typed(self):
        for name, document in shapes().items():
            for path, original in objects(document):
                changed = copy.deepcopy(document)
                at(changed, path)["implicit_authority"] = True
                with self.subTest(shape=name, path=path, change="unknown"):
                    self.assertFalse(self.validators[1].is_valid(changed))
                for field, value in original.items():
                    for mutation in ("missing", "boolean", "null"):
                        if mutation == "null" and value is None:
                            continue
                        changed = copy.deepcopy(document)
                        if mutation == "missing":
                            del at(changed, path)[field]
                        else:
                            at(changed, path)[field] = True if mutation == "boolean" else None
                        with self.subTest(shape=name, path=path, field=field, change=mutation):
                            self.assertFalse(self.validators[1].is_valid(changed))

    def test_grant_intent_excludes_exactly_four_derived_fields(self):
        assertion = shapes()["attestation"]
        for path, field in [
            ((), "consent_record_sha256"),
            ((), "operation_receipt_sha256"),
            (("authority",), "evidence_sha256"),
            (("authority",), "verification_receipt_sha256"),
        ]:
            changed = copy.deepcopy(assertion)
            at(changed["current_grant_intent"], path)[field] = "ab" * 32
            self.assertFalse(self.validators[1].is_valid(changed))
        coverage = shapes()["coverage"]
        for grants in ([], coverage["current_grants"] * 2, coverage["current_grants"] * 65):
            self.assertFalse(self.validators[1].is_valid(coverage | {"current_grants": grants}))


if __name__ == "__main__":
    unittest.main()

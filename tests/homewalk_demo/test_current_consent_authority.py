"""Independent empty-baseline enrollment shapes and exact signature fixtures."""

import base64
import hashlib
import json
import unittest

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from jsonschema import Draft202012Validator

import generate_current_consent as generator


class EmptyBaselineAuthorityTests(unittest.TestCase):
    def test_retained_vectors_match_generator_without_rewriting_baselines(self):
        profile = generator.OUTPUT.read_bytes()
        actual = json.loads(generator.EMPTY_BASELINE.read_bytes())
        self.assertEqual(actual, generator.empty_baseline_vectors(profile))
        self.assertEqual(json.loads(generator.VECTORS.read_bytes()), generator.vectors(profile))

    def test_closed_shapes_and_original_signed_material_agree(self):
        profile_wire = generator.OUTPUT.read_bytes()
        profile = json.loads(profile_wire)
        schema = json.loads(
            (generator.ROOT / "config/schema/homewalk-current-consent-v1.schema.json").read_bytes()
        )
        validator = Draft202012Validator(schema, format_checker=Draft202012Validator.FORMAT_CHECKER)
        cases = json.loads(generator.EMPTY_BASELINE.read_bytes())["cases"]
        self.assertEqual(
            set(cases), {"valid", "unknown_basis", "unknown_method", "malformed_authority"}
        )
        key = Ed25519PublicKey.from_public_bytes(
            bytes.fromhex(profile["enrollment_key"]["public_key_hex"])
        )
        for name, fixture in cases.items():
            with self.subTest(name=name):
                exact = fixture["enrollment_utf8"].encode()
                framed = (
                    b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0"
                    + hashlib.sha256(profile_wire).digest()
                    + len(exact).to_bytes(8, "big")
                    + exact
                )
                key.verify(bytes.fromhex(fixture["enrollment_signature_hex"]), framed)
                body = json.loads(exact)
                authority = body["participant_authorities"][0]
                corpus_wire = base64.b64decode(body["corpus"]["bytes_base64"], validate=True)
                corpus = json.loads(corpus_wire)
                self.assertEqual(corpus["consents"], [])
                self.assertEqual(corpus["revocations"], [])
                self.assertEqual(len(corpus["participants"]), 1)
                coverage = json.loads(
                    base64.b64decode(body["coverage"]["bytes_base64"], validate=True)
                )
                self.assertEqual(
                    coverage["baseline_corpus_sha256"], hashlib.sha256(corpus_wire).hexdigest()
                )
                delegation = json.loads(
                    base64.b64decode(authority["verification"]["bytes_base64"], validate=True)
                )
                for field in ["participant_id", "authority_id", "basis", "attestation_method"]:
                    self.assertEqual(delegation[field], authority[field])
                validator.validate(coverage)
                self.assertEqual(validator.is_valid(body), name == "valid")
                self.assertEqual(validator.is_valid(delegation), name == "valid")


if __name__ == "__main__":
    unittest.main()

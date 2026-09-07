"""Joined synthetic inputs; receiver/import runtime acceptance is separate."""

import base64
import hashlib
import json
import unittest

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

from generate_native_import import OUTPUT, fixtures


def original(source):
    return base64.b64decode(source["bytes_base64"], validate=True)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


class NativeImportInputs(unittest.TestCase):
    def setUp(self):
        self.fixture = json.loads(OUTPUT.read_text())
        self.enrollment = json.loads(self.fixture["consent"]["enrollment_utf8"])

    def test_retained_fixture_is_reproducible(self):
        self.assertEqual(self.fixture, fixtures())

    def test_installation_native_scope_matches_the_joined_consent_request(self):
        descriptor = json.loads(self.fixture["installation"]["descriptor_utf8"])
        request = self.fixture["material"]["consent_request"]
        for installed, requested in (
            ("native_tenant_id", "tenant_id"),
            ("native_site_id", "site_id"),
            ("native_export_purpose", "purpose"),
        ):
            with self.subTest(field=installed):
                self.assertEqual(descriptor[installed], request[requested])

    def test_actual_authority_bytes_bind_the_corpus_before_manifest_and_coverage(self):
        authority = self.enrollment["participant_authorities"][0]
        corpus_raw = original(self.enrollment["corpus"])
        corpus = json.loads(corpus_raw)
        grant = corpus["consents"][0]
        self.assertEqual(
            grant["authority"]["evidence_sha256"], sha(original(authority["attestation"]))
        )
        self.assertEqual(
            grant["authority"]["verification_receipt_sha256"],
            sha(original(authority["verification"])),
        )
        self.assertEqual(self.fixture["material"]["consent_corpus_utf8"].encode(), corpus_raw)
        manifest_raw = base64.b64decode(
            self.fixture["material"]["documents"][1]["base64"], validate=True
        )
        self.assertEqual(self.fixture["consent"]["manifest_utf8"].encode(), manifest_raw)
        self.assertEqual(self.enrollment["manifest_sha256"], sha(manifest_raw))
        coverage = json.loads(original(self.enrollment["coverage"]))
        self.assertEqual(coverage["manifest_sha256"], sha(manifest_raw))
        self.assertEqual(coverage["baseline_corpus_sha256"], sha(corpus_raw))
        self.assertEqual(coverage["participant_ids"], json.loads(manifest_raw)["participant_ids"])

    def test_detached_signature_binds_exact_joined_enrollment_and_installed_profile(self):
        profile_raw = self.fixture["authority_profile_utf8"].encode()
        profile = json.loads(profile_raw)
        wire = self.fixture["consent"]["enrollment_utf8"].encode()
        signature = bytes.fromhex(self.fixture["consent"]["enrollment_signature_hex"])
        public = Ed25519PublicKey.from_public_bytes(
            bytes.fromhex(profile["enrollment_key"]["public_key_hex"])
        )
        prefix = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0" + hashlib.sha256(profile_raw).digest()
        public.verify(signature, prefix + len(wire).to_bytes(8, "big") + wire)
        changed = wire + b" "
        with self.assertRaises(InvalidSignature):
            public.verify(signature, prefix + len(changed).to_bytes(8, "big") + changed)


if __name__ == "__main__":
    unittest.main()

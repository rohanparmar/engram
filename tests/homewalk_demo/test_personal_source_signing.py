"""Public signing of the registered personal BRIDGE schema grants no authority."""

import json
from pathlib import Path
import unittest

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from engram.crypto import (
    IntegrityError,
    KeyValidity,
    SigningKeyRecord,
    VerificationKeyRecord,
    admit_event_wire,
    sign,
    verify,
)
from engram.homewalk_ingest import decode_personal_source_verification
from engram.v1.event_pb2 import EventEnvelope
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification

ROOT = Path(__file__).resolve().parents[2]


def unsigned_personal_source_event():
    corpus = json.loads(
        (ROOT / "specs/homewalk-demo/v1/fixtures/personal-source-import.json").read_text()
    )
    event = EventEnvelope.FromString((ROOT / "tests/fixtures/golden_event.pb").read_bytes())
    for field in (
        "content_hash",
        "signature",
        "robot_id",
        "robot_boot_id",
        "source_sequence",
        "evidence_refs",
        "causal_parent_ids",
    ):
        event.ClearField(field)
    event.event_type = "engram.homewalk.source.verification.recorded"
    event.payload.type_url = "type.googleapis.com/engram.v1.HomewalkSourceVerification"
    event.schema_version = "homewalk-source-verification-personal-3def75f-v1"
    event.payload.value = bytes.fromhex(corpus["assertion_hex"])
    return event


class PersonalSourceSigning(unittest.TestCase):
    def test_public_signer_preserves_registered_personal_assertion(self):
        event = unsigned_personal_source_event()
        original = event.payload.value
        decoded = decode_personal_source_verification(original)
        self.assertEqual(decoded.native_profile, "homewalk-3def75f-personal-verification/v1")
        key = Ed25519PrivateKey.from_private_bytes(
            bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
        )
        validity = KeyValidity(1_700_000_000, 0, 1_900_000_000, 0)
        signed = sign(
            admit_event_wire(event.SerializeToString(deterministic=True)),
            SigningKeyRecord(key, validity),
        )
        verified = verify(
            admit_event_wire(signed.wire), VerificationKeyRecord(key.public_key(), validity)
        )
        self.assertEqual(verified.event.payload.value, original)
        self.assertEqual(verified.event.source_actor_id, event.source_actor_id)
        self.assertEqual(verified.event.observed_at, event.observed_at)
        self.assertEqual(verified.event.recorded_at, event.recorded_at)

    def test_public_signer_requires_the_exact_registered_schema_triple(self):
        for field, wrong in (
            ("event_type", "engram.homewalk.human.image.teaching.asserted"),
            ("type_url", "type.googleapis.com/engram.v1.EvidenceObject"),
            ("schema_version", "homewalk-source-verification-v1"),
            ("schema_version", "homewalk-source-verification-personal-92632ec-v1"),
        ):
            with self.subTest(field=field, wrong=wrong):
                event = unsigned_personal_source_event()
                setattr(event.payload if field == "type_url" else event, field, wrong)
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "UNREGISTERED_SCHEMA")

    def test_public_signer_rejects_mixed_profiles_and_invalid_personal_documents(self):
        for field, wrong in (
            ("contract_version", "engram.homewalk-source-verification/v4"),
            ("native_profile", "homewalk-92632ec-personal-verification/v1"),
            ("authentication", 2),
            ("archive_sha256", b"short"),
            ("documents", 9),
        ):
            with self.subTest(field=field):
                event = unsigned_personal_source_event()
                payload = HomewalkSourceVerification.FromString(event.payload.value)
                if field == "documents":
                    payload.documents[8].role = wrong
                else:
                    setattr(payload, field, wrong)
                event.payload.value = payload.SerializeToString(deterministic=True)
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")
                self.assertEqual(str(caught.exception), "INVALID_PERSONAL_SOURCE_VERIFICATION")

    def test_public_signer_rejects_unknown_duplicate_and_malformed_payload_wire(self):
        original = unsigned_personal_source_event().payload.value
        for invalid in (b"", b"\x80", original[:-1], original + b"\x98\x06\x01", original * 2):
            with self.subTest(length=len(invalid)):
                event = unsigned_personal_source_event()
                event.payload.value = invalid
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")

    def test_registered_payload_does_not_bypass_outer_integrity_checks(self):
        event = unsigned_personal_source_event()
        wire = event.SerializeToString(deterministic=True)
        with self.assertRaises(IntegrityError) as caught:
            admit_event_wire(wire + wire)
        self.assertEqual(caught.exception.code, "NON_CANONICAL_WIRE")
        event.source_actor_id = b"invalid"
        with self.assertRaises(IntegrityError) as caught:
            admit_event_wire(event.SerializeToString(deterministic=True))
        self.assertEqual(caught.exception.code, "INVALID_REQUIRED_UUID_V7")


if __name__ == "__main__":
    unittest.main()

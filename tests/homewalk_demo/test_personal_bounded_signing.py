"""Exact bounded personal BRIDGE signing; no installed policy or native proof."""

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
from engram.homewalk_demo import ContractError
from engram.homewalk_ingest import (
    decode_personal_b830c82_source_verification,
    decode_personal_bounded_source_verification,
    decode_personal_source_verification,
)
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification
from test_personal_b830_signing import unsigned_b830_source_event
from test_personal_source_signing import unsigned_personal_source_event


def unsigned_bounded_source_event():
    # Engram synthetic assertion only. Actual producer bytes and configured
    # receiver acceptance require separate tests.
    event = unsigned_personal_source_event()
    assertion = HomewalkSourceVerification.FromString(event.payload.value)
    assertion.contract_version = "engram.homewalk-source-verification/v7"
    assertion.native_profile = "homewalk-22ba9d8-personal-bounded-verification/v1"
    event.schema_version = "homewalk-source-verification-personal-bounded-22ba9d8-v1"
    event.payload.value = assertion.SerializeToString(deterministic=True)
    return event


class PersonalBoundedSigning(unittest.TestCase):
    def test_public_signer_retains_exact_bounded_assertion_and_outer_content(self):
        event = unsigned_bounded_source_event()
        original = event.payload.value
        self.assertEqual(
            decode_personal_bounded_source_verification(original).native_profile,
            "homewalk-22ba9d8-personal-bounded-verification/v1",
        )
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

    def test_personal_profiles_cannot_exchange_payload_or_registered_schema(self):
        profiles = (
            (unsigned_personal_source_event, decode_personal_source_verification),
            (unsigned_b830_source_event, decode_personal_b830c82_source_verification),
            (unsigned_bounded_source_event, decode_personal_bounded_source_verification),
        )
        for make_event, decoder in profiles:
            for other, _ in profiles:
                if make_event is other:
                    continue
                with self.subTest(schema=make_event.__name__, payload=other.__name__):
                    event = make_event()
                    event.payload.value = other().payload.value
                    with self.assertRaises(ContractError):
                        decoder(event.payload.value)
                    with self.assertRaises(IntegrityError) as caught:
                        admit_event_wire(event.SerializeToString(deterministic=True))
                    self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")

    def test_bounded_signer_retains_personal_authentication_document_and_wire_limits(self):
        for field, value in (
            ("contract_version", "engram.homewalk-source-verification/v6"),
            ("native_profile", "homewalk-b830c82-personal-verification/v1"),
            ("authentication", 2),
            ("archive_sha256", b"short"),
            ("documents", 9),
        ):
            with self.subTest(field=field):
                event = unsigned_bounded_source_event()
                assertion = HomewalkSourceVerification.FromString(event.payload.value)
                if field == "documents":
                    assertion.documents[8].role = value
                else:
                    setattr(assertion, field, value)
                event.payload.value = assertion.SerializeToString(deterministic=True)
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")
        original = unsigned_bounded_source_event().payload.value
        for wire in (
            b"",
            b"\x80",
            original[:-1],
            original * 2,
            original + b"\x98\x06\x01",
            b"\x28\x01" * 4097,
        ):
            with self.subTest(wire_bytes=len(wire)):
                event = unsigned_bounded_source_event()
                event.payload.value = wire
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")

    def test_bounded_registration_is_exact_and_preserves_outer_integrity_checks(self):
        for field, value in (
            ("event_type", "engram.homewalk.human.image.teaching.asserted"),
            ("type_url", "type.googleapis.com/engram.v1.EvidenceObject"),
            ("schema_version", "homewalk-source-verification-personal-bounded-unknown-v1"),
        ):
            with self.subTest(field=field):
                event = unsigned_bounded_source_event()
                setattr(event.payload if field == "type_url" else event, field, value)
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "UNREGISTERED_SCHEMA")
        event = unsigned_bounded_source_event()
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

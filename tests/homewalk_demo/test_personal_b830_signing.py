"""Exact b830 personal BRIDGE signing, independent of runtime source authority."""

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
    decode_personal_source_verification,
)
from engram.v1.homewalk_ingest_pb2 import HomewalkSourceVerification
from test_personal_source_signing import unsigned_personal_source_event


def unsigned_b830_source_event():
    # Synthetic shape/signature fixture only. Actual b830 document and MCAP
    # compatibility is tested separately with its unchanged producer export.
    event = unsigned_personal_source_event()
    assertion = HomewalkSourceVerification.FromString(event.payload.value)
    assertion.contract_version = "engram.homewalk-source-verification/v6"
    assertion.native_profile = "homewalk-b830c82-personal-verification/v1"
    event.schema_version = "homewalk-source-verification-personal-b830c82-v1"
    event.payload.value = assertion.SerializeToString(deterministic=True)
    return event


class PersonalB830Signing(unittest.TestCase):
    def test_public_signer_retains_exact_successor_assertion_and_outer_content(self):
        event = unsigned_b830_source_event()
        original = event.payload.value
        self.assertEqual(
            decode_personal_b830c82_source_verification(original).native_profile,
            "homewalk-b830c82-personal-verification/v1",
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

    def test_personal_profiles_cannot_substitute_payload_or_registered_schema(self):
        original, successor = unsigned_personal_source_event(), unsigned_b830_source_event()
        for decoder, payload in (
            (decode_personal_source_verification, successor.payload.value),
            (decode_personal_b830c82_source_verification, original.payload.value),
        ):
            with self.subTest(decoder=decoder.__name__):
                with self.assertRaises(ContractError):
                    decoder(payload)
        for event, other in ((original, successor), (successor, original)):
            with self.subTest(schema=event.schema_version):
                swapped = type(event)()
                swapped.CopyFrom(event)
                swapped.payload.value = other.payload.value
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(swapped.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")

    def test_successor_refuses_unsupported_revision_authentication_and_resource_excess(self):
        for field, value in (
            ("contract_version", "engram.homewalk-source-verification/v5"),
            ("native_profile", "homewalk-92632ec-personal-verification/v1"),
            ("authentication", 2),
        ):
            with self.subTest(field=field):
                event = unsigned_b830_source_event()
                payload = HomewalkSourceVerification.FromString(event.payload.value)
                setattr(payload, field, value)
                event.payload.value = payload.SerializeToString(deterministic=True)
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")
        event = unsigned_b830_source_event()
        event.payload.value = b"\x28\x01" * 4097
        with self.assertRaises(IntegrityError) as caught:
            admit_event_wire(event.SerializeToString(deterministic=True))
        self.assertEqual(caught.exception.code, "INVALID_PERSONAL_SOURCE_VERIFICATION")


if __name__ == "__main__":
    unittest.main()

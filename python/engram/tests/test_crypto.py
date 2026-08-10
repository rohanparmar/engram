from __future__ import annotations

from pathlib import Path
import struct
import unittest

from blake3 import blake3
from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)

from engram.crypto import (
    INTEGRITY_PROFILE,
    IntegrityError,
    KeyValidity,
    SigningKeyRecord,
    VerificationKeyRecord,
    admit_event_wire,
    canonical_content_bytes,
    content_hash,
    sign,
    verify,
)
from engram.v1 import event_pb2


ROOT = Path(__file__).resolve().parents[3]
GOLDEN_WIRE = (ROOT / "tests/fixtures/golden_event.pb").read_bytes()
GOLDEN_CONTENT = (ROOT / "tests/fixtures/golden_event.content.pb").read_bytes()
EXPECTED_HASH = bytes.fromhex("7c06023974bbe1e608ccb416fd7374547f11843ad2e08726f77c84a6ee5cc27a")
KEY_ID = bytes.fromhex("6c31041268f471609c79f5f2dbcc38e4")
TEST_SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
TEST_PUBLIC_KEY = bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
RANDOM_AGGREGATE = "04dc503b80d572adfc3c1f7556e2d60b808d0b8334688ee90c587d97bf9f0bbc"


def broad_validity() -> KeyValidity:
    return KeyValidity(1_700_000_000, 0, 1_900_000_000, 0)


def unsigned_golden() -> event_pb2.EventEnvelope:
    event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
    event.ClearField("content_hash")
    event.ClearField("signature")
    return event


class EventIntegrityTest(unittest.TestCase):
    def test_independent_golden_vector_matches_rust_receipt(self) -> None:
        signed = admit_event_wire(GOLDEN_WIRE)
        self.assertEqual(canonical_content_bytes(signed), GOLDEN_CONTENT)
        self.assertEqual(content_hash(signed), EXPECTED_HASH)

        unsigned = unsigned_golden()
        admitted_unsigned = admit_event_wire(unsigned.SerializeToString(deterministic=True))
        private_key = Ed25519PrivateKey.from_private_bytes(TEST_SEED)
        generated = sign(admitted_unsigned, SigningKeyRecord(private_key, broad_validity()))
        self.assertEqual(generated.wire, GOLDEN_WIRE)

        public_key = Ed25519PublicKey.from_public_bytes(TEST_PUBLIC_KEY)
        verified = verify(
            admit_event_wire(generated.wire),
            VerificationKeyRecord(public_key, broad_validity()),
        )
        self.assertEqual(verified.format_version, 1)
        self.assertEqual(verified.profile, INTEGRITY_PROFILE)
        self.assertEqual(
            verified.integrity_profile_sha256.hex(),
            "b455900a37734d67fc3be44a6ba35683b905247c80776239297785616c473a52",
        )
        self.assertEqual(
            verified.exact_wire_sha256.hex(),
            "3f4f2c822f2602d5a623538dc5d51ec9cf04f903f0c2933e307d66c77c90c3c7",
        )
        self.assertEqual(verified.content_hash, EXPECTED_HASH)
        self.assertEqual(verified.key_id, KEY_ID)
        self.assertEqual(verified.signed_at_seconds, 1_785_853_802)
        self.assertEqual(verified.signed_at_nanos, 223_456_789)
        self.assertEqual(verified.original_wire, GOLDEN_WIRE)

    def test_admission_rejects_unknown_outer_wire_and_non_finite_metadata(self) -> None:
        with self.assertRaises(IntegrityError) as unknown_failure:
            admit_event_wire(GOLDEN_WIRE + bytes((0xA0, 0x06, 0x01)))
        self.assertEqual(unknown_failure.exception.code, "NON_CANONICAL_WIRE")

        event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
        duplicate_wire = GOLDEN_WIRE + b"\x0a\x10" + event.event_id
        with self.assertRaises(IntegrityError) as duplicate_failure:
            admit_event_wire(duplicate_wire)
        self.assertEqual(duplicate_failure.exception.code, "NON_CANONICAL_WIRE")

        event = unsigned_golden()
        event.evidence_refs[0].metadata.fields["nonfinite"].number_value = float("nan")
        with self.assertRaises(IntegrityError) as number_failure:
            admit_event_wire(event.SerializeToString(deterministic=True))
        self.assertEqual(number_failure.exception.code, "NON_FINITE_METADATA_NUMBER")

    def test_admitted_opaque_payload_wire_variants_remain_distinct_content(self) -> None:
        base_event = unsigned_golden()
        base = admit_event_wire(base_event.SerializeToString(deterministic=True))
        base_hash = content_hash(base)

        variant_event = unsigned_golden()
        variant_event.payload.value += b"\x30\x80\x00"
        variant = admit_event_wire(variant_event.SerializeToString(deterministic=True))
        self.assertNotEqual(content_hash(variant), base_hash)

        private_key = Ed25519PrivateKey.from_private_bytes(TEST_SEED)
        signed = sign(variant, SigningKeyRecord(private_key, broad_validity()))
        verify(
            admit_event_wire(signed.wire),
            VerificationKeyRecord(private_key.public_key(), broad_validity()),
        )

    def test_payload_time_actor_and_evidence_tampering_are_detected(self) -> None:
        verification = VerificationKeyRecord(
            Ed25519PublicKey.from_public_bytes(TEST_PUBLIC_KEY), broad_validity()
        )
        for mutation in range(4):
            event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
            if mutation == 0:
                payload = event_pb2.EvidenceObject.FromString(event.payload.value)
                payload.byte_size += 1
                event.payload.value = payload.SerializeToString(deterministic=True)
            elif mutation == 1:
                event.recorded_at.nanos += 1
            elif mutation == 2:
                actor = bytearray(event.source_actor_id)
                actor[15] ^= 1
                event.source_actor_id = bytes(actor)
            else:
                evidence_id = bytearray(event.evidence_refs[0].evidence_id)
                evidence_id[15] ^= 1
                event.evidence_refs[0].evidence_id = bytes(evidence_id)

            admitted = admit_event_wire(event.SerializeToString(deterministic=True))
            with self.assertRaises(IntegrityError, msg=f"mutation {mutation}") as failure:
                verify(admitted, verification)
            self.assertEqual(failure.exception.code, "CONTENT_HASH_MISMATCH")

    def test_adjacent_key_windows_rotate_without_cross_key_acceptance(self) -> None:
        old_key = Ed25519PrivateKey.from_private_bytes(TEST_SEED)
        new_key = Ed25519PrivateKey.from_private_bytes(bytes((0x42,)) * 32)
        boundary = 1_785_853_803
        old_validity = KeyValidity(1_785_853_000, 0, boundary, 0)
        new_validity = KeyValidity(boundary, 0, 1_785_854_000, 0)

        old_unsigned = unsigned_golden()
        old_admitted = admit_event_wire(old_unsigned.SerializeToString(deterministic=True))
        old_wire = sign(old_admitted, SigningKeyRecord(old_key, old_validity))
        verify(
            admit_event_wire(old_wire.wire),
            VerificationKeyRecord(old_key.public_key(), old_validity),
        )
        with self.assertRaises(IntegrityError) as wrong_key:
            verify(
                admit_event_wire(old_wire.wire),
                VerificationKeyRecord(new_key.public_key(), new_validity),
            )
        self.assertEqual(wrong_key.exception.code, "KEY_ID_MISMATCH")

        new_event = unsigned_golden()
        new_event.recorded_at.seconds = boundary
        new_admitted = admit_event_wire(new_event.SerializeToString(deterministic=True))
        with self.assertRaises(IntegrityError) as stale_key:
            sign(new_admitted, SigningKeyRecord(old_key, old_validity))
        self.assertEqual(stale_key.exception.code, "KEY_OUTSIDE_VALIDITY")
        new_wire = sign(new_admitted, SigningKeyRecord(new_key, new_validity))
        verify(
            admit_event_wire(new_wire.wire),
            VerificationKeyRecord(new_key.public_key(), new_validity),
        )

    def test_seeded_property_cases_match_frozen_rust_aggregate(self) -> None:
        private_key = Ed25519PrivateKey.from_private_bytes(TEST_SEED)
        signing = SigningKeyRecord(private_key, broad_validity())
        state = 0x8F3C_A5D7_91E2_B406
        aggregate = blake3(b"ENGRAM\x00M1-002_RANDOM_CASES\x00V1\x00")

        for _ in range(64):
            state, actor_byte = next_random(state)
            state, evidence_byte = next_random(state)
            state, random_nanos = next_random(state)
            state, byte_size = next_random(state)
            event = unsigned_golden()
            actor = bytearray(event.source_actor_id)
            actor[15] = actor_byte & 0xFF
            event.source_actor_id = bytes(actor)
            evidence_id = bytearray(event.evidence_refs[0].evidence_id)
            evidence_id[15] = evidence_byte & 0xFF
            event.evidence_refs[0].evidence_id = bytes(evidence_id)
            metadata = event.evidence_refs[0].metadata.fields
            metadata["alpha"].bool_value = bool(byte_size & 1)
            metadata["list"].list_value.values.add().null_value = 0
            metadata["list"].list_value.values.add().string_value = "fixed"
            metadata["negative-zero"].number_value = -0.0
            metadata["zeta"].number_value = (byte_size & 0xFFFF) / 16.0
            metadata["é"].string_value = "utf8"
            event.recorded_at.nanos = random_nanos % 1_000_000_000
            payload = event_pb2.EvidenceObject.FromString(event.payload.value)
            payload.byte_size = byte_size
            event.payload.value = payload.SerializeToString(deterministic=True)

            admitted = admit_event_wire(event.SerializeToString(deterministic=True))
            wire = sign(admitted, signing).wire
            aggregate.update(struct.pack(">I", len(wire)))
            aggregate.update(wire)

        self.assertEqual(aggregate.hexdigest(), RANDOM_AGGREGATE)


def next_random(state: int) -> tuple[int, int]:
    mask = (1 << 64) - 1
    state ^= state << 13 & mask
    state ^= state >> 7
    state ^= state << 17 & mask
    state &= mask
    return state, state


if __name__ == "__main__":
    unittest.main()

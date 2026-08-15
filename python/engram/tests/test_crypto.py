from __future__ import annotations

import hashlib
from pathlib import Path
import struct
import unittest

from blake3 import blake3
from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)

import engram.crypto as crypto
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
from engram.v1 import authorization_pb2, event_pb2, robot_pb2


ROOT = Path(__file__).resolve().parents[3]
GOLDEN_WIRE = (ROOT / "tests/fixtures/golden_event.pb").read_bytes()
GOLDEN_CONTENT = (ROOT / "tests/fixtures/golden_event.content.pb").read_bytes()
EXPECTED_HASH = bytes.fromhex("7c06023974bbe1e608ccb416fd7374547f11843ad2e08726f77c84a6ee5cc27a")
KEY_ID = bytes.fromhex("6c31041268f471609c79f5f2dbcc38e4")
TEST_SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
TEST_PUBLIC_KEY = bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
RANDOM_AGGREGATE = "04dc503b80d572adfc3c1f7556e2d60b808d0b8334688ee90c587d97bf9f0bbc"
EMPTY_STRUCT_KEY_AGGREGATE = "7e960f70fffc4eac4d067b599cb7d40a93301c736efd26a7e3378298b865e714"


def broad_validity() -> KeyValidity:
    return KeyValidity(1_700_000_000, 0, 1_900_000_000, 0)


def unsigned_golden() -> event_pb2.EventEnvelope:
    event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
    event.ClearField("content_hash")
    event.ClearField("signature")
    return event


class EventIntegrityTest(unittest.TestCase):
    def test_python_authoring_admits_a_canonical_robot_observation(self) -> None:
        event = unsigned_golden()
        value = b'{"joint_positions":[0.1,0.2]}'
        observation = robot_pb2.RobotObservation(
            observation_type="joint_state",
            encoding="application/json",
            value=value,
            value_sha256=hashlib.sha256(value).digest(),
        )
        event.event_type = "engram.robot.observation.recorded"
        event.schema_version = "draft-0001"
        event.payload.type_url = "type.googleapis.com/engram.v1.RobotObservation"
        event.payload.value = observation.SerializeToString(deterministic=True)

        admitted = admit_event_wire(event.SerializeToString(deterministic=True))

        self.assertEqual(admitted.event.event_type, "engram.robot.observation.recorded")

    def test_python_authoring_admits_a_canonical_action_outcome(self) -> None:
        event = unsigned_golden()
        outcome = authorization_pb2.ActionOutcome(
            action_outcome_id=_uuid(0x21),
            action_proposal_id=_uuid(0x22),
            authorization_decision_id=_uuid(0x23),
            status=authorization_pb2.ACTION_OUTCOME_STATUS_SUCCEEDED,
        )
        outcome.started_at.seconds = 1_800_000_000
        outcome.started_at.nanos = 100
        outcome.ended_at.seconds = 1_800_000_001
        outcome.ended_at.nanos = 200
        event.event_type = "engram.action.outcome.recorded"
        event.schema_version = "draft-0001"
        event.payload.type_url = "type.googleapis.com/engram.v1.ActionOutcome"
        event.payload.value = outcome.SerializeToString(deterministic=True)

        admitted = admit_event_wire(event.SerializeToString(deterministic=True))

        self.assertEqual(admitted.event.event_type, "engram.action.outcome.recorded")

    def test_python_authoring_rejects_an_unbound_robot_observation(self) -> None:
        event = unsigned_golden()
        observation = robot_pb2.RobotObservation(
            observation_type="joint_state",
            encoding="application/json",
            value=b"{}",
            value_sha256=b"\x00" * 32,
        )
        event.event_type = "engram.robot.observation.recorded"
        event.schema_version = "draft-0001"
        event.payload.type_url = "type.googleapis.com/engram.v1.RobotObservation"
        event.payload.value = observation.SerializeToString(deterministic=True)

        with self.assertRaises(IntegrityError) as failure:
            admit_event_wire(event.SerializeToString(deterministic=True))

        self.assertEqual(failure.exception.code, "INVALID_ROBOT_OBSERVATION")

    def test_python_authoring_rejects_an_outcome_effect_without_a_scalar_value(self) -> None:
        event = unsigned_golden()
        outcome = authorization_pb2.ActionOutcome(
            action_outcome_id=_uuid(0x21),
            action_proposal_id=_uuid(0x22),
            authorization_decision_id=_uuid(0x23),
            status=authorization_pb2.ACTION_OUTCOME_STATUS_SUCCEEDED,
        )
        outcome.started_at.seconds = 1_800_000_000
        outcome.ended_at.seconds = 1_800_000_001
        effect = outcome.observed_effects.add(
            effect_type="joint_position",
            resource_id=_uuid(0x24),
            risk_group=authorization_pb2.RISK_GROUP_LOW,
        )
        effect.observed_value.SetInParent()
        event.event_type = "engram.action.outcome.recorded"
        event.schema_version = "draft-0001"
        event.payload.type_url = "type.googleapis.com/engram.v1.ActionOutcome"
        event.payload.value = outcome.SerializeToString(deterministic=True)

        with self.assertRaises(IntegrityError) as failure:
            admit_event_wire(event.SerializeToString(deterministic=True))

        self.assertEqual(failure.exception.code, "INVALID_ACTION_OUTCOME")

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
            "b69f10334dea3e9535108e45cce48ba57d35a1e9a0588039f05eb6ec374e066d",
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

    def test_strict_verification_rejects_low_order_public_key_and_signature_r(self) -> None:
        fixture_key = VerificationKeyRecord(
            Ed25519PublicKey.from_public_bytes(TEST_PUBLIC_KEY), broad_validity()
        )
        for low_order in sorted(crypto._LOW_ORDER_ED25519_ENCODINGS):
            with self.subTest(encoded=low_order.hex(), component="A"):
                weak_key = Ed25519PublicKey.from_public_bytes(low_order)
                with self.assertRaises(IntegrityError) as weak_failure:
                    verify(
                        admit_event_wire(GOLDEN_WIRE),
                        VerificationKeyRecord(weak_key, broad_validity()),
                    )
                self.assertEqual(weak_failure.exception.code, "WEAK_VERIFICATION_KEY")

            with self.subTest(encoded=low_order.hex(), component="R"):
                small_order_r_event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
                small_order_r_event.signature.value = (
                    low_order + small_order_r_event.signature.value[32:]
                )
                with self.assertRaises(IntegrityError) as small_order_r_failure:
                    verify(
                        admit_event_wire(small_order_r_event.SerializeToString(deterministic=True)),
                        fixture_key,
                    )
                self.assertEqual(small_order_r_failure.exception.code, "SMALL_ORDER_SIGNATURE_R")

    def test_strict_verification_rejects_noncanonical_points_and_scalar(self) -> None:
        noncanonical_point = (crypto._ED25519_FIELD_MODULUS + 3).to_bytes(32, "little")
        self.assertFalse(crypto._is_canonical_ed25519_point(noncanonical_point))
        with self.assertRaises(IntegrityError) as key_failure:
            verify(
                admit_event_wire(GOLDEN_WIRE),
                VerificationKeyRecord(
                    Ed25519PublicKey.from_public_bytes(noncanonical_point), broad_validity()
                ),
            )
        self.assertEqual(key_failure.exception.code, "INVALID_SIGNATURE")

        fixture_key = VerificationKeyRecord(
            Ed25519PublicKey.from_public_bytes(TEST_PUBLIC_KEY), broad_validity()
        )
        noncanonical_r_event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
        noncanonical_r_event.signature.value = (
            noncanonical_point + noncanonical_r_event.signature.value[32:]
        )
        with self.assertRaises(IntegrityError) as r_failure:
            verify(
                admit_event_wire(noncanonical_r_event.SerializeToString(deterministic=True)),
                fixture_key,
            )
        self.assertEqual(r_failure.exception.code, "INVALID_SIGNATURE")

        noncanonical_s = crypto._ED25519_SCALAR_ORDER.to_bytes(32, "little")
        self.assertFalse(crypto._is_canonical_ed25519_scalar(noncanonical_s))
        noncanonical_s_event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
        noncanonical_s_event.signature.value = (
            noncanonical_s_event.signature.value[:32] + noncanonical_s
        )
        with self.assertRaises(IntegrityError) as s_failure:
            verify(
                admit_event_wire(noncanonical_s_event.SerializeToString(deterministic=True)),
                fixture_key,
            )
        self.assertEqual(s_failure.exception.code, "INVALID_SIGNATURE")

    def test_raw_wire_preflight_rejects_outer_collection_bombs(self) -> None:
        causal_at_limit = GOLDEN_WIRE + _length_delimited_field(15, bytes(16)) * 254
        crypto._preflight_envelope_wire(causal_at_limit)
        causal_bomb = causal_at_limit + _length_delimited_field(15, bytes(16))
        with self.assertRaises(IntegrityError) as causal_failure:
            admit_event_wire(causal_bomb)
        self.assertEqual(causal_failure.exception.code, "CAUSAL_PARENT_LIMIT")

        evidence_at_limit = GOLDEN_WIRE + _length_delimited_field(16, b"") * 254
        crypto._preflight_envelope_wire(evidence_at_limit)
        evidence_bomb = evidence_at_limit + _length_delimited_field(16, b"")
        with self.assertRaises(IntegrityError) as evidence_failure:
            admit_event_wire(evidence_bomb)
        self.assertEqual(evidence_failure.exception.code, "EVIDENCE_REFERENCE_LIMIT")

    def test_raw_wire_preflight_rejects_metadata_bombs_before_canonicalization(self) -> None:
        depth_at_limit = GOLDEN_WIRE + _length_delimited_field(
            16, _length_delimited_field(11, _nested_struct_wire(32))
        )
        crypto._preflight_envelope_wire(depth_at_limit)
        depth_bomb = GOLDEN_WIRE + _length_delimited_field(
            16, _length_delimited_field(11, _nested_struct_wire(33))
        )
        with self.assertRaises(IntegrityError) as depth_failure:
            admit_event_wire(depth_bomb)
        self.assertEqual(depth_failure.exception.code, "METADATA_DEPTH_LIMIT")

        node = _length_delimited_field(1, _length_delimited_field(2, b""))
        node_at_limit = GOLDEN_WIRE + _length_delimited_field(
            16, _length_delimited_field(11, node * 4096)
        )
        crypto._preflight_envelope_wire(node_at_limit)
        node_bomb = GOLDEN_WIRE + _length_delimited_field(
            16, _length_delimited_field(11, node * 4097)
        )
        with self.assertRaises(IntegrityError) as node_failure:
            admit_event_wire(node_bomb)
        self.assertEqual(node_failure.exception.code, "METADATA_NODE_LIMIT")

    def test_raw_wire_preflight_rejects_outer_and_payload_unknown_group_bombs(self) -> None:
        group_at_limit = _nested_unknown_groups(32)
        crypto._preflight_envelope_wire(GOLDEN_WIRE + group_at_limit)
        group_bomb = _nested_unknown_groups(33)
        with self.assertRaises(IntegrityError) as outer_failure:
            admit_event_wire(GOLDEN_WIRE + group_bomb)
        self.assertEqual(outer_failure.exception.code, "UNKNOWN_GROUP_DEPTH_LIMIT")

        metadata_group_at_limit = GOLDEN_WIRE + _length_delimited_field(
            16, _length_delimited_field(11, group_at_limit)
        )
        crypto._preflight_envelope_wire(metadata_group_at_limit)
        metadata_group_bomb = GOLDEN_WIRE + _length_delimited_field(
            16, _length_delimited_field(11, group_bomb)
        )
        with self.assertRaises(IntegrityError) as metadata_group_failure:
            admit_event_wire(metadata_group_bomb)
        self.assertEqual(metadata_group_failure.exception.code, "UNKNOWN_GROUP_DEPTH_LIMIT")

        payload_group_event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
        payload_group_event.payload.value += group_bomb
        with self.assertRaises(IntegrityError) as payload_group_failure:
            admit_event_wire(payload_group_event.SerializeToString(deterministic=True))
        self.assertEqual(payload_group_failure.exception.code, "METADATA_DEPTH_LIMIT")

        payload_node_event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
        payload_node_event.payload.value += _length_delimited_field(
            14, _length_delimited_field(1, _length_delimited_field(2, b"")) * 4097
        )
        with self.assertRaises(IntegrityError) as payload_node_failure:
            admit_event_wire(payload_node_event.SerializeToString(deterministic=True))
        self.assertEqual(payload_node_failure.exception.code, "METADATA_NODE_LIMIT")

    def test_raw_wire_preflight_size_and_malformed_boundaries(self) -> None:
        at_limit = _canonical_evidence_event_wire_at_size(crypto._MAX_WIRE_BYTES)
        self.assertEqual(len(at_limit), crypto._MAX_WIRE_BYTES)
        self.assertEqual(admit_event_wire(at_limit).original_wire, at_limit)

        with self.assertRaises(IntegrityError) as over_limit_failure:
            admit_event_wire(at_limit + b"\x00")
        self.assertEqual(over_limit_failure.exception.code, "ENVELOPE_TOO_LARGE")

        for malformed in (
            b"\x80",
            b"\x80" * 9 + b"\x02",
            _varint(100 << 3 | 2) + b"\x01",
        ):
            with self.assertRaises(IntegrityError) as envelope_failure:
                admit_event_wire(GOLDEN_WIRE + malformed)
            self.assertEqual(envelope_failure.exception.code, "DECODE_ERROR")

        for malformed_payload in (b"\xff", b"\x72\x01"):
            malformed_event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
            malformed_event.payload.value = malformed_payload
            with self.assertRaises(IntegrityError) as payload_failure:
                admit_event_wire(malformed_event.SerializeToString(deterministic=True))
            self.assertEqual(payload_failure.exception.code, "INVALID_PAYLOAD")

    def test_payload_preflight_metadata_boundaries_are_inclusive(self) -> None:
        depth_at_limit = _length_delimited_field(14, _nested_struct_wire(32))
        crypto._preflight_bundled_payload_wire(depth_at_limit)
        with self.assertRaises(IntegrityError) as depth_failure:
            crypto._preflight_bundled_payload_wire(
                _length_delimited_field(14, _nested_struct_wire(33))
            )
        self.assertEqual(depth_failure.exception.code, "METADATA_DEPTH_LIMIT")

        node = _length_delimited_field(1, _length_delimited_field(2, b""))
        crypto._preflight_bundled_payload_wire(_length_delimited_field(14, node * 4096))
        with self.assertRaises(IntegrityError) as node_failure:
            crypto._preflight_bundled_payload_wire(_length_delimited_field(14, node * 4097))
        self.assertEqual(node_failure.exception.code, "METADATA_NODE_LIMIT")

    def test_empty_struct_map_key_uses_ordinary_default_omission(self) -> None:
        event = unsigned_golden()
        event.evidence_refs[0].metadata.Clear()
        event.evidence_refs[0].metadata.fields[""].string_value = "empty-key"
        generated_wire = event.SerializeToString(deterministic=True)
        canonical_wire = crypto._encode_event(event, include_integrity=True)
        self.assertNotEqual(generated_wire, canonical_wire)
        admitted = admit_event_wire(canonical_wire)
        private_key = Ed25519PrivateKey.from_private_bytes(TEST_SEED)
        signed = sign(admitted, SigningKeyRecord(private_key, broad_validity()))
        verify(
            admit_event_wire(signed.wire),
            VerificationKeyRecord(private_key.public_key(), broad_validity()),
        )
        aggregate = blake3(b"ENGRAM\0M1-002_EMPTY_STRUCT_KEY\0V1\0")
        aggregate.update(struct.pack(">I", len(signed.wire)))
        aggregate.update(signed.wire)
        self.assertEqual(aggregate.hexdigest(), EMPTY_STRUCT_KEY_AGGREGATE)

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


def _uuid(discriminator: int) -> bytes:
    value = bytearray.fromhex("01989abc000070008000000000000000")
    value[-1] = discriminator
    return bytes(value)


def _varint(value: int) -> bytes:
    output = bytearray()
    while value >= 0x80:
        output.append(value & 0x7F | 0x80)
        value >>= 7
    output.append(value)
    return bytes(output)


def _length_delimited_field(field: int, value: bytes) -> bytes:
    return _varint(field << 3 | 2) + _varint(len(value)) + value


def _nested_struct_wire(depth: int) -> bytes:
    value_wire = b"\x08\x00"
    struct_wire = b""
    for _ in range(depth):
        struct_wire = _length_delimited_field(1, _length_delimited_field(2, value_wire))
        value_wire = _length_delimited_field(5, struct_wire)
    return struct_wire


def _nested_unknown_groups(depth: int) -> bytes:
    start = _varint(100 << 3 | 3)
    end = _varint(100 << 3 | 4)
    return start * depth + end * depth


def _canonical_evidence_event_wire_at_size(size: int) -> bytes:
    event = event_pb2.EventEnvelope.FromString(GOLDEN_WIRE)
    payload = event_pb2.EvidenceObject.FromString(event.payload.value)
    lower, upper = 1, size
    while lower <= upper:
        uri_length = (lower + upper) // 2
        payload.uri = "x" * uri_length
        event.payload.value = payload.SerializeToString(deterministic=True)
        wire = crypto._encode_event(event, include_integrity=True)
        if len(wire) < size:
            lower = uri_length + 1
        elif len(wire) > size:
            upper = uri_length - 1
        else:
            return wire
    raise AssertionError("canonical helper could not produce the requested size")


if __name__ == "__main__":
    unittest.main()

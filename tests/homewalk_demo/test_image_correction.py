"""A HUMAN can sign a bounded correction without rewriting the original teaching."""

import struct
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
from engram.homewalk_image_correction import decode_human_image_correction
from engram.homewalk_image_teaching import decode_human_image_teaching
from engram.v1.homewalk_image_teaching_pb2 import HomewalkHumanImageCorrection
from test_image_teaching import unsigned_image_event


def unsigned_image_correction():
    event, original = unsigned_image_event()
    value = HomewalkHumanImageCorrection(
        contract_version="engram.homewalk-human-image-correction/v1",
        scope=original.scope,
        source_import_id=original.source_import_id,
        source_import_request_sha256=original.source_import_request_sha256,
        image_assertion_event_id=bytes.fromhex("01900000000070008000000000000081"),
        target_claim_id=bytes.fromhex("01900000000070008000000000000082"),
        world_valid_time=original.world_valid_time,
        initial_confidence=-0.0,
        reason="I chose the wrong usual storage place.",
    )
    value.correction.subject_entity_id = bytes.fromhex("01900000000070008000000000000083")
    value.correction.predicate = "normal_location"
    value.correction.corrected_value.entity_id = bytes.fromhex("01900000000070008000000000000084")
    event.event_type = "engram.homewalk.human.image.teaching.corrected"
    event.schema_version = "homewalk-human-image-correction-v1"
    event.payload.type_url = "type.googleapis.com/engram.v1.HomewalkHumanImageCorrection"
    event.payload.value = value.SerializeToString(deterministic=True)
    return event, value


class ImageCorrectionAuthoring(unittest.TestCase):
    def test_signed_correction_preserves_explicit_intent_and_zero_prior(self):
        event, value = unsigned_image_correction()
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
        decoded = HomewalkHumanImageCorrection.FromString(verified.event.payload.value)
        self.assertEqual(decoded, value)
        self.assertEqual(decoded.world_valid_time.start.nanos, 123_456_789)
        self.assertEqual(
            struct.pack(">d", decoded.initial_confidence), bytes.fromhex("8000000000000000")
        )

    def test_correction_requires_complete_explicit_intent(self):
        for field in (
            "scope",
            "world_valid_time",
            "initial_confidence",
            "correction",
            "source_import_id",
            "source_import_request_sha256",
            "image_assertion_event_id",
            "target_claim_id",
            "reason",
        ):
            with self.subTest(missing=field):
                event, value = unsigned_image_correction()
                value.ClearField(field)
                event.payload.value = value.SerializeToString(deterministic=True)
                with self.assertRaises(IntegrityError) as caught:
                    admit_event_wire(event.SerializeToString(deterministic=True))
                self.assertEqual(caught.exception.code, "INVALID_HUMAN_IMAGE_CORRECTION")
        for confidence in (float("nan"), float("inf"), -0.001, 1.001):
            with self.subTest(confidence=confidence):
                _, value = unsigned_image_correction()
                value.initial_confidence = confidence
                with self.assertRaises(ContractError):
                    decode_human_image_correction(value.SerializeToString(deterministic=True))

    def test_correction_refuses_observation_ownership_and_untyped_place(self):
        for predicate in ("observed_at", "owned_by", ""):
            with self.subTest(predicate=predicate):
                _, value = unsigned_image_correction()
                value.correction.predicate = predicate
                with self.assertRaises(ContractError):
                    decode_human_image_correction(value.SerializeToString(deterministic=True))
        _, value = unsigned_image_correction()
        value.correction.corrected_value.string_value = "the drawer"
        with self.assertRaises(ContractError):
            decode_human_image_correction(value.SerializeToString(deterministic=True))
        _, value = unsigned_image_correction()
        value.world_valid_time.end.seconds = 1
        with self.assertRaises(ContractError):
            decode_human_image_correction(value.SerializeToString(deterministic=True))
        for reason in (" ", "a\nb", "é" * 129):
            _, value = unsigned_image_correction()
            value.reason = reason
            with self.subTest(reason=repr(reason)), self.assertRaises(ContractError):
                decode_human_image_correction(value.SerializeToString(deterministic=True))

    def test_unknown_duplicate_and_oversized_corrections_fail_closed(self):
        _, value = unsigned_image_correction()
        wire = value.SerializeToString(deterministic=True)
        for invalid in (b"", wire + b"\x98\x06\x01", wire + wire, bytes(1_048_577)):
            with self.subTest(length=len(invalid)), self.assertRaises(ContractError):
                decode_human_image_correction(invalid)
        with self.assertRaises(ContractError):
            decode_human_image_teaching(wire)


if __name__ == "__main__":
    unittest.main()

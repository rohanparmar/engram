"""Public Python authoring for an explicit candidate-free HUMAN image statement."""

from pathlib import Path
import struct
import unittest

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from engram.crypto import (
    KeyValidity,
    SigningKeyRecord,
    VerificationKeyRecord,
    admit_event_wire,
    sign,
    verify,
)
from engram.v1.event_pb2 import EventEnvelope
from engram.v1.homewalk_image_teaching_pb2 import HomewalkHumanImageTeaching

ROOT = Path(__file__).resolve().parents[2]


def unsigned_image_event():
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
    value = HomewalkHumanImageTeaching(
        contract_version="engram.homewalk-human-image-teaching/v1",
        source_import_id=bytes.fromhex("01900000000070008000000000000071"),
        source_import_request_sha256=b"r" * 32,
        predicate="normal_location",
        initial_confidence=-0.0,
    )
    value.scope.tenant_id = event.tenant_id
    value.scope.site_id = event.site_id
    value.scope.purpose = "fixture"
    value.scope.privacy_class = event.privacy_class
    value.world_valid_time.start.seconds = 1_780_000_000
    value.world_valid_time.start.nanos = 123_456_789
    value.image.source.event_id = bytes.fromhex("01900000000070008000000000000072")
    value.image.source.evidence_ref_ordinal = 0
    value.image.message_wire_sha256 = b"m" * 32
    value.image.header_wire_sha256 = b"h" * 32
    value.image.pixel_payload_sha256 = b"p" * 32
    value.image.width, value.image.height = 640, 480
    value.object.create_distinct.name = "red camera"
    value.object.create_distinct.alias_valid_time.start.seconds = 1_780_000_000
    value.object.create_distinct.alias_valid_time.start.nanos = 123_456_000
    value.place.select_existing_entity_id = bytes.fromhex("01900000000070008000000000000073")
    event.event_type = "engram.homewalk.human.image.teaching.asserted"
    event.schema_version = "homewalk-human-image-teaching-v1"
    event.payload.type_url = "type.googleapis.com/engram.v1.HomewalkHumanImageTeaching"
    event.payload.value = value.SerializeToString(deterministic=True)
    return event, value


class ImageTeachingAuthoring(unittest.TestCase):
    def test_existing_canonical_signer_admits_the_closed_image_schema(self):
        event, value = unsigned_image_event()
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
        self.assertEqual(verified.event.payload.value, event.payload.value)
        decoded = HomewalkHumanImageTeaching.FromString(verified.event.payload.value)
        self.assertEqual(decoded.world_valid_time.start.nanos, 123_456_789)
        self.assertEqual(
            struct.pack(">d", decoded.initial_confidence), bytes.fromhex("8000000000000000")
        )
        self.assertEqual(
            decoded.place.select_existing_entity_id, value.place.select_existing_entity_id
        )


if __name__ == "__main__":
    unittest.main()

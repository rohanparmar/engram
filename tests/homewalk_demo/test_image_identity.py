"""Public canonical signing of a HUMAN identity without a relationship assertion."""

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
from engram.v1.homewalk_image_identity_pb2 import HomewalkHumanImageIdentity
from test_image_teaching import unsigned_image_event


class ImageIdentityAuthoring(unittest.TestCase):
    def test_canonical_signer_preserves_place_selection_without_a_teaching(self):
        event, teaching = unsigned_image_event()
        identity = HomewalkHumanImageIdentity(
            contract_version="engram.homewalk-human-image-identity/v1",
            scope=teaching.scope,
            source_import_id=teaching.source_import_id,
            source_import_request_sha256=teaching.source_import_request_sha256,
            image=teaching.image,
            entity_type=4,
            identity=teaching.place,
        )
        event.event_type = "engram.homewalk.human.image.identity.asserted"
        event.schema_version = "homewalk-human-image-identity-v1"
        event.payload.type_url = "type.googleapis.com/engram.v1.HomewalkHumanImageIdentity"
        event.payload.value = identity.SerializeToString(deterministic=True)
        key = Ed25519PrivateKey.from_private_bytes(
            bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
        )
        validity = KeyValidity(1_700_000_000, 0, 1_900_000_000, 0)
        signed = sign(
            admit_event_wire(event.SerializeToString(deterministic=True)),
            SigningKeyRecord(key, validity),
        )
        checked = verify(
            admit_event_wire(signed.wire), VerificationKeyRecord(key.public_key(), validity)
        )
        self.assertEqual(checked.event.payload.value, event.payload.value)
        decoded = HomewalkHumanImageIdentity.FromString(checked.event.payload.value)
        self.assertEqual(decoded.entity_type, 4)
        self.assertEqual(decoded.identity, teaching.place)


if __name__ == "__main__":
    unittest.main()

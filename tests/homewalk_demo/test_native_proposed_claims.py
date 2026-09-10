"""Cross-language ID/profile fixtures, not Homewalk or model qualification."""

import hashlib
import json
import unittest
from uuid import UUID

from generate_native_proposed_claims import OUTPUT, fixtures, framed_id, native_id
import generate_native_proposed_budget as budget


class NativeProposedClaimCompatibility(unittest.TestCase):
    def test_original_byte_budget_is_independently_reproducible(self):
        value = json.loads(budget.OUTPUT.read_bytes())
        self.assertEqual(value, budget.fixtures())
        self.assertEqual(value["exact_max_input_bytes"], sum(value["terms"].values()))
        self.assertEqual(
            value["terms"]["native_selected_mcap_catalog_read"],
            value["terms"]["claim_and_identity_mcap_read"],
        )

    def test_exact_fixture_is_reproducible(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), fixtures())

    def test_original_candidate_bytes_and_framed_ids_match(self):
        for vector in json.loads(OUTPUT.read_text())["vectors"]:
            with self.subTest(vector=vector["name"]):
                candidate = bytes.fromhex(vector["candidate_hex"])
                self.assertEqual(hashlib.sha256(candidate).hexdigest(), vector["candidate_sha256"])
                for kind in ("claim", "edge"):
                    raw = bytes.fromhex(vector[f"{kind}_preimage_hex"])
                    digest = hashlib.sha256(raw).digest()
                    identity = UUID(vector[f"{kind}_id"])
                    self.assertEqual(identity.version, 7)
                    self.assertEqual(identity.bytes[:6], UUID(vector["assessment_id"]).bytes[:6])
                    self.assertEqual(
                        identity.bytes[6:],
                        bytes((0x70 | (digest[0] & 15), digest[1], 0x80 | (digest[2] & 63)))
                        + digest[3:10],
                    )

    def test_domain_and_length_framing_prevent_ambiguous_concatenation(self):
        source = native_id(0xA2)
        first = framed_id(b"engram.native-proposed-claim/v1\0", source, [b"ab", b"c"])[0]
        other = framed_id(b"engram.native-proposed-claim/v1\0", source, [b"a", b"bc"])[0]
        edge = framed_id(b"engram.native-proposed-evidence-edge/v1\0", source, [b"ab", b"c"])[0]
        self.assertEqual(len({first, other, edge}), 3)

    def test_profile_never_qualifies_pixels_as_normal_location_teaching(self):
        value = json.loads(OUTPUT.read_text())
        profile = json.loads(value["proposal_profile_utf8"])
        self.assertEqual(profile["status"], "LOCAL_UNQUALIFIED")
        self.assertEqual(profile["source_role"], "MODEL")
        self.assertEqual(profile["evidence_relation"], "DERIVED_FROM")
        self.assertEqual(profile["value_type"], "PLACE")
        self.assertNotIn("permission", profile)
        self.assertNotIn("authority", profile)


if __name__ == "__main__":
    unittest.main()

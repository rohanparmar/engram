"""Two selectors retain one synthetic evidence root, not qualification credit."""

import base64
import hashlib
import io
import json
import unittest
from uuid import UUID
import zipfile

from generate_native_proposed_multiselector import OUTPUT, fixtures


class NativeProposedMultiselectorCompatibility(unittest.TestCase):
    def setUp(self):
        self.value = json.loads(OUTPUT.read_bytes())
        self.source = OUTPUT.with_name("native-mapping.json")
        self.base = json.loads(self.source.read_bytes())

    def test_exact_overlay_reproduces_without_changing_native_originals(self):
        self.assertEqual(self.value, fixtures())
        self.assertEqual(
            self.value["source_fixture_sha256"],
            hashlib.sha256(self.source.read_bytes()).hexdigest(),
        )
        self.assertNotIn("material", self.value)
        self.assertNotIn("ancillary_ar_base64", self.value)
        self.assertNotIn("proposal_profile_utf8", self.value)
        self.assertEqual(
            self.value["provenance"],
            "SYNTHETIC_TWO_SELECTORS_ONE_EVIDENCE_ROOT_NOT_INDEPENDENT_QUALIFICATION",
        )

    def test_budget_counts_both_native_and_extra_mapping_reads(self):
        member_size = len(base64.b64decode(self.base["selected_member_base64"]))
        terms = self.value["budget_terms"]
        self.assertEqual(terms["assertion"], len(bytes.fromhex(self.value["assertion_hex"])))
        self.assertEqual(terms["native_selected_members"], 2 * member_size)
        self.assertEqual(terms["native_selected_mcap_catalog_reads"], 2 * member_size)
        self.assertEqual(terms["identity_parent_mcap_read"], member_size)
        self.assertEqual(terms["extra_claim_mcap_read"], member_size)
        self.assertEqual(self.value["exact_max_input_bytes"], sum(terms.values()))
        self.assertEqual(self.value["exact_max_input_bytes"], 45_612)

    def test_both_selectors_retain_one_original_manifest_mcap_root(self):
        material = self.base["material"]
        documents = [base64.b64decode(item["base64"]) for item in material["documents"]]
        manifest = json.loads(documents[1])
        self.assertEqual(len(manifest["artifacts"]), 1)
        artifact = manifest["artifacts"][0]
        self.assertEqual(artifact["role"], "EVIDENCE_LOG")
        index = json.loads(documents[2])
        entry = next(e for e in index["entries"] if e["artifact_id"] == artifact["artifact_id"])
        with zipfile.ZipFile(io.BytesIO(documents[0])) as archive:
            original = archive.read(entry["path"])
        self.assertEqual(original, base64.b64decode(self.base["selected_member_base64"]))
        self.assertEqual(hashlib.sha256(original).hexdigest(), artifact["sha256"])
        self.assertEqual(artifact["sha256"], entry["content_sha256"])
        self.assertEqual(artifact["size_bytes"], len(original))
        self.assertEqual(entry["kind"], "ARTIFACT")
        self.assertEqual(entry["media_type"], "application/x-mcap")

    def test_each_exact_selector_has_an_independently_pinned_edge(self):
        vector = self.value["vectors"][0]
        self.assertEqual(
            hashlib.sha256(bytes.fromhex(vector["candidate_hex"])).hexdigest(),
            vector["candidate_sha256"],
        )
        self.assertEqual(len(vector["edges"]), 2)
        self.assertEqual(len({edge["edge_id"] for edge in vector["edges"]}), 2)
        self.assertEqual(self.value["selected_frame"], 0)
        self.assertEqual(self.value["selected_frames"], {vector["edges"][1]["event_id"]: 1})
        for edge in vector["edges"]:
            raw = bytes.fromhex(edge["preimage_hex"])
            self.assertTrue(
                raw.endswith(UUID(edge["event_id"]).bytes + (4).to_bytes(8, "big") + bytes(4))
            )
            digest = hashlib.sha256(raw).digest()
            identity = UUID(edge["edge_id"])
            self.assertEqual(identity.version, 7)
            self.assertEqual(identity.bytes[:6], UUID(vector["assessment_id"]).bytes[:6])
            self.assertEqual(
                identity.bytes[6:],
                bytes((0x70 | (digest[0] & 15), digest[1], 0x80 | (digest[2] & 63))) + digest[3:10],
            )


if __name__ == "__main__":
    unittest.main()

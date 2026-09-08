"""Independent two-anchor original-byte oracle; not physical second-view acceptance."""

import base64
import copy
import hashlib
import json
import unittest

from generate_native_mapping import OUTPUT as FIRST_OUTPUT
from generate_native_mapping_second_view import OUTPUT, fixtures
from test_native_observed_binding import oracle


class NativeLookalikeMappingOracle(unittest.TestCase):
    def test_exact_fixture_is_reproducible(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), fixtures())

    def test_equal_appearance_does_not_make_anchor_ids_equal(self):
        fixture = json.loads(OUTPUT.read_text())
        raw = base64.b64decode(fixture["ancillary_ar_base64"], validate=True)
        ar = json.loads(raw)
        digest = ar.pop("artifact_sha256")
        canonical = json.dumps(ar, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        self.assertEqual(digest, hashlib.sha256(canonical).hexdigest())
        self.assertEqual(len(ar["anchors"]), 2)
        first, second = copy.deepcopy(ar["anchors"])
        self.assertEqual(first.pop("anchor_id"), fixture["native_anchor_id"])
        self.assertEqual(second.pop("anchor_id"), fixture["second_native_anchor_id"])
        self.assertNotEqual(fixture["native_anchor_id"], fixture["second_native_anchor_id"])
        self.assertEqual(first, second)
        self.assertEqual(first["kind"], "OBJECT")
        self.assertEqual(first["classification"]["label"], "synthetic-lookalike-mug")

    def test_both_anchors_bind_to_same_unchanged_genuine_mcap_parent(self):
        fixture = json.loads(OUTPUT.read_text())
        original = json.loads(FIRST_OUTPUT.read_text())
        self.assertEqual(fixture["selected_member_base64"], original["selected_member_base64"])
        selected = base64.b64decode(fixture["selected_member_base64"], validate=True)
        self.assertTrue(selected.startswith(b"\x89MCAP0\r\n"))
        self.assertEqual(
            hashlib.sha256(selected).hexdigest(),
            "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
        )
        docs = [
            base64.b64decode(d["base64"], validate=True) for d in fixture["material"]["documents"]
        ]
        raw = base64.b64decode(fixture["ancillary_ar_base64"], validate=True)
        for anchor in (fixture["native_anchor_id"], fixture["second_native_anchor_id"]):
            with self.subTest(anchor=anchor):
                self.assertIsNone(
                    oracle(
                        docs,
                        {
                            "anchor_utf8": raw.decode(),
                            "anchor_id": anchor,
                            "declared_kind": "OBJECT",
                        },
                    )
                )


if __name__ == "__main__":
    unittest.main()

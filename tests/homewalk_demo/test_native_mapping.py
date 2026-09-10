"""Independent raw/native relationship oracle; no receiver or cross-repo acceptance."""

import base64
import hashlib
import io
import json
import unittest
import zipfile

from generate_native_mapping import OUTPUT, fixtures
from test_native_observed_binding import oracle


class NativeReviewedMappingOracle(unittest.TestCase):
    def test_exact_fixture_is_reproducible(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), fixtures())

    def test_actual_native_id_kind_and_original_bytes_are_bound(self):
        fixture = json.loads(OUTPUT.read_text())
        docs = [
            base64.b64decode(d["base64"], validate=True) for d in fixture["material"]["documents"]
        ]
        raw = base64.b64decode(fixture["ancillary_ar_base64"], validate=True)
        ar = json.loads(raw)
        digest = ar.pop("artifact_sha256")
        canonical = json.dumps(ar, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        self.assertEqual(digest, hashlib.sha256(canonical).hexdigest())
        self.assertRegex(fixture["native_anchor_id"], r"^[a-z][a-z0-9.-]{0,94}[a-z0-9]$")
        self.assertEqual(ar["anchors"][0]["anchor_id"], fixture["native_anchor_id"])
        self.assertEqual(ar["anchors"][0]["kind"], "OBJECT")
        self.assertIsNone(
            oracle(
                docs,
                {
                    "anchor_utf8": raw.decode(),
                    "anchor_id": fixture["native_anchor_id"],
                    "declared_kind": "OBJECT",
                },
            )
        )

    def test_ancillary_is_not_a_fabricated_selected_manifest_role(self):
        fixture = json.loads(OUTPUT.read_text())
        docs = [
            base64.b64decode(d["base64"], validate=True) for d in fixture["material"]["documents"]
        ]
        raw = base64.b64decode(fixture["ancillary_ar_base64"], validate=True)
        ar = json.loads(raw)
        manifest = json.loads(docs[1])
        self.assertNotIn(ar["artifact_id"], [a["artifact_id"] for a in manifest["artifacts"]])
        entries = [
            e for e in json.loads(docs[2])["entries"] if e["artifact_id"] == ar["artifact_id"]
        ]
        self.assertEqual(len(entries), 1)
        entry = entries[0]
        self.assertEqual(entry["kind"], "ARTIFACT")
        self.assertEqual(entry["content_sha256"], hashlib.sha256(raw).hexdigest())
        self.assertEqual(entry["uncompressed_size_bytes"], len(raw))
        with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
            self.assertEqual(archive.read(entry["path"]), raw)
        selected = base64.b64decode(fixture["selected_member_base64"], validate=True)
        self.assertTrue(selected.startswith(b"\x89MCAP0\r\n"))
        self.assertEqual(ar["source_content_sha256"], hashlib.sha256(selected).hexdigest())


if __name__ == "__main__":
    unittest.main()

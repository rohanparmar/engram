"""Native index fixture identities, not an independent native-verification run."""

import base64
import hashlib
import json
import unittest

from generate_native_index_vectors import FIXTURES, OUTPUT, canonical, seal, vectors


class NativeIndexFixtures(unittest.TestCase):
    def test_exact_pinned_native_bytes_and_three_hash_domains(self):
        wire = base64.b64decode((FIXTURES / "native-package-index.base64").read_bytes())
        self.assertFalse(wire.endswith(b"\n"))
        self.assertEqual(
            hashlib.sha256(wire).hexdigest(),
            "fec86d65b92ec14089581f0cdd51e0f532082bd38fd3e1bab9b3a7cb42e7e947",
        )
        value = json.loads(wire)
        self.assertEqual(
            value["index_sha256"],
            "15e1488cdaeec1531442a0b316db49c2d5c17eeff6351ce07f9dac515550be9e",
        )
        self.assertEqual(
            value["content_sha256"],
            "29f724bd2337e54a803e8d8d1e7b5ec4f90391b35b07300cad881f6a2283a9ae",
        )
        self.assertEqual(canonical(seal(value)), wire)

    def test_independent_vectors_and_metadata_hash_separation(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), vectors())
        cases = {case["name"]: case for case in vectors()["cases"]}
        self.assertEqual(
            cases["golden"]["content_sha256"],
            cases["metadata_storage_not_logical_content"]["content_sha256"],
        )
        self.assertNotEqual(
            cases["golden"]["index_sha256"],
            cases["metadata_storage_not_logical_content"]["index_sha256"],
        )

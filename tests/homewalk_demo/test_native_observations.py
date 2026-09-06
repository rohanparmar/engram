"""Reproduce independent synthetic native hashes in the ordinary Python gate."""

import json
import unittest

from generate_native_observations import OUTPUT, expected


class NativeObservationOracle(unittest.TestCase):
    def test_fixture_matches_independent_python_canonical_oracle(self):
        # The outer fixture container follows repository formatting. Its
        # raw_json strings and expected exact digests remain byte-sensitive.
        self.assertEqual(json.loads(OUTPUT.read_text()), expected())


if __name__ == "__main__":
    unittest.main()

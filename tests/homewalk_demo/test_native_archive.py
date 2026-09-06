"""Independent Python ZIP/DEFLATE/CRC checks and exact synthetic corpus identity."""

import json
import unittest

from generate_native_archive import OUTPUT, expected


class NativeArchiveOracle(unittest.TestCase):
    def test_synthetic_native_archive_vectors_match_independent_standard_library_oracle(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), expected())
